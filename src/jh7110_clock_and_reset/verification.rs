//! Machine-checked proofs (Kani) of the JH7110 clock and reset interface's builder and readers: a
//! server's decoder accepts exactly the requests the module documentation defines and each
//! rebuilds to its words, the builder builds exactly for the documented operations and indexes,
//! and a bring-up summary is accepted exactly by its layout and reads back. Behind `#[cfg(kani)]`,
//! so only `cargo kani` compiles them.

use super::*;

/// Falsification: replayable
/// `falsifications/jh7110_clock_and_reset.verification.a_request_is_accepted_exactly_by_the_rule_and_rebuilds.patch`
/// **A server's decoder accepts exactly the requests the documentation defines, and each rebuilds
/// to the same words**, for every pair of words: an opcode from 0 to 4, bits 55:8 clear, the
/// index clear unless the operation is a read (2 or 3), and word 1 clear unless the operation is
/// set rate (4). A refusal for an unknown opcode answers `UNKNOWN_OPERATION`, and every other
/// refusal `MALFORMED_REQUEST`.
#[kani::proof]
fn a_request_is_accepted_exactly_by_the_rule_and_rebuilds() {
    let request_word: u64 = kani::any();
    let argument_word: u64 = kani::any();
    let opcode = request_word >> 56;
    let middle = (request_word >> 8) & ((1 << 48) - 1);
    let low = request_word & 0xff;
    let accepted = opcode <= 4
        && middle == 0
        && (low == 0 || opcode == 2 || opcode == 3)
        && (argument_word == 0 || opcode == 4);
    let outcome = Request::decode(request_word, argument_word);
    assert!(outcome.is_ok() == accepted);
    match outcome {
        Ok(request_read) => {
            let (operation_built, index_built, argument_built) = match request_read {
                Request::VersionQuery => (Operation::VERSION_QUERY, 0, 0),
                Request::BringUp => (Operation::BRING_UP, 0, 0),
                Request::ReadClock { index } => (Operation::READ_CLOCK, index, 0),
                Request::ReadReset { index } => (Operation::READ_RESET, index, 0),
                Request::SetRate { most_hertz } => (Operation::SET_RATE, 0, most_hertz),
            };
            assert!(request(operation_built, index_built) == Ok(request_word));
            assert!(argument_built == argument_word);
        }
        Err(error) => {
            let unknown = matches!(error, DecodeError::UnknownOperation { .. });
            assert!(unknown == (opcode > 4));
            assert!((error.status() == Status::UNKNOWN_OPERATION) == unknown);
            assert!((error.status() == Status::MALFORMED_REQUEST) == !unknown);
        }
    }
}

/// Falsification: replayable
/// `falsifications/jh7110_clock_and_reset.verification.request_builds_exactly_the_documented_words.patch`
/// **The builder builds exactly for the documented operations and indexes**: for every opcode and
/// every index, [`request`] builds a word when the opcode is from 0 to 4 and the index is zero or
/// the operation is a read, and that word carries the opcode in bits 63:56, the index in bits
/// 7:0 and nothing between.
#[kani::proof]
fn request_builds_exactly_the_documented_words() {
    let opcode: u8 = kani::any();
    let index_value: u8 = kani::any();
    let built = request(Operation::from(opcode), index_value);
    let defined = opcode <= 4;
    let reads_index = opcode == 2 || opcode == 3;
    assert!(built.is_ok() == (defined && (index_value == 0 || reads_index)));
    match built {
        Ok(word) => assert!(word == ((opcode as u64) << 56) + index_value as u64),
        Err(RequestError::UnknownOperation { .. }) => assert!(!defined),
        Err(RequestError::IndexNotRead { .. }) => assert!(defined && !reads_index),
    }
}

/// Falsification: replayable
/// `falsifications/jh7110_clock_and_reset.verification.a_summary_is_accepted_exactly_by_its_layout_and_reads_back.patch`
/// **A bring-up summary is accepted exactly by its layout and reads back**: for every word,
/// [`Summary::decode`] accepts it exactly when bits 39:33 and 63:48 are clear, and an accepted
/// word rebuilds to itself through [`Summary::word`]; and every summary's word decodes to it.
#[kani::proof]
fn a_summary_is_accepted_exactly_by_its_layout_and_reads_back() {
    let word: u64 = kani::any();
    let accepted = (word >> 33) & 0x7f == 0 && word >> 48 == 0;
    let read = Summary::decode(word);
    assert!(read.is_ok() == accepted);
    if let Ok(summary) = read {
        assert!(summary.word() == word);
    }
    let summary = Summary {
        clocks_in_plan: kani::any(),
        clocks_running: kani::any(),
        resets_in_plan: kani::any(),
        resets_released: kani::any(),
        already_up: kani::any(),
        refused: kani::any(),
    };
    assert!(Summary::decode(summary.word()) == Ok(summary));
}
