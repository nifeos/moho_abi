//! The current-CPU page's tests: the writer, the readers and their refusals, the thread page
//! slots, the layout, and the pinned identity.

use super::*;
use memory_address_kinds::VirtualCpuAddress;

pinned_contract! {
    /// **This interface's numbers are pinned as literals**, here and not in the crate's own pinned
    /// lists, because this module's [`VERSION`] covers them and the crate's does not. A change to
    /// any of them is a new version of the interface, so it fails here first.
    /// `every_public_number_is_pinned` reads this module's public constants against the `PINS`
    /// this list makes, so one added to this module without its pin fails there.
    crate::current_cpu::MAGIC => *b"CURRCPU1",
    crate::current_cpu::VERSION => 0x0001_0000,
    crate::current_cpu::INTERFACE_ID => 10,
    crate::current_cpu::UNSCHEDULED => 0xFFFF_FFFF_FFFF_FFFF,
    crate::current_cpu::CPU_ID_BOUND => 8,
    crate::current_cpu::CPU_OFFSET_BYTES => 8,
    crate::current_cpu::PAGE_CONTENT_BYTES => 32,
    crate::current_cpu::WORDS => 4,
    crate::current_cpu::THREAD_PAGE_SLOTS => 16,
    crate::current_cpu::PAGE_VIRTUAL_ADDRESS => VirtualCpuAddress::new(0x7FFF_F000),
}

/// `build_page`'s bytes at the alignment `publish` and `new` require; a bare
/// `[u8; PAGE_CONTENT_BYTES]` is 1-aligned, and Miri reports the unaligned `&AtomicU64`.
/// Buffers are reached through `as_mut_ptr`, read-only tests included, because Miri refuses an
/// `&AtomicU64` over an immutable binding (the module's BUGS). Every call is a
/// method that borrows the buffer for exactly that call, the one place the tests argue safety.
#[repr(C, align(8))]
struct Aligned([u8; PAGE_CONTENT_BYTES]);

impl Aligned {
    fn frame(&mut self) -> *mut [AtomicU64; WORDS] {
        self.0.as_mut_ptr().cast()
    }

    /// Store `word` in the CPU word the way a writer built with another bound or an older
    /// layout could, which `publish` refuses in a debug build.
    fn write_cpu_word(&mut self, word: u64) {
        let at = CPU_OFFSET;
        self.0[at..at + 8].copy_from_slice(&word.to_le_bytes());
    }

    fn publish(&mut self, cpu: u64) {
        // SAFETY: `self` is a live, 8-aligned buffer of exactly `PAGE_CONTENT_BYTES`, borrowed
        // mutably for the call, so this thread is its only writer.
        unsafe { publish(self.frame(), cpu) }
    }

    /// [`CurrentCpuPage::cpu`] over this buffer. The page value never leaves the call, so it
    /// cannot outlive the buffer it names.
    fn cpu(&mut self) -> Result<usize, ReadError> {
        // SAFETY: as `publish`; the page is read and dropped while `self` is borrowed.
        unsafe { CurrentCpuPage::new(self.frame()) }.cpu()
    }

    /// [`CurrentCpuPage::allowance`] over this buffer, under `cpu`'s argument.
    fn allowance(&mut self) -> Result<NonZeroUsize, ReadError> {
        // SAFETY: as `cpu`.
        unsafe { CurrentCpuPage::new(self.frame()) }.allowance()
    }

    /// [`CurrentCpuPage::tick_hertz`] over this buffer, under `cpu`'s argument.
    fn tick_hertz(&mut self) -> Result<NonZeroU64, ReadError> {
        // SAFETY: as `cpu`.
        unsafe { CurrentCpuPage::new(self.frame()) }.tick_hertz()
    }
}

fn aligned_page() -> Aligned {
    Aligned(build_page())
}

/// The round trip: a fresh page, a published core, the id read back the way a mapped frame
/// would be named.
#[test]
fn a_published_cpu_reads_back() {
    let mut bytes = aligned_page();
    bytes.publish(2);
    assert_eq!(bytes.cpu(), Ok(2));
}

/// **Zero is an answer, not an absence**, which is the whole reason the unset state is a magic
/// and a sentinel rather than a zeroed word.
#[test]
fn cpu_zero_is_a_real_answer() {
    let mut bytes = aligned_page();
    bytes.publish(0);
    assert_eq!(bytes.cpu(), Ok(0));
}

/// A frame nobody prepared reads as unknown, not as CPU 0.
#[test]
fn a_zeroed_frame_reads_as_unknown() {
    let mut zeroed = Aligned([0u8; PAGE_CONTENT_BYTES]);
    assert_eq!(zeroed.cpu(), Err(ReadError::Unknown));
}

/// A prepared page whose thread has never been switched in reads as unknown, and the sentinel
/// that makes that true is written by `build_page` rather than left to a zeroed frame.
#[test]
fn a_thread_that_never_ran_reads_as_unknown() {
    let mut bytes = aligned_page();
    assert_eq!(
        &bytes.0[CPU_OFFSET..CPU_OFFSET + 8],
        &UNSCHEDULED.to_le_bytes()
    );
    assert_eq!(bytes.cpu(), Err(ReadError::Unset));
}

/// An unrecognized magic refuses the answer even when the word after it is a plausible core
/// id: the magic check runs first, the discipline `crate::counter_frequency`'s equivalent
/// test pins.
#[test]
fn an_unrecognized_magic_reads_as_unknown() {
    let mut bytes = aligned_page();
    bytes.0[MAGIC_OFFSET_BYTES] ^= 0xff;
    bytes.publish(1);
    assert_eq!(bytes.cpu(), Err(ReadError::Unknown));
    assert_eq!(bytes.allowance(), Err(ReadError::Unknown));
    assert_eq!(bytes.tick_hertz(), Err(ReadError::Unknown));
}

/// A magic that matches in all but its version digit is a refusal of its own, naming the
/// digit, so a reader can tell a newer kernel's page from a frame nobody prepared.
#[test]
fn a_magic_of_another_version_is_its_own_refusal() {
    let mut bytes = Aligned(build_page_with(NonZeroU64::new(4), NonZeroU64::new(100)));
    bytes.publish(1);
    bytes.0[MAGIC_OFFSET_BYTES + 7] = b'2';
    let refused = ReadError::OtherVersion { digit: b'2' };
    assert_eq!(bytes.cpu(), Err(refused));
    assert_eq!(bytes.allowance(), Err(refused));
    assert_eq!(bytes.tick_hertz(), Err(refused));
}

/// Publishing twice is what a migration looks like from this page's side: the second write
/// wins and nothing carries over from the first.
#[test]
fn a_migration_overwrites_rather_than_accumulates() {
    let mut bytes = aligned_page();
    bytes.publish(3);
    bytes.publish(1);
    assert_eq!(bytes.cpu(), Ok(1));
}

/// Every CPU id this kernel can hand out survives the round trip, including the top of the
/// range, so a sentinel chosen badly (say `CPU_ID_BOUND`) would fail here.
#[test]
fn every_id_in_the_bound_round_trips() {
    let mut bytes = aligned_page();
    for id in 0..CPU_ID_BOUND {
        bytes.publish(id as u64);
        assert_eq!(bytes.cpu(), Ok(id));
    }
}

/// An id one below the bound is accepted and an id at the bound is refused, so a writer built
/// with a larger bound degrades to "unknown" instead of handing out an index past the array.
#[test]
fn an_id_past_the_bound_reads_as_unknown() {
    let mut bytes = aligned_page();
    bytes.publish(CPU_ID_BOUND as u64 - 1);
    assert_eq!(bytes.cpu(), Ok(CPU_ID_BOUND - 1));
    for value in [CPU_ID_BOUND as u64, CPU_ID_BOUND as u64 + 1] {
        bytes.write_cpu_word(value);
        assert_eq!(bytes.cpu(), Err(ReadError::OutOfRange { value }));
    }
    bytes.write_cpu_word(UNSCHEDULED);
    assert_eq!(bytes.cpu(), Err(ReadError::Unset));
}

/// **The allowance reads back, and a page built without one has no answer**, which is what keeps
/// a standard library's available parallelism from fabricating a count on a page nobody gave one.
#[test]
fn the_allowance_reads_back_and_none_is_unknown() {
    let mut with = Aligned(build_page_with(NonZeroU64::new(4), NonZeroU64::new(100)));
    let mut without = aligned_page();
    assert_eq!(with.allowance().map(|n| n.get()), Ok(4));
    assert_eq!(without.allowance(), Err(ReadError::Unset));
    assert_eq!(
        with.cpu(),
        Err(ReadError::Unset),
        "an allowance is not a CPU"
    );
}

/// **The tick reads back from its own word, and a page built without one has no answer**, so
/// a reader never divides a counter by a fabricated zero, and never takes the allowance for it.
#[test]
fn the_tick_reads_back_and_none_is_unknown() {
    let mut with = Aligned(build_page_with(NonZeroU64::new(4), NonZeroU64::new(100)));
    let mut without = Aligned(build_page_with(NonZeroU64::new(4), None));
    assert_eq!(with.tick_hertz().map(|n| n.get()), Ok(100));
    assert_eq!(without.tick_hertz(), Err(ReadError::Unset));
    let mut zeroed = aligned_page();
    assert_eq!(zeroed.tick_hertz(), Err(ReadError::Unset));
}

/// Every thread page slot is inside `PROCESS_PAGES`, slot 0 is the page every thread read
/// before 812, and there is no slot past the band.
#[test]
fn the_thread_page_slots_fill_the_process_pages_band() {
    assert_eq!(thread_page_virtual_address(0), Some(PAGE_VIRTUAL_ADDRESS));
    for k in 0..THREAD_PAGE_SLOTS {
        let virtual_address = thread_page_virtual_address(k).unwrap();
        assert!(crate::layout::PROCESS_PAGES.contains(virtual_address));
    }
    assert_eq!(thread_page_virtual_address(THREAD_PAGE_SLOTS), None);
    assert_eq!(THREAD_PAGE_SLOTS, 16);
    // One page apart, so no two threads share a slot's page.
    assert_eq!(
        thread_page_virtual_address(1),
        PAGE_VIRTUAL_ADDRESS.checked_sub(crate::layout::PAGE_BYTES)
    );
}

/// The magic is the one every published program's standard library compares, so a change to it
/// is a break that no reader built from this crate would notice, since each takes its copy from
/// here: only a program built earlier does.
#[test]
fn the_magic_is_the_one_published_programs_compare() {
    assert_eq!(&MAGIC, b"CURRCPU1");
    assert_eq!(VERSION, 1 << 16);
}

/// The layout constants do not overlap and the page fits in one frame and one cache line,
/// pinned so a mutant swapping an offset is caught here rather than by a wrong core id on real
/// hardware. The shape `crate::counter_frequency`'s `the_layout_offsets_do_not_overlap` uses.
#[test]
#[allow(clippy::assertions_on_constants)]
fn the_layout_offsets_do_not_overlap() {
    assert_eq!(CPU_OFFSET_BYTES, 8);
    assert_eq!(ALLOWANCE_OFFSET_BYTES, 16);
    assert_eq!(TICK_HERTZ_OFFSET_BYTES, 24);
    assert_eq!(PAGE_CONTENT_BYTES, 32);
    assert_eq!(WORDS, 4);
    assert!(
        PAGE_CONTENT_BYTES <= 64,
        "the page must fit in one cache line"
    );
    assert!(PAGE_CONTENT_BYTES < 4096, "the page must fit in one frame");
}

/// **The page shares the stack's last-level table**, which is what makes the mapping cost only
/// its leaf. A 4 KiB-granule L3 covers 2 MiB on all three architectures, so two addresses share
/// one when they agree above bit 21.
#[test]
#[allow(clippy::assertions_on_constants)]
fn the_page_shares_the_stacks_last_level_table() {
    assert!(PAGE_VIRTUAL_ADDRESS.is_multiple_of(4096));
    assert!(crate::layout::PROCESS_PAGES.contains(PAGE_VIRTUAL_ADDRESS));
    assert_eq!(
        PAGE_VIRTUAL_ADDRESS.get() >> 21,
        crate::layout::STACK_TOP_PAGE_VIRTUAL_ADDRESS.get() >> 21,
        "not in the stack's 2 MiB, so the mapping buys an L3 of its own"
    );
}

/// **Each refusal prints its cause and is an error.**
#[test]
fn each_refusal_prints_its_cause_and_is_an_error() {
    extern crate std;
    use std::string::ToString;

    fn is_an_error(_: &dyn core::error::Error) {}
    assert_eq!(
        ReadError::Unknown.to_string(),
        "the page is not a current-CPU page"
    );
    assert_eq!(
        ReadError::OtherVersion { digit: b'2' }.to_string(),
        "the page is a current-CPU page of version digit 2, not 1"
    );
    assert_eq!(
        ReadError::Unset.to_string(),
        "the kernel has not written the word"
    );
    assert_eq!(
        ReadError::OutOfRange { value: 9 }.to_string(),
        "the page holds 9, which this build cannot use"
    );
    is_an_error(&ReadError::Unknown);
}
