//! Machine-checked proofs (Kani) of the served-versions word: the reader accepts exactly the words
//! a server could send, each of them encodes back to itself and none reads as a refusal. Behind
//! `#[cfg(kani)]`, so only `cargo kani` compiles them.

use crate::served_versions::ServedVersions;

/// Falsification: replayable
/// `falsifications/served_versions.verification.every_accepted_word_round_trips_and_reads_as_a_result.patch`
/// **Every word [`ServedVersions::from_word`] accepts encodes back to itself, and reads as a
/// result**, never as a service refusal (bit 63 clear), with each breaking part below `0x8000`.
#[kani::proof]
fn every_accepted_word_round_trips_and_reads_as_a_result() {
    let word: u64 = kani::any();
    if let Ok(set) = ServedVersions::from_word(word) {
        assert!(set.word() == word);
        assert!(word >> 63 == 0);
        assert!(word >> 31 & 1 == 0);
        let current = (word & 0xffff_ffff) as u32;
        let previous = (word >> 32) as u32;
        assert!(current != 0);
        assert!(previous == 0 || previous >> 16 < current >> 16);
    }
}

/// Falsification: replayable
/// `falsifications/served_versions.verification.a_set_serves_a_minimum_exactly_by_its_generation.patch`
/// **A set serves a minimum exactly when one of its versions has the minimum's breaking part and
/// an additions part at least the minimum's**, and then it answers that version.
#[kani::proof]
fn a_set_serves_a_minimum_exactly_by_its_generation() {
    let word: u64 = kani::any();
    let minimum: u32 = kani::any();
    if let Ok(set) = ServedVersions::from_word(word) {
        let fits = |version: u32| {
            version != 0 && version >> 16 == minimum >> 16 && version & 0xffff >= minimum & 0xffff
        };
        let current = (word & 0xffff_ffff) as u32;
        let previous = (word >> 32) as u32;
        match set.serving(minimum) {
            Ok(version) => {
                assert!(fits(version.word()));
                assert!(version.word() == current || version.word() == previous);
            }
            Err(refusal) => {
                assert!(!fits(current) && !fits(previous));
                assert!(refusal.minimum == minimum && refusal.served == word);
            }
        }
    }
}
