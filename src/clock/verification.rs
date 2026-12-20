//! **Machine-checked proofs (Kani) of the proposal policy and the wall-clock arithmetic**, run with
//! `cargo kani`. Every input is a symbolic `u64`, so each harness covers every value inside its
//! stated bound, not a sample.

use super::*;

/// Falsification: replayable `falsifications/clock.verification.a_proposal_is_accepted_only_inside_the_policy_bounds.patch`
/// `policy::decide` accepts a proposal only when the proposed time is plausible, and when the
/// clock already knows the time, only when the step lies inside the bound on its side. It also
/// accepts every proposal that meets both, so a refusal is never a surprise. This is the function
/// a compromised proposer can aim at.
#[kani::proof]
fn a_proposal_is_accepted_only_inside_the_policy_bounds() {
    let current_state = State::from(kani::any::<u64>());
    let current: u64 = kani::any();
    let proposed: u64 = kani::any();

    let verdict = policy::decide(current_state, current, proposed);

    if verdict == Status::ACCEPTED {
        assert!(policy::is_plausible(proposed));
        if current_state.is_known() {
            if proposed > current {
                assert!(proposed - current <= policy::MAXIMUM_STEP_FORWARD_NANOSECONDS);
            } else {
                assert!(current - proposed <= policy::MAXIMUM_STEP_BACKWARD_NANOSECONDS);
            }
        }
    } else {
        assert!(
            verdict == Status::REFUSED_IMPLAUSIBLE
                || verdict == Status::REFUSED_TOO_FAR_FORWARD
                || verdict == Status::REFUSED_TOO_FAR_BACKWARD
        );
    }

    // The converse for a clock that does not know the time: a plausible proposal is accepted.
    if !current_state.is_known() && policy::is_plausible(proposed) {
        assert!(verdict == Status::ACCEPTED);
    }
}

/// Falsification: replayable `falsifications/clock.verification.the_request_word_and_the_offset_round_trip.patch`
/// The wire format and the arithmetic the page's readers and writers agree on: the opcode that
/// `request` puts in the top byte comes back out of `operation`, `Operation::decode` takes
/// exactly the two defined operations with no reserved bit set in either word, refuses any other
/// opcode first, then a reserved bit of the first word, then one of a `STATE` request's second
/// word, and the offset `offset_for` computes reads back as the wall
/// time through `wall_nanoseconds`.
#[kani::proof]
fn the_request_word_and_the_offset_round_trip() {
    let opcode = Operation::from(kani::any::<u8>());
    assert!(operation(request(opcode)) == opcode);
    let word: u64 = kani::any();
    let reserved_bits = word & ((1 << OPERATION_SHIFT) - 1);
    let carried = operation(word);
    let known = carried == Operation::PROPOSE || carried == Operation::STATE;
    let argument_word: u64 = kani::any();
    let reserved_argument = carried == Operation::STATE && argument_word != 0;
    match Operation::decode(word, argument_word) {
        Ok(decoded) => {
            assert!(known && reserved_bits == 0 && !reserved_argument && decoded == carried);
        }
        Err(DecodeError::UnknownOperation { operation }) => {
            assert!(!known && operation == carried);
        }
        Err(DecodeError::ReservedBitsSet { word: 0 }) => assert!(known && reserved_bits != 0),
        Err(DecodeError::ReservedBitsSet { word: 1 }) => {
            assert!(known && reserved_bits == 0 && reserved_argument);
        }
        Err(DecodeError::ReservedBitsSet { .. }) => panic!("no third word"),
    }

    let wall: u64 = kani::any();
    let monotonic: u64 = kani::any();
    kani::assume(wall >= monotonic);
    assert!(wall_nanoseconds(offset_for(wall, monotonic), monotonic) == wall);
}

/// Falsification: replayable `falsifications/clock.verification.a_state_request_is_refused_exactly_when_its_argument_word_is_not_zero.patch`
/// A `STATE` request's second word is reserved: `Operation::decode` refuses a well-formed first
/// word exactly when the second word is not zero, and takes a `PROPOSE` request whatever its
/// second word, the proposed time, holds.
#[kani::proof]
fn a_state_request_is_refused_exactly_when_its_argument_word_is_not_zero() {
    let argument_word: u64 = kani::any();
    let state = Operation::decode(request(Operation::STATE), argument_word);
    if argument_word == 0 {
        assert!(state == Ok(Operation::STATE));
    } else {
        assert!(state == Err(DecodeError::ReservedBitsSet { word: 1 }));
    }
    let propose = Operation::decode(request(Operation::PROPOSE), argument_word);
    assert!(propose == Ok(Operation::PROPOSE));
}

/// Falsification: replayable `falsifications/clock.verification.a_reading_gives_a_wall_time_only_when_the_clock_is_known.patch`
/// `Reading::wall_nanoseconds` answers `None` for exactly the unknown state, whatever the offset,
/// and otherwise the saturating sum the free `wall_nanoseconds` gives, so an unknown clock never
/// reads as uptime since 1970.
#[kani::proof]
fn a_reading_gives_a_wall_time_only_when_the_clock_is_known() {
    let reading = Reading {
        state: State::from(kani::any::<u64>()),
        offset_nanoseconds: kani::any(),
        generation: kani::any(),
    };
    let monotonic: u64 = kani::any();
    match reading.wall_nanoseconds(monotonic) {
        None => assert!(reading.state == State::UNKNOWN),
        Some(wall) => {
            assert!(reading.state != State::UNKNOWN);
            assert!(wall == wall_nanoseconds(reading.offset_nanoseconds, monotonic));
        }
    }
}
