//! Machine-checked proofs (Kani) of the block protocol's packer and decoder: the count a request
//! carries comes back out unchanged, and the decoder refuses exactly the bits an operation leaves
//! undefined. Behind `#[cfg(kani)]`, so only `cargo kani` compiles them.

use crate::block;

/// Falsification: replayable `falsifications/block.verification.a_block_request_round_trips.patch`
/// **A block request round-trips its count for every count in `1..=TRANSFER_BLOCKS`.**
#[kani::proof]
fn a_block_request_round_trips() {
    let operation = block::Operation::from(kani::any::<u8>());
    let blocks: usize = kani::any();
    kani::assume((1..=block::TRANSFER_BLOCKS).contains(&blocks));
    let request_word = block::request(operation, blocks).unwrap();
    assert!(block::operation(request_word) == operation);
    assert!(block::request_block_count(request_word) == Some(blocks));
}

/// Falsification: replayable
/// `falsifications/block.verification.a_block_request_refuses_exactly_what_does_not_fit.patch` **A block
/// request builder refuses exactly a count outside `1..=TRANSFER_BLOCKS`**, for every operation and
/// count.
#[kani::proof]
fn a_block_request_refuses_exactly_what_does_not_fit() {
    let operation = block::Operation::from(kani::any::<u8>());
    let blocks: usize = kani::any();
    let fits = (1..=block::TRANSFER_BLOCKS).contains(&blocks);
    assert!(block::request(operation, blocks).is_ok() == fits);
}

/// Falsification: replayable
/// `falsifications/block.verification.a_block_decode_refuses_exactly_the_reserved_bits.patch` **A block
/// server's decoder refuses exactly the bits an operation leaves undefined**, for every pair of
/// words with a known operation: bits 55:8, and the count field and second word of an operation
/// that moves no blocks. A request with none of those set is refused only for its count.
#[kani::proof]
fn a_block_decode_refuses_exactly_the_reserved_bits() {
    use block::{DecodeError, Operation, Request};
    let request_word: u64 = kani::any();
    let argument_word: u64 = kani::any();
    let operation = block::operation(request_word);
    let outcome = Request::decode(request_word, argument_word);
    let moves_blocks = operation == Operation::READ || operation == Operation::WRITE;
    let known = moves_blocks
        || operation == Operation::VERSION_QUERY
        || operation == Operation::GET_SIZE_BYTES
        || operation == Operation::FLUSH
        || operation == Operation::GET_LOGICAL_BLOCK_BYTES;
    if !known {
        assert!(matches!(outcome, Err(DecodeError::UnknownOperation { .. })));
        return;
    }
    let count_field = request_word & 0xff;
    let reserved_set = (request_word >> 8) & ((1 << 48) - 1) != 0
        || (!moves_blocks && (count_field != 0 || argument_word != 0));
    assert!(matches!(outcome, Err(DecodeError::ReservedBitsSet { .. })) == reserved_set);
    if !reserved_set {
        assert!(outcome.is_ok() == ((count_field as usize) < block::TRANSFER_BLOCKS));
    }
}
