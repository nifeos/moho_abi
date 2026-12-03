//! **Machine-checked proofs (Kani) of the counter frequency page's reader and writer**, run with
//! `cargo kani`. The reader's decisions are the magic compare and the band, and the writer's
//! promise is that the reader gets the number back. No proof covers the caller's promise that the
//! page is mapped, which Kani cannot see.

use super::*;

/// Falsification: replayable `falsifications/counter_frequency.verification.read_answers_by_the_magic_and_the_band.patch`
/// **`read` answers by the magic and then the band**, over every 16-byte frame: `Unknown` when
/// the first seven bytes differ from the magic's, `OtherVersion` when only the eighth does, and
/// otherwise the little-endian `u64` of the next eight bytes when it is plausible, or
/// `OutsideBand` when it is not.
#[kani::proof]
fn read_answers_by_the_magic_and_the_band() {
    let bytes: [u8; PAGE_CONTENT_BYTES] = kani::any();
    let mut rate = [0u8; 8];
    rate.copy_from_slice(&bytes[8..16]);
    let hertz = u64::from_le_bytes(rate);
    let answer = CounterFrequencyPage::read(&bytes);
    if bytes[..7] != MAGIC[..7] {
        assert_eq!(answer, Err(ReadError::Unknown));
    } else if bytes[7] != MAGIC[7] {
        assert_eq!(answer, Err(ReadError::OtherVersion { digit: bytes[7] }));
    } else if is_plausible(hertz) {
        assert_eq!(answer.map(NonZeroU64::get), Ok(hertz));
    } else {
        assert_eq!(answer, Err(ReadError::OutsideBand { hertz }));
    }
}

/// Falsification: replayable `falsifications/counter_frequency.verification.a_built_page_reads_back_its_rate.patch`
/// **A built page reads back its rate**: for any plausible `u64`, `build_page(x)` read through
/// the pointer reader is `x`.
#[kani::proof]
fn a_built_page_reads_back_its_rate() {
    let hertz: u64 = kani::any();
    kani::assume(is_plausible(hertz));
    let bytes = build_page(hertz).unwrap();
    let page = CounterFrequencyPage { base: &bytes };
    assert_eq!(page.hertz().map(NonZeroU64::get), Ok(hertz));
}

/// Falsification: replayable `falsifications/counter_frequency.verification.the_writer_refuses_exactly_the_rates_outside_the_band.patch`
/// **The writer refuses exactly the rates outside the band**: for any `u64`, `build_page(x)` is
/// a page when `x` is plausible and `OutsideBand { hertz: x }` when it is not, so no page the
/// writer builds is one the reader refuses.
#[kani::proof]
fn the_writer_refuses_exactly_the_rates_outside_the_band() {
    let hertz: u64 = kani::any();
    match build_page(hertz) {
        Ok(_) => assert!(is_plausible(hertz)),
        Err(error) => {
            assert!(!is_plausible(hertz));
            assert_eq!(error, BuildPageError::OutsideBand { hertz });
        }
    }
}
