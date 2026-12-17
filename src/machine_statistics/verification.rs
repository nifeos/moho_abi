//! **Machine-checked proofs (Kani) of the machine statistics page's reader**, run with `cargo
//! kani`. The reader admits a page exactly when its magic matches, copies every field from its
//! words, and every accessor is total over an admitted page. No proof covers the caller's promise
//! that the pointer names a mapped page, which Kani cannot see.

use super::*;

use super::*;

/// A page of any 64 words.
fn any_words() -> [u64; PAGE_WORDS] {
    kani::any()
}

/// **The reader admits a page exactly when its magic word matches, and copies every field from
/// its word.** Over every page: a refusal exactly when the magic word differs, `OtherVersion`
/// exactly when only its last byte does, and otherwise each header field and each cpu field
/// equals its word, with `online` the nonzero test of the first word of the line.
/// Falsification: replayable `falsifications/machine_statistics.verification.the_reader_admits_exactly_the_pages_it_names.patch`
#[kani::proof]
#[kani::unwind(10)]
fn the_reader_admits_exactly_the_pages_it_names() {
    let words = any_words();
    let magic = words[word::header::MAGIC];
    let admitted = magic == u64::from_le_bytes(MAGIC);
    let same_name = magic << 8 == u64::from_le_bytes(MAGIC) << 8;
    match Snapshot::from_words(&words) {
        Err(ReadError::Unknown) => assert!(!same_name),
        Err(ReadError::OtherVersion { digit }) => {
            assert!(same_name && !admitted);
            assert_eq!(digit, (magic >> 56) as u8);
        }
        Ok(s) => {
            assert!(admitted);
            assert_eq!(s.frame_size_bytes, words[word::header::FRAME_BYTES]);
            assert_eq!(s.tick_hertz, words[word::header::TICK_HERTZ]);
            assert_eq!(s.total_frames, words[word::header::TOTAL_FRAMES]);
            assert_eq!(s.free_frames, words[word::header::FREE_FRAMES]);
            for (id, c) in s.cpus.iter().enumerate() {
                let at = word::cpu(id);
                assert_eq!(c.online, words[at + word::line::ONLINE] != 0);
                assert_eq!(c.busy_ticks, words[at + word::line::BUSY_TICKS]);
                assert_eq!(c.idle_ticks, words[at + word::line::IDLE_TICKS]);
                assert_eq!(c.context_switches, words[at + word::line::CONTEXT_SWITCHES]);
                assert_eq!(c.interrupts, words[at + word::line::INTERRUPTS]);
                assert_eq!(c.runnable, words[at + word::line::RUNNABLE]);
            }
        }
    }
}

/// **Every accessor of a snapshot of any admitted page returns without panicking**, and the
/// byte totals saturate where the product would overflow.
/// Falsification: replayable `falsifications/machine_statistics.verification.every_reading_is_total_over_an_admitted_page.patch`
#[kani::proof]
#[kani::unwind(10)]
fn every_reading_is_total_over_an_admitted_page() {
    let mut words = any_words();
    words[word::header::MAGIC] = u64::from_le_bytes(MAGIC);
    let s = Snapshot::from_words(&words).unwrap();
    let _ = (s.busy_ticks(), s.idle_ticks(), s.context_switches());
    let _ = (s.interrupts(), s.runnable(), s.online_cpus());
    let (total, free) = (s.total_bytes(), s.free_capacity_bytes());
    assert_eq!(total, s.total_frames.saturating_mul(s.frame_size_bytes));
    assert_eq!(free, s.free_frames.saturating_mul(s.frame_size_bytes));
}

/// **A built header followed by zeroes reads back as an empty page**: the frame size and tick
/// rate it was built with, no online cpu, every total zero.
/// Falsification: replayable `falsifications/machine_statistics.verification.a_built_header_reads_back_as_an_empty_page.patch`
#[kani::proof]
#[kani::unwind(10)]
fn a_built_header_reads_back_as_an_empty_page() {
    let (frame_size_bytes, tick_hertz): (u64, u64) = (kani::any(), kani::any());
    let mut words = [0u64; PAGE_WORDS];
    words[..word::LINE_WORDS].copy_from_slice(&build_header(frame_size_bytes, tick_hertz));
    let s = Snapshot::from_words(&words).unwrap();
    assert_eq!(s.frame_size_bytes, frame_size_bytes);
    assert_eq!(s.tick_hertz, tick_hertz);
    assert_eq!(s.online_cpus(), 0);
    assert_eq!(s.total_frames, 0);
    assert_eq!(s.free_frames, 0);
    assert_eq!(s.busy_ticks(), 0);
    assert_eq!(s.total_bytes(), 0);
}
