//! The machine statistics page's tests: the builder, the reader and its refusals, the layout and
//! the pinned identity.

extern crate std;

use super::*;
use std::string::ToString;

pinned_contract! {
    /// **This interface's numbers are pinned as literals**, here and not in the crate's own pinned
    /// lists, because this module's [`VERSION`] covers them and the crate's does not. A change to
    /// any of them is a new version of the interface, so it fails here first.
    /// `every_public_number_is_pinned` reads this module's public constants against the `PINS`
    /// this list makes, so one added to this module without its pin fails there.
    crate::machine_statistics::PROCESSOR_LINES => 8,
    crate::machine_statistics::MAGIC => *b"MACHSTA1",
    crate::machine_statistics::VERSION => 0x0001_0000,
    crate::machine_statistics::INTERFACE_ID => 4,
    crate::machine_statistics::PAGE_WORDS => 72,
    crate::machine_statistics::PAGE_CONTENT_BYTES => 576,
    crate::machine_statistics::PAGE_VIRTUAL_ADDRESS => VirtualCpuAddress::new(0x005F_F000),
    crate::machine_statistics::word::LINE_WORDS => 8,
    crate::machine_statistics::word::header::MAGIC => 0,
    crate::machine_statistics::word::header::FRAME_BYTES => 1,
    crate::machine_statistics::word::header::TICK_HERTZ => 2,
    crate::machine_statistics::word::header::TOTAL_FRAMES => 3,
    crate::machine_statistics::word::header::FREE_FRAMES => 4,
    crate::machine_statistics::word::line::ONLINE => 0,
    crate::machine_statistics::word::line::BUSY_TICKS => 1,
    crate::machine_statistics::word::line::IDLE_TICKS => 2,
    crate::machine_statistics::word::line::CONTEXT_SWITCHES => 3,
    crate::machine_statistics::word::line::INTERRUPTS => 4,
    crate::machine_statistics::word::line::RUNNABLE => 5,
}

/// **Each refusal prints its cause and is an error.**
#[test]
fn each_refusal_prints_its_cause_and_is_an_error() {
    fn is_an_error(_: &dyn core::error::Error) {}
    assert_eq!(
        ReadError::Unknown.to_string(),
        "the page is not a machine statistics page"
    );
    assert_eq!(
        ReadError::OtherVersion { digit: b'2' }.to_string(),
        "the page is a machine statistics page of version digit 2, not 1"
    );
    is_an_error(&ReadError::Unknown);
}

fn prepared() -> [u64; PAGE_WORDS] {
    let mut w = [0u64; PAGE_WORDS];
    w[..word::LINE_WORDS].copy_from_slice(&build_header(4096, 100));
    w
}

/// Falsification: replayable `falsifications/machine_statistics.tests.the_processor_line_count_equals_the_cpu_id_bound.patch`
#[test]
fn the_processor_line_count_equals_the_cpu_id_bound() {
    assert_eq!(PROCESSOR_LINES, crate::current_cpu::CPU_ID_BOUND);
}

#[test]
fn every_line_is_its_own_cache_line() {
    assert_eq!(word::cpu(0), 8);
    assert_eq!(
        word::cpu(PROCESSOR_LINES - 1) + word::LINE_WORDS,
        PAGE_WORDS
    );
}

#[test]
fn an_offline_cpu_counts_for_nothing_even_if_its_words_are_not_zero() {
    let mut w = prepared();
    w[word::cpu(1) + word::line::ONLINE] = 1;
    w[word::cpu(1) + word::line::CONTEXT_SWITCHES] = 7;
    w[word::cpu(3) + word::line::CONTEXT_SWITCHES] = 1000; // never ticked
    let s = Snapshot::from_words(&w).unwrap();
    assert_eq!(s.online_cpus(), 1);
    assert_eq!(s.context_switches(), 7);
}

#[test]
fn the_header_carries_what_a_reader_needs_to_print_units() {
    let s = Snapshot::from_words(&prepared()).unwrap();
    assert_eq!((s.frame_size_bytes, s.tick_hertz), (4096, 100));
}

#[test]
fn a_page_without_the_magic_has_no_answer() {
    let mut w = prepared();
    w[word::header::MAGIC] ^= 1;
    assert_eq!(Snapshot::from_words(&w), Err(ReadError::Unknown));
}

/// **A page of another generation reads as no page at all**, and says so: a magic that differs
/// only in its version digit is refused as `OtherVersion`, so a reader built against one layout
/// cannot print another layout's words in its own places.
#[test]
fn a_page_of_another_version_has_no_answer() {
    let mut w = prepared();
    w[word::header::MAGIC] = u64::from_le_bytes(*b"MACHSTA2");
    assert_eq!(
        Snapshot::from_words(&w),
        Err(ReadError::OtherVersion { digit: b'2' })
    );
}

/// **The header's growth slots are ignored**: the writer writes them zero, and a reader that
/// finds them set still reads the page. The page of the first layout, which kept its version in
/// word 5, is refused by its magic, not by that word.
#[test]
fn the_growth_slots_are_ignored() {
    let mut w = prepared();
    for slot in &mut w[word::header::FREE_FRAMES + 1..word::LINE_WORDS] {
        assert_eq!(*slot, 0, "the writer writes a growth slot zero");
        *slot = u64::MAX;
    }
    assert_eq!(Snapshot::from_words(&w), Snapshot::from_words(&prepared()));
}

/// **Every accessor sums only the online cpus, and each answers its own word.** Two online
/// cpus carry distinct values in every counter and a third, offline, carries values that would
/// show if it were counted. Distinct non-0, non-1 values separate an accessor from a constant
/// and from its neighbors. Found by mutation testing.
#[test]
fn each_total_is_its_own_counter_summed_over_online_cpus_only() {
    let mut w = prepared();
    w[word::header::TOTAL_FRAMES] = 11;
    w[word::header::FREE_FRAMES] = 5;
    for (id, base) in [(0, 10u64), (2, 100)] {
        let at = word::cpu(id);
        w[at + word::line::ONLINE] = 1;
        w[at + word::line::BUSY_TICKS] = base + 1;
        w[at + word::line::IDLE_TICKS] = base + 2;
        w[at + word::line::CONTEXT_SWITCHES] = base + 3;
        w[at + word::line::INTERRUPTS] = base + 4;
        w[at + word::line::RUNNABLE] = base + 5;
    }
    let off = word::cpu(1);
    for k in 1..=5 {
        w[off + k] = 1_000_000;
    }
    let s = Snapshot::from_words(&w).unwrap();
    assert_eq!(s.total_bytes(), 11 * 4096);
    assert_eq!(s.free_capacity_bytes(), 5 * 4096);
    assert_eq!(s.online_cpus(), 2);
    assert_eq!(s.busy_ticks(), 11 + 101);
    assert_eq!(s.idle_ticks(), 12 + 102);
    assert_eq!(s.context_switches(), 13 + 103);
    assert_eq!(s.interrupts(), 14 + 104);
    assert_eq!(s.runnable(), 15 + 105);
}

/// **No accessor panics, and each saturates, on a page the reader accepted.** Every counter at
/// `u64::MAX` under a valid header is a page a foreign or corrupted writer could leave.
#[test]
fn a_page_of_maximal_counters_saturates_every_reading() {
    let mut w = prepared();
    w[word::header::TOTAL_FRAMES] = u64::MAX;
    w[word::header::FREE_FRAMES] = u64::MAX;
    for id in 0..PROCESSOR_LINES {
        for offset in 0..=word::line::RUNNABLE {
            w[word::cpu(id) + offset] = u64::MAX;
        }
    }
    let s = Snapshot::from_words(&w).unwrap();
    assert_eq!(s.online_cpus(), PROCESSOR_LINES);
    assert_eq!(s.total_bytes(), u64::MAX);
    assert_eq!(s.free_capacity_bytes(), u64::MAX);
    assert_eq!(s.busy_ticks(), u64::MAX);
    assert_eq!(s.idle_ticks(), u64::MAX);
    assert_eq!(s.context_switches(), u64::MAX);
    assert_eq!(s.interrupts(), u64::MAX);
    assert_eq!(s.runnable(), u64::MAX);
}

/// A page frame, aligned as a mapping is, for the tests that go through the `unsafe` reader.
#[repr(align(4096))]
struct Frame([u64; PAGE_WORDS]);

/// **The `unsafe` reader over a real buffer.** A header and one cpu line are written through
/// the same atomic view the kernel's writer uses, and `read` returns exactly them. The frame is
/// reached through `as_mut_ptr` so the pointer carries provenance over the whole buffer.
#[test]
fn read_returns_what_the_writer_stored_through_atomic_word() {
    let mut frame = Frame([0; PAGE_WORDS]);
    // Through `&raw mut`, so the stores below have write provenance over the whole buffer.
    let page: *const [AtomicU64; PAGE_WORDS] = (&raw mut frame.0).cast_const().cast();
    for (i, word) in build_header(4096, 100).iter().enumerate() {
        // SAFETY: `frame` is aligned, `PAGE_WORDS` long and lives past every use below.
        unsafe { atomic_word(page, i) }.store(*word, Ordering::Relaxed);
    }
    let line = word::cpu(2);
    for (offset, value) in [
        (word::line::ONLINE, 1),
        (word::line::BUSY_TICKS, 9),
        (word::line::RUNNABLE, 3),
    ] {
        // SAFETY: as above; `line + offset < PAGE_WORDS`.
        unsafe { atomic_word(page, line + offset) }.store(value, Ordering::Relaxed);
    }
    // SAFETY: the same buffer, still live.
    let s = unsafe { Snapshot::read(page) }.expect("a prepared frame");
    assert_eq!((s.frame_size_bytes, s.tick_hertz), (4096, 100));
    assert_eq!(s.online_cpus(), 1);
    assert_eq!((s.busy_ticks(), s.runnable()), (9, 3));
}

/// **A frame nobody prepared reads as no page through the `unsafe` reader.** The frame is mutable
/// and reached through `&raw mut`, because `Snapshot::read` forms an `&AtomicU64` over each word
/// and Miri refuses one over a binding Rust may assume never changes; the module's `BUGS` section
/// records what that means for a real read-only mapping.
#[test]
fn read_of_an_unprepared_frame_is_refused() {
    let mut frame = Frame([0; PAGE_WORDS]);
    // SAFETY: an aligned, live frame of `PAGE_WORDS` words, and the reader only loads.
    let read = unsafe { Snapshot::read((&raw mut frame.0).cast_const().cast()) };
    assert_eq!(read, Err(ReadError::Unknown));
}
