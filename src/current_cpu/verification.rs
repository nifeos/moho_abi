//! **Machine-checked proofs (Kani) of the current-CPU page's readers and writer**, run with
//! `cargo kani`. The reader's decisions are the magic compare, the sentinel and the bound; the
//! writer's one promise is that the reader gets its words back. No proof covers the caller's
//! promise that the address names a mapped page, which Kani cannot see.

use super::*;

/// A frame at the alignment the reader requires.
#[repr(C, align(8))]
struct Aligned([u8; PAGE_CONTENT_BYTES]);

fn word(bytes: &[u8; PAGE_CONTENT_BYTES], at: usize) -> u64 {
    let mut raw = [0u8; 8];
    raw.copy_from_slice(&bytes[at..at + 8]);
    u64::from_le_bytes(raw)
}

/// Falsification: replayable `falsifications/current_cpu.verification.the_readers_answer_only_what_the_page_holds.patch`
/// **Each reader answers `Ok` exactly when the magic matches and its word is a real answer**,
/// over every 32-byte frame: the CPU when it is neither the sentinel nor at or past the bound,
/// the allowance and the tick when they are nonzero.
#[kani::proof]
fn the_readers_answer_only_what_the_page_holds() {
    let mut frame = Aligned(kani::any());
    let bytes = frame.0;
    // SAFETY: `frame` is a live, 8-aligned buffer of exactly `PAGE_CONTENT_BYTES`.
    let page = unsafe { CurrentCpuPage::new(frame.0.as_mut_ptr().cast()) };
    let magic_matches = bytes[..8] == MAGIC;
    let cpu = word(&bytes, CPU_OFFSET);
    let allowance = word(&bytes, ALLOWANCE_OFFSET_BYTES);
    let tick = word(&bytes, TICK_HERTZ_OFFSET_BYTES);
    if magic_matches && cpu != UNSCHEDULED && cpu < CPU_ID_BOUND as u64 {
        assert_eq!(page.cpu(), Ok(cpu as usize));
    } else {
        assert!(page.cpu().is_err());
    }
    if magic_matches && allowance != 0 {
        assert_eq!(page.allowance().map(|n| n.get() as u64), Ok(allowance));
    } else {
        assert!(page.allowance().is_err());
    }
    if magic_matches && tick != 0 {
        assert_eq!(page.tick_hertz().map(NonZeroU64::get), Ok(tick));
    } else {
        assert!(page.tick_hertz().is_err());
    }
}

/// Falsification: replayable `falsifications/current_cpu.verification.a_built_page_reads_back_its_words.patch`
/// **A built page reads back its allowance and tick, and reads the CPU as unknown**, for every
/// pair of values, absent or not.
#[kani::proof]
fn a_built_page_reads_back_its_words() {
    let allowance = NonZeroU64::new(kani::any());
    let tick = NonZeroU64::new(kani::any());
    let mut frame = Aligned(build_page_with(allowance, tick));
    // SAFETY: `frame` is a live, 8-aligned buffer of exactly `PAGE_CONTENT_BYTES`.
    let page = unsafe { CurrentCpuPage::new(frame.0.as_mut_ptr().cast()) };
    assert_eq!(
        page.allowance().map(|n| n.get() as u64).ok(),
        allowance.map(NonZeroU64::get)
    );
    assert_eq!(page.tick_hertz().ok(), tick);
    assert_eq!(page.cpu(), Err(ReadError::Unset));
}
