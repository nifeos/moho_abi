//! **The current-CPU page**: where a thread is running, read from memory rather than asked of the
//! kernel. The kernel maps one read-only page into every process, at [`PAGE_VIRTUAL_ADDRESS`], and
//! writes the id of the core into it at every switch-in, on the destination core. A reader in the
//! process loads the word with no system call. The page also carries two words the kernel writes
//! once when it builds the page: the thread's **allowance** (how many cores its process may use)
//! and the scheduler's tick rate. This module is the page's one definition, for its one writer and
//! every reader.
//!
//! The writer's store and the reader's load are both `Relaxed`: an aligned 64-bit access does not
//! tear, and the scheduler's release/acquire handoff of a thread to a core orders everything about
//! a migration, so the page needs no fence of its own. A reader may be stale one instruction after
//! it reads, so a per-core cache built on the answer must stay correct when the thread has already
//! moved. Each reader refuses with a [`ReadError`] when its word holds no answer, never a
//! fabricated zero: for a frame without the [`MAGIC`], for a thread that was never switched in
//! (the CPU), and for a zero the kernel never wrote (the allowance and the tick). The CPU word is
//! an id, not an index into `0..count`: size per-core arrays by [`CPU_ID_BOUND`].
//!
//! The page has no safe reader over its bytes: the kernel writes the CPU word while the thread
//! reads it, so [`CurrentCpuPage::new`] and [`publish`] take a pointer to the page's [`WORDS`]
//! atomic words, never an integer address.
//!
//! Any change a reader can see, an added word included, raises [`VERSION`]'s breaking part and
//! re-mints the magic.
//!
//! # BUGS
//!
//! - The reader forms an `&AtomicU64` over a read-only mapping, a shape the Rust memory model has
//!   not settled; the fallback is a raw atomic load that forms no reference.
//! - A process has at most [`THREAD_PAGE_SLOTS`] threads, one page each.
//! - An address space never bound to a thread has no page, so a reader there faults.
//! - [`CPU_ID_BOUND`] sizes per-core arrays and does not enumerate the cores that exist.
//! - A consumer may copy this module's file into a standard library: keep it to one file with
//!   fully qualified paths.

use core::num::{NonZeroU64, NonZeroUsize};
use core::sync::atomic::{AtomicU64, Ordering};
use memory_address_kinds::VirtualCpuAddress;

/// The page's first eight bytes: what tells a prepared page from a frame nobody has written. ASCII,
/// unpadded, the same shape every sibling page contract uses.
///
/// A published program's standard library carries its own copy of this value and compares it
/// before reading the CPU or the allowance: a program built against `CURRCPU1` reads a page under
/// any other magic as having no allowance and walks on one thread. Any change a
/// reader can see re-mints the magic: an added word, a change to [`CPU_ID_BOUND`] or a layout
/// break.
pub const MAGIC: [u8; 8] = *b"CURRCPU1";

/// This interface's version, 1.0: the breaking part in bits 31 to 16, the additions part in bits 15
/// to 0, held at zero, so any change a peer can see raises the breaking part. It covers every
/// number a second party compiles in: the page's [`PAGE_CONTENT_BYTES`] and [`WORDS`], [`MAGIC`],
/// the CPU word's offset ([`CPU_OFFSET_BYTES`]) and the order of the words after it,
/// [`UNSCHEDULED`], [`CPU_ID_BOUND`], [`PAGE_VIRTUAL_ADDRESS`] and the [`THREAD_PAGE_SLOTS`] below
/// it. `VERSION` rides on no page, only in the pair a program declares. The magic's last digit is
/// the breaking part, and a reader's check is the magic itself: a break raises both in one change.
pub const VERSION: u32 = 1 << 16;

// The magic's digit is the breaking part.
const _: () = assert!((MAGIC[7] - b'0') as u32 == VERSION >> 16);

/// This interface's identity in a program's interface note: 10, naming the current-CPU page. The
/// number is this interface's for good: no other interface takes it, and a format change is a new
/// version, never a new number. A program declares the pair of this id and [`VERSION`].
pub const INTERFACE_ID: u64 = 10;

/// What the CPU word holds before the kernel has ever switched this thread in. Not zero, because
/// zero is a valid CPU id, so the unset state cannot be a zeroed word.
///
/// # Examples
///
/// Neither a zeroed frame nor a thread that has never run fabricates an answer:
///
/// ```
/// use moho_abi::current_cpu::{CurrentCpuPage, PAGE_CONTENT_BYTES, ReadError, build_page};
///
/// # #[repr(align(8))]
/// # struct Aligned([u8; PAGE_CONTENT_BYTES]);
/// let mut zeroed = Aligned([0u8; PAGE_CONTENT_BYTES]);
/// // SAFETY: a live, aligned buffer of exactly `PAGE_CONTENT_BYTES` for this block.
/// let page = unsafe { CurrentCpuPage::new(zeroed.0.as_mut_ptr().cast()) };
/// assert_eq!(page.cpu(), Err(ReadError::Unknown));
///
/// let mut fresh = Aligned(build_page());
/// // SAFETY: as above.
/// let page = unsafe { CurrentCpuPage::new(fresh.0.as_mut_ptr().cast()) };
/// assert_eq!(page.cpu(), Err(ReadError::Unset));
/// ```
pub const UNSCHEDULED: u64 = u64::MAX;

/// One past the highest CPU id a kernel will ever hand out: the size of a per-core array in
/// userspace. A kernel sizes its own per-core tables with this same constant. Not the online
/// count; see the module's `BUGS` section.
///
/// **The bound is part of this page's identity.** The page's layout does not change when the bound
/// does, so a reader built with one bound would otherwise accept a page from a writer built with
/// another. Any change to this value therefore re-mints [`MAGIC`] and raises [`VERSION`] in the
/// same change. The reader backs this up: [`CurrentCpuPage::cpu`] refuses an id at or past the
/// bound as [`ReadError::OutOfRange`].
///
/// # Examples
///
/// Sizing a per-core array, which is the consumer this page exists for:
///
/// ```
/// # use moho_abi::current_cpu::{CurrentCpuPage, build_page, publish, CPU_ID_BOUND};
/// let mut caches = [0u64; CPU_ID_BOUND]; // never `[0; cores_i_have_seen]`
/// # #[repr(align(8))]
/// # struct Aligned([u8; moho_abi::current_cpu::PAGE_CONTENT_BYTES]);
/// # let mut bytes = Aligned(build_page());
/// # let frame = bytes.0.as_mut_ptr().cast();
/// # // SAFETY: as in `CurrentCpuPage`'s example.
/// # unsafe { publish(frame, 3) };
/// # // SAFETY: as in `CurrentCpuPage`'s example.
/// # let page = unsafe { CurrentCpuPage::new(frame) };
/// if let Ok(cpu) = page.cpu() {
///     caches[cpu] += 1;
/// }
/// ```
pub const CPU_ID_BOUND: usize = 8;

const MAGIC_OFFSET_BYTES: usize = 0;

/// The CPU word's offset in the page, for a reader that cannot call [`CurrentCpuPage::cpu`]:
/// hand-assembled machine code loading the word by absolute address. A `u64`, so it adds to an
/// address without a cast.
pub const CPU_OFFSET_BYTES: u64 = MAGIC_OFFSET_BYTES as u64 + 8;

const CPU_OFFSET: usize = CPU_OFFSET_BYTES as usize;
const MAGIC_WORD_INDEX: usize = 0;
const _: () = assert!(MAGIC_WORD_INDEX * 8 == MAGIC_OFFSET_BYTES);
const CPU_WORD_INDEX: usize = CPU_OFFSET / 8;
const ALLOWANCE_OFFSET_BYTES: usize = CPU_OFFSET + 8;
const TICK_HERTZ_OFFSET_BYTES: usize = ALLOWANCE_OFFSET_BYTES + 8;

/// The whole page's size in bytes: the magic, then three little-endian `u64`s, the CPU, the
/// allowance and the scheduler tick. Under one frame, the unit it is mapped as, and inside one
/// cache line, so the reader is a single load on a line nobody else writes.
pub const PAGE_CONTENT_BYTES: usize = TICK_HERTZ_OFFSET_BYTES + 8;

/// The page's words: four, the magic, the CPU, the allowance and the tick, each eight bytes. The
/// pointer [`CurrentCpuPage::new`] and [`publish`] take is to this many atomic words.
pub const WORDS: usize = PAGE_CONTENT_BYTES / 8;

/// How many threads of one process can each have a page: the slots below
/// [`PAGE_VIRTUAL_ADDRESS`] in [`PROCESS_PAGES`](crate::layout::PROCESS_PAGES). Slot `k` is at
/// [`thread_page_virtual_address`]`(k)`; slot 0 is [`PAGE_VIRTUAL_ADDRESS`] itself, so a process's
/// first thread reads where every thread read before slots existed.
pub const THREAD_PAGE_SLOTS: usize =
    (crate::layout::PROCESS_PAGES.size_bytes() / crate::layout::PAGE_BYTES) as usize;

/// Where thread page slot `k` is mapped: [`PAGE_VIRTUAL_ADDRESS`] for slot 0, and one page lower
/// for each slot after it, inside `PROCESS_PAGES` and so inside the stack's last-level table.
/// `None` past [`THREAD_PAGE_SLOTS`].
pub const fn thread_page_virtual_address(k: usize) -> Option<VirtualCpuAddress> {
    if k < THREAD_PAGE_SLOTS {
        PAGE_VIRTUAL_ADDRESS.checked_sub(k as u64 * crate::layout::PAGE_BYTES)
    } else {
        None
    }
}

/// The fixed virtual address the kernel maps this page at in every process, the same on all three
/// architectures: [`CURRENT_CPU_PAGE_VIRTUAL_ADDRESS`](crate::layout::CURRENT_CPU_PAGE_VIRTUAL_ADDRESS), the last page of `PROCESS_PAGES`. One
/// page above the stack's top page, it shares the stack's three upper-level page tables, so the
/// mapping costs only its leaf entry; a page alone in its tables costs a table frame at each level
/// on every spawn.
pub const PAGE_VIRTUAL_ADDRESS: VirtualCpuAddress = crate::layout::CURRENT_CPU_PAGE_VIRTUAL_ADDRESS;

/// Build a fresh page's bytes: the magic, and [`UNSCHEDULED`] for a thread that has not run yet,
/// with no allowance and no tick. The kernel writes this into a zeroed frame before mapping it
/// read-only into the process.
///
/// There is no `build_page(cpu)`: the CPU is not known at build time and is not the kind of thing
/// a builder should be able to assert. [`publish`] is the only way the word ever changes.
pub fn build_page() -> [u8; PAGE_CONTENT_BYTES] {
    build_page_with(None, None)
}

/// [`build_page`], carrying the thread's **allowance**: how many cores its process may use. Not
/// how many the machine has: it holds the online count today, and a later grant or affinity budget
/// lowers it without changing what it means. `tick_hertz` is the scheduler tick
/// ([`CurrentCpuPage::tick_hertz`]). [`None`] for either is the unknown the readers answer, which
/// is what [`build_page`] writes.
pub fn build_page_with(
    allowance: Option<NonZeroU64>,
    tick_hertz: Option<NonZeroU64>,
) -> [u8; PAGE_CONTENT_BYTES] {
    let mut page = [0u8; PAGE_CONTENT_BYTES];
    page[MAGIC_OFFSET_BYTES..MAGIC_OFFSET_BYTES + 8].copy_from_slice(&MAGIC);
    page[CPU_OFFSET..CPU_OFFSET + 8].copy_from_slice(&UNSCHEDULED.to_le_bytes());
    page[ALLOWANCE_OFFSET_BYTES..ALLOWANCE_OFFSET_BYTES + 8]
        .copy_from_slice(&allowance.map_or(0, NonZeroU64::get).to_le_bytes());
    page[TICK_HERTZ_OFFSET_BYTES..TICK_HERTZ_OFFSET_BYTES + 8]
        .copy_from_slice(&tick_hertz.map_or(0, NonZeroU64::get).to_le_bytes());
    page
}

/// Publish the core a thread is about to run on. The kernel calls it from the context switch with
/// the switching core's id. One `Relaxed` store, with no magic check, on the hottest path this
/// crate touches. It pairs with the scheduler's release/acquire handoff of the thread to the core,
/// which orders everything else about the move, so it needs no fence of its own.
///
/// # Safety
///
/// `page` must point at a mapped, 8-byte-aligned page of [`WORDS`] words that this caller is the
/// only writer of, live for the duration of the call. In a kernel that is its direct-map view of a
/// frame the address space owns and nothing else can reach.
#[inline]
pub unsafe fn publish(page: *mut [AtomicU64; WORDS], cpu: u64) {
    debug_assert!(page.is_aligned(), "the page is 8-aligned");
    debug_assert!(cpu != UNSCHEDULED, "publishing the sentinel un-publishes");
    debug_assert!(cpu < CPU_ID_BOUND as u64, "the id is inside the bound");
    // SAFETY: the caller's contract gives us a live, aligned, exclusively written page of `WORDS`
    // words, and `CPU_WORD_INDEX` is below `WORDS`.
    let word = unsafe { &(*page)[CPU_WORD_INDEX] };
    word.store(cpu, Ordering::Relaxed);
}

/// The current-CPU page, as seen through one thread's read-only mapping of it at
/// [`PAGE_VIRTUAL_ADDRESS`].
///
/// # Examples
///
/// A built page reads back the core the kernel last published:
///
/// ```
/// use moho_abi::current_cpu::{CurrentCpuPage, build_page, publish};
///
/// # #[repr(align(8))]
/// # struct Aligned([u8; moho_abi::current_cpu::PAGE_CONTENT_BYTES]);
/// // The kernel's page is a frame; a test's must be given the frame's alignment by hand.
/// let mut bytes = Aligned(build_page());
/// let frame = bytes.0.as_mut_ptr().cast();
/// // SAFETY: `bytes` is a live, 8-aligned buffer of exactly `PAGE_CONTENT_BYTES` for this block,
/// // built by `build_page`, and this thread is its only writer.
/// unsafe { publish(frame, 3) };
/// // SAFETY: as above.
/// let page = unsafe { CurrentCpuPage::new(frame) };
/// assert_eq!(page.cpu(), Ok(3));
/// ```
#[derive(Debug, Clone, Copy)]
pub struct CurrentCpuPage {
    base: *const AtomicU64,
}

// Deliberately neither `Send` nor `Sync`, unlike `crate::counter_frequency::CounterFrequencyPage`:
// this is this thread's answer, and carrying it to another thread carries a wrong one. The raw
// pointer makes the type neither by default.

impl CurrentCpuPage {
    /// Name the current-CPU page mapped at `page`. The page has no safe reader over its bytes:
    /// the kernel writes the CPU word while this thread reads it, so every access is one of the
    /// page's atomic loads, through this pointer.
    ///
    /// # Safety
    ///
    /// `page` must point at a mapped, 8-byte-aligned page of [`WORDS`] words (a page
    /// [`build_page`] wrote, or a zeroed frame, which reads as [`ReadError::Unknown`]), and it
    /// must stay mapped for as long as this value is used. A read-only mapping is enough: a
    /// `CurrentCpuPage` only loads. A kernel maps exactly such a page, read-only, at
    /// [`PAGE_VIRTUAL_ADDRESS`]; see the module's `BUGS` section for the shape that does not get one.
    pub const unsafe fn new(page: *const [AtomicU64; WORDS]) -> Self {
        CurrentCpuPage { base: page.cast() }
    }

    /// The word at `index`, or why this page is not one this build reads. The magic is checked on
    /// every call rather than once at startup because the page is one cache line, so the check is
    /// in the line the answer is in and costs a compare rather than a miss.
    fn word(&self, index: usize) -> Result<u64, ReadError> {
        // SAFETY: `new`'s contract: `base` names `WORDS` mapped, aligned atomic words, and every
        // index this module passes is below `WORDS`. The offset keeps the pointer's provenance, so
        // a checker can tie the load to the page it came from.
        let load = |i: usize| unsafe { &*self.base.add(i) }.load(Ordering::Relaxed);
        let magic = load(MAGIC_WORD_INDEX).to_ne_bytes();
        if magic != MAGIC {
            // The first seven bytes name this page; only the version digit differs.
            if magic[..7] == MAGIC[..7] {
                return Err(ReadError::OtherVersion { digit: magic[7] });
            }
            return Err(ReadError::Unknown);
        }
        Ok(load(index))
    }

    /// How many cores this thread's process may use (the answer a standard library gives for
    /// available parallelism). An allowance the target cannot hold is refused, never truncated.
    /// One load, never written after the page is built, so it needs no ordering.
    ///
    /// # Errors
    ///
    /// [`ReadError::Unknown`] or [`ReadError::OtherVersion`] for a page this build does not read,
    /// [`ReadError::Unset`] for a page built without an allowance, and [`ReadError::OutOfRange`]
    /// for one past `usize`.
    pub fn allowance(&self) -> Result<NonZeroUsize, ReadError> {
        let value = self.word(ALLOWANCE_OFFSET_BYTES / 8)?;
        let allowance = usize::try_from(value).map_err(|_| ReadError::OutOfRange { value })?;
        NonZeroUsize::new(allowance).ok_or(ReadError::Unset)
    }

    /// The scheduler tick's rate in hertz, and so the resolution of every timed wait. A kernel
    /// that checks deadlines only from its tick fires a timer at the first tick at or after its
    /// deadline: a wait asked for 1 ms lasts up to `1 / tick_hertz` seconds. The rate is the
    /// kernel's to choose and it publishes it here, the one page every process on every
    /// architecture has. One load, never written after the page is built.
    ///
    /// # Errors
    ///
    /// [`ReadError::Unknown`] or [`ReadError::OtherVersion`] for a page this build does not read,
    /// and [`ReadError::Unset`] for a page built without a tick.
    pub fn tick_hertz(&self) -> Result<NonZeroU64, ReadError> {
        NonZeroU64::new(self.word(TICK_HERTZ_OFFSET_BYTES / 8)?).ok_or(ReadError::Unset)
    }

    /// Which CPU this thread is running on. Never a fabricated 0: the answer always indexes an
    /// array of [`CPU_ID_BOUND`] elements.
    ///
    /// Two aligned loads and three comparisons, no system call.
    ///
    /// # Errors
    ///
    /// [`ReadError::Unknown`] or [`ReadError::OtherVersion`] for a page this build does not read,
    /// [`ReadError::Unset`] when the thread has never been switched in ([`UNSCHEDULED`]), and
    /// [`ReadError::OutOfRange`] for an id at or past [`CPU_ID_BOUND`].
    pub fn cpu(&self) -> Result<usize, ReadError> {
        match self.word(CPU_WORD_INDEX)? {
            UNSCHEDULED => Err(ReadError::Unset),
            value if value >= CPU_ID_BOUND as u64 => Err(ReadError::OutOfRange { value }),
            cpu => Ok(cpu as usize),
        }
    }
}

/// Why a [`CurrentCpuPage`] reader gave no answer. Each refusal points at a different cause, so a
/// reader can tell a frame nobody prepared from a writer of a newer layout, and both from a word
/// the kernel has not written yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ReadError {
    /// The page does not start with [`MAGIC`] or with a current-CPU magic of another version: a
    /// frame nobody prepared, or a page of another kind.
    Unknown,
    /// The page starts with a current-CPU magic whose version digit is `digit`, not the digit of
    /// this build's [`VERSION`]: a page from a writer of another layout, which this build cannot
    /// read.
    #[non_exhaustive]
    OtherVersion {
        /// The digit the page's magic ends with.
        digit: u8,
    },
    /// The word holds the value that means the kernel has not written it: [`UNSCHEDULED`] for the
    /// CPU, zero for the allowance and the tick.
    Unset,
    /// The word holds a value this build cannot use: a CPU id at or past [`CPU_ID_BOUND`], or an
    /// allowance past `usize`.
    #[non_exhaustive]
    OutOfRange {
        /// The word the page holds.
        value: u64,
    },
}

impl core::fmt::Display for ReadError {
    fn fmt(&self, output: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ReadError::Unknown => output.write_str("the page is not a current-CPU page"),
            ReadError::OtherVersion { digit } => write!(
                output,
                "the page is a current-CPU page of version digit {}, not {}",
                *digit as char, MAGIC[7] as char
            ),
            ReadError::Unset => output.write_str("the kernel has not written the word"),
            ReadError::OutOfRange { value } => {
                write!(
                    output,
                    "the page holds {value}, which this build cannot use"
                )
            }
        }
    }
}

impl core::error::Error for ReadError {}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(kani)]
mod verification;
