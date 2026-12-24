//! Machine-checked proofs (Kani) of the compositor interface's readers: a compositor's decoder
//! accepts exactly the requests the module documentation defines and each rebuilds to its words, an
//! acknowledgment is read exactly, and the input ring's unread bytes are bounded. Behind
//! `#[cfg(kani)]`, so only `cargo kani` compiles them.

use crate::compositor::{self, DecodeError, ReplyError, Request, input_ring};

/// Falsification: replayable
/// `falsifications/compositor.verification.a_request_is_accepted_exactly_by_the_rule_and_rebuilds.patch`
/// **A compositor's decoder accepts exactly the requests the documentation defines, and each
/// rebuilds to the same two words**, for every pair of words. A refusal for an unknown operation
/// answers `UnknownOperation`, and every other refusal `InvalidInput`.
#[kani::proof]
fn a_request_is_accepted_exactly_by_the_rule_and_rebuilds() {
    let word_0: u64 = kani::any();
    let word_1: u64 = kani::any();
    let opcode = word_0 >> 56;
    let low = word_0 & ((1 << 56) - 1);
    let accepted = opcode <= 2 && low == 0 && word_1 == 0;
    let outcome = Request::decode(word_0, word_1);
    assert!(outcome.is_ok() == accepted);
    match outcome {
        Ok(request) => {
            let expected = match request {
                Request::VersionQuery => 0,
                Request::Hello => 1,
                Request::Commit => 2,
            };
            let operation = compositor::Operation::from(opcode as u8);
            assert!(opcode == expected);
            assert!(word_1 == 0 && compositor::bare(operation) == Ok(word_0));
        }
        Err(error) => {
            let unknown = matches!(error, DecodeError::UnknownOperation { .. });
            assert!(unknown == (opcode > 2));
            assert!((error.code() == crate::service_error::Code::UnknownOperation) == unknown);
        }
    }
}

/// Falsification: replayable
/// `falsifications/compositor.verification.an_acknowledgment_is_read_exactly.patch`
/// **Every pair of reply words is a refusal, a success or broken**: a negative `r0` beside a zero
/// `r1` is a refusal, both words zero are success, and anything else is an error that is no
/// refusal.
#[kani::proof]
fn an_acknowledgment_is_read_exactly() {
    let reply_0: u64 = kani::any();
    let reply_1: u64 = kani::any();
    let refusal = reply_0 >> 63 == 1 && reply_1 == 0;
    let outcome = compositor::acknowledged(reply_0, reply_1);
    assert!(outcome.is_ok() == (reply_0 == 0 && reply_1 == 0));
    let refused = ReplyError::Refused {
        word: reply_0 as i64,
    };
    assert!((outcome == Err(refused)) == refusal);
}

/// Falsification: replayable
/// `falsifications/compositor.verification.the_unread_bytes_are_bounded_and_end_at_the_produced_count.patch`
/// **The unread bytes of any pair of counts are at most 256 and end at the produced count**, and
/// are every byte when 256 or fewer wait. The byte of any count sits from 8 to 263 in the page.
#[kani::proof]
fn the_unread_bytes_are_bounded_and_end_at_the_produced_count() {
    let consumed: u32 = kani::any();
    let produced: u32 = kani::any();
    let (first, count) = input_ring::unread(consumed, produced);
    assert!(count <= 256);
    assert!(first.wrapping_add(count) == produced);
    let waiting = produced.wrapping_sub(consumed);
    if waiting <= 256 {
        assert!(first == consumed && count == waiting);
    }
    let offset = input_ring::byte_offset_bytes(kani::any());
    assert!((8..=263).contains(&offset));
}
