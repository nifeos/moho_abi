//! **The machine statistics page**: one read-only page in which a kernel keeps its machine-wide
//! counters, held as a capability rather than ambient.
//!
//! The page carries physical frames, and per cpu the ticks spent busy and idle, the context
//! switches, the interrupts taken and the run queue. This module is the one definition of where
//! each word lives, so the kernel (the one writer) and every reader agree through a dependency and
//! not through a copy of the layout. A program holds the page only by grant: a parent maps it
//! read-only at [`PAGE_VIRTUAL_ADDRESS`] in the one child that declares it.
//!
//! Each word is an `AtomicU64` the writer updates in place, one writer per word, with relaxed
//! stores and no sequence counter. A reader loads the words one at a time, so **the words are not
//! consistent with each other**: a sum of busy and idle ticks may mix two instants. [`Snapshot`]
//! is one copy of the page taken once, and it carries that same limit. The design is deliberate.
//! A reader that needs only each word's own value never waits for the writer, and the page needs
//! no lock a read-only mapping could not take.
//!
//! # Layout
//!
//! The page is [`PAGE_WORDS`] words of eight bytes: a header line of [`word::LINE_WORDS`] words,
//! then one such line per possible cpu. The header holds the magic at word 0, the frame size at 1,
//! the tick rate at 2, and the total and free frame counts at 3 and 4. Words 5 to 7 of the header
//! and words 6 and 7 of every cpu line are growth slots: the writer writes them zero and a reader
//! ignores them. Defining one, like any change a reader can see, raises [`VERSION`]'s breaking
//! part and re-mints [`MAGIC`]'s digit in one change. The page carries no version word: a reader's
//! check is the magic, whose digit is the breaking part.
//!
//! # Identity
//!
//! The identity is frozen: [`INTERFACE_ID`] is 4, [`VERSION`] is 1.0 (`1 << 16`) and [`MAGIC`] is
//! `MACHSTA1`. The crate's own [`VERSION`](crate::VERSION) does not cover this module.
//!
//! The kernel writes the counters while readers read, so the page has no safe reader over its
//! bytes: [`Snapshot::read`] and [`atomic_word`] take a pointer to the page's [`PAGE_WORDS`]
//! atomic words, never an integer address, and [`Snapshot::read_mapped`] reads the page where a
//! parent maps it.
//!
//! # BUGS
//!
//! - The words are not consistent with each other, and no sequence counter lets a reader detect a
//!   torn read.
//! - Busy time is not split into user and system time.
//! - A sample's age is bounded by the writer's tick and not by the page: a counter the writer
//!   publishes once per tick is up to one tick old, and a parked cpu keeps its last sample.
//! - The line count is fixed at [`PROCESSOR_LINES`]; a machine with more cpus does not fit.
//! - There is no swap, page-cache or block I/O counter.

use core::sync::atomic::{AtomicU64, Ordering};
use memory_address_kinds::VirtualCpuAddress;

/// The number of processor lines after the header line: one per possible processor, eight today.
/// This page's layout depends on it (see [`PAGE_WORDS`]), so it is this module's own constant and part
/// of the page's identity, frozen with [`MAGIC`], [`VERSION`] and [`INTERFACE_ID`].
///
/// It must equal `crate::current_cpu::CPU_ID_BOUND`, and a compile-time assertion below holds the
/// two together. The rule: a change to that bound fails the build until this page's
/// [`MAGIC`] digit and [`VERSION`] move in the same change, and only then does this constant
/// follow. A kernel and a reader that agree on the identity values therefore cannot disagree on the
/// layout, because the bound moves only together with the version a reader checks.
pub const PROCESSOR_LINES: usize = 8;

const _: () = assert!(
    PROCESSOR_LINES == crate::current_cpu::CPU_ID_BOUND,
    "the processor-line count moved with the CPU id bound: bump VERSION and re-mint MAGIC first"
);

/// The page's first word: what tells a prepared page from a frame nobody has written.
pub const MAGIC: [u8; 8] = *b"MACHSTA1";

/// This interface's version, 1.0: the breaking part in bits 31 to 16, the additions part in bits 15
/// to 0, held at zero, so any change a peer can see raises the breaking part. It covers every
/// number a second party compiles in: [`MAGIC`], [`PROCESSOR_LINES`], [`PAGE_WORDS`],
/// [`PAGE_CONTENT_BYTES`], [`PAGE_VIRTUAL_ADDRESS`], [`word::LINE_WORDS`], every index in
/// [`word::header`] and offset in [`word::line`], and the growth slots, which read zero. `VERSION`
/// rides on no page, only in the pair a program declares. The magic's last digit is the breaking
/// part, and a reader's check is the magic itself: a break raises both in one change.
pub const VERSION: u32 = 1 << 16;

// The magic's digit is the breaking part.
const _: () = assert!((MAGIC[7] - b'0') as u32 == VERSION >> 16);

/// This interface's identity in a program's `INTERFACES` note: 4, naming the machine statistics
/// page. The number is this interface's for good: no other interface takes it, and a format change
/// is a new version, never a new number. A program declares the pair of this id and [`VERSION`].
pub const INTERFACE_ID: u64 = 4;

/// The words the page carries: one header line, then one line per possible cpu.
pub const PAGE_WORDS: usize = word::LINE_WORDS * (1 + PROCESSOR_LINES);

/// The page's size in bytes. Far under one frame, which is the unit it is mapped as.
pub const PAGE_CONTENT_BYTES: usize = PAGE_WORDS * 8;

const _: () = assert!(
    PAGE_CONTENT_BYTES <= 4096,
    "the page must fit the frame it is mapped as"
);
const _: () = assert!(
    PAGE_CONTENT_BYTES == core::mem::size_of::<[u64; PAGE_WORDS]>(),
    "the page is exactly the words the kernel writes, eight bytes each"
);
const _: () = assert!(
    PAGE_VIRTUAL_ADDRESS.is_multiple_of(4096),
    "a mapping starts on a page boundary"
);

/// **Where a child that declares `machine_statistics` finds the page**, read-only. A pair page on the
/// address-space map ([`PAIR_PAGES`](crate::layout::PAIR_PAGES)): the program that maps the page and the one
/// child it builds agree on the address, the way they agree on the clock page's address. Under the
/// map it costs what any pair page does.
pub const PAGE_VIRTUAL_ADDRESS: u64 = crate::layout::PAIR_PAGES
    .page(VirtualCpuAddress::new(0x005F_F000))
    .start()
    .get();

pub mod word;

/// Build a fresh page's header: the magic, the frame size and the tick rate, with the growth slots
/// zero. The writer puts this into a zeroed frame once, before any counter moves.
#[must_use]
pub fn build_header(frame_size_bytes: u64, tick_hertz: u64) -> [u64; word::LINE_WORDS] {
    let mut line = [0u64; word::LINE_WORDS];
    line[word::header::MAGIC] = u64::from_le_bytes(MAGIC);
    line[word::header::FRAME_BYTES] = frame_size_bytes;
    line[word::header::TICK_HERTZ] = tick_hertz;
    line
}

/// **One word of the page, for its one writer.** Every access is relaxed, and the reason is in the
/// module documentation: each word has one writer and no reader needs the words consistent with each other.
///
/// The reference lives for `'a`, which the caller chooses and must not let outlast the mapping. A
/// reader holding a read-only mapping may only load through it, and only with
/// [`Ordering::Relaxed`]: the standard library guarantees nothing else for atomic access to
/// read-only memory. A store or a read-modify-write through a read-only page faults.
///
/// # Safety
///
/// `page` must point at a mapped, 8-byte-aligned page of [`PAGE_WORDS`] words that stays mapped for
/// `'a`, and `index` must be under [`PAGE_WORDS`].
///
/// Renamed from `counter`, which read as a count when it returns the atomic word itself; no alias.
#[inline]
pub unsafe fn atomic_word<'a>(page: *const [AtomicU64; PAGE_WORDS], index: usize) -> &'a AtomicU64 {
    debug_assert!(index < PAGE_WORDS, "the index is inside the page");
    // SAFETY: the caller's contract: in bounds, aligned, mapped for `'a`. The offset keeps the
    // pointer's provenance over the whole page.
    unsafe { &*page.cast::<AtomicU64>().add(index) }
}

/// The page where a parent maps it, as the pointer [`Snapshot::read`] and [`atomic_word`] take.
const fn mapped_page() -> *const [AtomicU64; PAGE_WORDS] {
    // The address is a `u64` and must become a pointer: refuse a target whose pointer is narrower.
    const {
        assert!(
            usize::BITS >= u64::BITS,
            "the page address must fit a pointer"
        );
    };
    PAGE_VIRTUAL_ADDRESS as usize as *const [AtomicU64; PAGE_WORDS]
}

/// One cpu's line, as a reader sees it.
///
/// Says whose line it is: a cpu in the scheduler's sense.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cpu {
    /// The cpu has taken at least one tick.
    pub online: bool,
    /// Ticks spent running something other than the idle thread.
    pub busy_ticks: u64,
    /// Ticks spent idle.
    pub idle_ticks: u64,
    /// Context switches.
    pub context_switches: u64,
    /// Interrupts taken.
    pub interrupts: u64,
    /// Runnable threads at the last tick.
    pub runnable: u64,
}

/// **The page, read once.** Each field is one word as it stood when it was read; see the module documentation
/// for why the fields are not consistent with each other. It is a 416-byte `Copy` value, copied
/// once by a reader and then passed by reference.
///
/// Kept: the type is one copy of the page taken once; the module documentation says the words in it are not consistent with each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// Bytes per frame.
    pub frame_size_bytes: u64,
    /// Ticks per second.
    pub tick_hertz: u64,
    /// Frames the allocator tracks.
    pub total_frames: u64,
    /// Frames free.
    pub free_frames: u64,
    /// Every possible cpu's line, indexed by cpu id.
    pub cpus: [Cpu; PROCESSOR_LINES],
}

impl Snapshot {
    /// Read a page from its words, or refuse it when the magic is missing: a frame nobody prepared
    /// reads as zeroes, and zero free memory is a plausible, wrong answer. A magic that differs only
    /// in its version digit is a refusal of its own. The growth slots are ignored.
    ///
    /// # Examples
    ///
    /// A reader over a page a kernel filled, here built on the host from words:
    ///
    /// ```
    /// use moho_abi::machine_statistics::{PAGE_WORDS, ReadError, Snapshot, word};
    ///
    /// let mut words = [0u64; PAGE_WORDS];
    /// words[word::header::MAGIC] = u64::from_le_bytes(*b"MACHSTA1");
    /// words[word::header::FRAME_BYTES] = 4096;
    /// words[word::header::TICK_HERTZ] = 100;
    /// words[word::header::TOTAL_FRAMES] = 32768;
    /// words[word::header::FREE_FRAMES] = 30000;
    /// words[word::cpu(0) + word::line::ONLINE] = 1;
    /// words[word::cpu(0) + word::line::BUSY_TICKS] = 25;
    /// words[word::cpu(0) + word::line::IDLE_TICKS] = 75;
    ///
    /// let s = Snapshot::from_words(&words).expect("a page the kernel prepared");
    /// assert_eq!(s.total_bytes(), 32768 * 4096);
    /// assert_eq!(s.online_cpus(), 1);
    /// assert_eq!(s.busy_ticks(), 25);
    ///
    /// // A frame nobody prepared has no answer, rather than an answer of zero.
    /// assert_eq!(Snapshot::from_words(&[0u64; PAGE_WORDS]), Err(ReadError::Unknown));
    /// ```
    ///
    ///
    /// # Errors
    ///
    /// [`ReadError::Unknown`] for a page whose first word is not a machine statistics magic, and
    /// [`ReadError::OtherVersion`] for one whose magic ends in another version digit.
    pub fn from_words(words: &[u64; PAGE_WORDS]) -> Result<Snapshot, ReadError> {
        // The magic check before any counter word is trusted: a page written by another generation
        // reads as no page at all rather than as words in the wrong places.
        let magic = words[word::header::MAGIC].to_le_bytes();
        if magic != MAGIC {
            // The first seven bytes name this page; only the version digit differs.
            if magic[..7] == MAGIC[..7] {
                return Err(ReadError::OtherVersion { digit: magic[7] });
            }
            return Err(ReadError::Unknown);
        }
        let mut cpus = [Cpu::default(); PROCESSOR_LINES];
        for (id, c) in cpus.iter_mut().enumerate() {
            let at = |offset: usize| words[word::cpu(id) + offset];
            *c = Cpu {
                online: at(word::line::ONLINE) != 0,
                busy_ticks: at(word::line::BUSY_TICKS),
                idle_ticks: at(word::line::IDLE_TICKS),
                context_switches: at(word::line::CONTEXT_SWITCHES),
                interrupts: at(word::line::INTERRUPTS),
                runnable: at(word::line::RUNNABLE),
            };
        }
        Ok(Snapshot {
            frame_size_bytes: words[word::header::FRAME_BYTES],
            tick_hertz: words[word::header::TICK_HERTZ],
            total_frames: words[word::header::TOTAL_FRAMES],
            free_frames: words[word::header::FREE_FRAMES],
            cpus,
        })
    }

    /// Read the page at `page`, a pointer to its [`PAGE_WORDS`] atomic words. A program reads the
    /// page its parent mapped with [`Snapshot::read_mapped`]; this form is for a writer's own view
    /// of the frame, such as a kernel's direct map.
    ///
    /// Every load is [`Ordering::Relaxed`]. The mapping is read-only, and the standard library
    /// guarantees only a relaxed load of at most eight bytes for atomic access to read-only memory;
    /// the words need no ordering with each other, because they are not consistent with each other
    /// by design.
    ///
    /// # Safety
    ///
    /// `page` must point at a mapped, 8-byte-aligned page of [`PAGE_WORDS`] words that stays mapped
    /// for the call. A read-only mapping is enough: the reader only loads.
    ///
    /// # Errors
    ///
    /// As [`Snapshot::from_words`].
    pub unsafe fn read(page: *const [AtomicU64; PAGE_WORDS]) -> Result<Snapshot, ReadError> {
        let mut words = [0u64; PAGE_WORDS];
        for (i, w) in words.iter_mut().enumerate() {
            // SAFETY: the caller's contract, and `i < PAGE_WORDS`.
            *w = unsafe { atomic_word(page, i) }.load(Ordering::Relaxed);
        }
        Snapshot::from_words(&words)
    }

    /// Read the page where a parent maps it, at [`PAGE_VIRTUAL_ADDRESS`].
    ///
    /// # Safety
    ///
    /// The page must be mapped, at least read-only, at [`PAGE_VIRTUAL_ADDRESS`] for the call. A
    /// parent maps it there together with the grant, so a program that holds the grant may read it.
    ///
    /// # Errors
    ///
    /// As [`Snapshot::from_words`].
    ///
    /// The address is the contract's, so the reader takes no argument.
    pub unsafe fn read_mapped() -> Result<Snapshot, ReadError> {
        // SAFETY: the caller's contract names the page at the address `mapped_page` gives.
        unsafe { Snapshot::read(mapped_page()) }
    }

    /// Bytes the allocator tracks.
    #[must_use]
    pub fn total_bytes(&self) -> u64 {
        self.total_frames.saturating_mul(self.frame_size_bytes)
    }

    /// Bytes free.
    #[must_use]
    pub fn free_capacity_bytes(&self) -> u64 {
        self.free_frames.saturating_mul(self.frame_size_bytes)
    }

    /// The sum of one counter over the online cpus, saturating: a page the reader accepted can hold
    /// any word, and no accessor panics on it.
    fn sum(&self, f: impl Fn(&Cpu) -> u64) -> u64 {
        self.cpus
            .iter()
            .filter(|c| c.online)
            .map(f)
            .fold(0, u64::saturating_add)
    }

    /// Cpus that have ticked. A count that indexes an array is a `usize`, where every other
    /// accessor returns the page's own `u64` words.
    #[must_use]
    pub fn online_cpus(&self) -> usize {
        self.cpus.iter().filter(|c| c.online).count()
    }

    /// Busy ticks over every online cpu.
    #[must_use]
    pub fn busy_ticks(&self) -> u64 {
        self.sum(|c| c.busy_ticks)
    }

    /// Idle ticks over every online cpu.
    #[must_use]
    pub fn idle_ticks(&self) -> u64 {
        self.sum(|c| c.idle_ticks)
    }

    /// Context switches over every online cpu.
    #[must_use]
    pub fn context_switches(&self) -> u64 {
        self.sum(|c| c.context_switches)
    }

    /// Interrupts over every online cpu.
    #[must_use]
    pub fn interrupts(&self) -> u64 {
        self.sum(|c| c.interrupts)
    }

    /// Runnable threads over every online cpu, as of each cpu's last tick.
    #[must_use]
    pub fn runnable(&self) -> u64 {
        self.sum(|c| c.runnable)
    }
}

/// Why a [`Snapshot`] reader gave no answer. Each refusal points at a different cause, so a reader
/// can tell a frame nobody prepared from a writer of another layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ReadError {
    /// The page does not start with [`MAGIC`] or with a machine statistics magic of another
    /// version: a frame nobody prepared, or a page of another kind.
    Unknown,
    /// The page starts with a machine statistics magic whose version digit is `digit`, not the
    /// digit of this build's [`VERSION`]: a page from a writer of another layout, which this build
    /// cannot read.
    #[non_exhaustive]
    OtherVersion {
        /// The digit the page's magic ends with.
        digit: u8,
    },
}

impl core::fmt::Display for ReadError {
    fn fmt(&self, output: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ReadError::Unknown => output.write_str("the page is not a machine statistics page"),
            ReadError::OtherVersion { digit } => write!(
                output,
                "the page is a machine statistics page of version digit {}, not {}",
                *digit as char, MAGIC[7] as char
            ),
        }
    }
}

impl core::error::Error for ReadError {}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(kani)]
mod verification;
