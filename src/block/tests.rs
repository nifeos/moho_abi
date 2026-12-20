use crate::OPERATION_SHIFT;
use crate::block::{self, DecodeError, Operation, Request, RequestError};
use crate::file_system::PAGE_BYTES;

/// The operations this contract defines, in opcode order.
const KNOWN: [Operation; 6] = [
    Operation::VERSION_QUERY,
    Operation::READ,
    Operation::WRITE,
    Operation::GET_SIZE_BYTES,
    Operation::FLUSH,
    Operation::GET_LOGICAL_BLOCK_BYTES,
];

#[test]
fn an_operation_converts_both_ways() {
    for operation in KNOWN {
        let byte = u8::from(operation);
        assert_eq!(Operation::from(byte), operation);
        assert_eq!(u64::from(operation), u64::from(byte));
    }
    assert_eq!(u8::from(Operation::FLUSH), 4);
    assert_eq!(u64::from(Operation::GET_LOGICAL_BLOCK_BYTES), 5);
}

#[test]
fn block_request_roundtrips() {
    // The block index rides in the second word untouched, so any u64 survives.
    for block_index in [0u64, 1, 42, u64::MAX] {
        let request_word = block::request(Operation::WRITE, 1).unwrap();
        let asked = Request::decode(request_word, block_index).unwrap();
        assert_eq!(asked.operation, Operation::WRITE);
        assert_eq!(asked.block_count, 1);
        assert_eq!(asked.block_index, block_index);
    }
}

/// **The block count rides the request**, and one block packs as a zero count field, which is the
/// word an operation that moves no blocks sends.
#[test]
fn blk_request_carries_a_block_count_and_defaults_to_one() {
    for blocks in [1usize, 2, block::TRANSFER_BLOCKS] {
        let request_word = block::request(Operation::READ, blocks).unwrap();
        assert_eq!(block::operation(request_word), Operation::READ);
        assert_eq!(block::request_block_count(request_word), Some(blocks));
    }
    assert_eq!(block::request(Operation::READ, 1), Ok(1 << OPERATION_SHIFT));
    assert_eq!(block::request_block_count(1 << OPERATION_SHIFT), Some(1));
}

#[test]
fn blk_request_refuses_a_count_of_zero() {
    assert_eq!(
        block::request(Operation::READ, 0),
        Err(RequestError::BlockCountOutOfRange { blocks: 0 })
    );
}

#[test]
fn blk_request_refuses_a_count_past_the_transfer_limit() {
    let blocks = block::TRANSFER_BLOCKS + 1;
    assert_eq!(
        block::request(Operation::READ, blocks),
        Err(RequestError::BlockCountOutOfRange { blocks })
    );
}

/// An operation this crate does not name still packs, so a server can be tested against it, and
/// [`Request::decode`] is where it is refused.
#[test]
fn an_unknown_operation_packs_and_decodes_as_unknown() {
    for byte in [6u8, 0x80, 0xff] {
        let request_word = block::request(Operation::from(byte), 1).unwrap();
        assert_eq!(block::operation(request_word), Operation::from(byte));
        assert_eq!(
            Request::decode(request_word, 0),
            Err(DecodeError::UnknownOperation {
                operation: Operation::from(byte)
            })
        );
    }
}

/// **A zeroed pair of words asks the version query**, which moves no blocks.
#[test]
fn a_zeroed_request_is_the_version_query() {
    let asked = Request::decode(0, 0).unwrap();
    assert_eq!(asked.operation, Operation::VERSION_QUERY);
    assert_eq!((asked.block_count, asked.block_index), (1, 0));
}

#[test]
fn a_filesystem_block_is_eight_logical_blocks() {
    assert_eq!(block::BLOCK_BYTES, PAGE_BYTES);
    assert_eq!(block::BLOCK_BYTES as u64 / block::LOGICAL_BLOCK_BYTES, 8);
}

/// **A count the shared region cannot hold is refused, not clamped**: the eight-bit field spells up
/// to 256 blocks, and every count past [`block::TRANSFER_BLOCKS`] decodes as `None`.
#[test]
fn a_block_count_past_the_region_is_refused() {
    let last = (1u64 << 56) | (block::TRANSFER_BLOCKS as u64 - 1);
    assert_eq!(
        block::request_block_count(last),
        Some(block::TRANSFER_BLOCKS)
    );
    assert_eq!(
        block::request_block_count(last + 1),
        None,
        "one block past the region"
    );
    assert_eq!(
        Request::decode(last + 1, 0),
        Err(DecodeError::CountOutOfRange {
            count_field: block::TRANSFER_BLOCKS as u8
        })
    );
    assert_eq!(
        block::request_block_count((1u64 << 56) | 0xff),
        None,
        "the field's largest count"
    );
}

/// **Bits 55:8 carry nothing**, so each one alone is a refusal, whatever the operation.
#[test]
fn every_reserved_bit_of_the_request_word_is_refused() {
    for bit in 8..56 {
        let request_word = block::request(Operation::READ, 1).unwrap() | (1 << bit);
        assert_eq!(
            Request::decode(request_word, 0),
            Err(DecodeError::ReservedBitsSet {
                first_word: 1 << bit,
                second_word: 0
            }),
            "bit {bit}"
        );
    }
}

/// **An operation that moves no blocks defines neither the count nor the second word**, so a
/// set count or a block index beside one is a refusal, and the two transfers accept both.
#[test]
fn an_operation_that_moves_no_blocks_refuses_a_count_and_an_index() {
    for operation in [
        Operation::VERSION_QUERY,
        Operation::GET_SIZE_BYTES,
        Operation::FLUSH,
        Operation::GET_LOGICAL_BLOCK_BYTES,
    ] {
        let request_word = block::request(operation, 1).unwrap();
        let asked = Request::decode(request_word, 0).unwrap();
        assert_eq!((asked.block_count, asked.block_index), (1, 0));
        assert_eq!(
            Request::decode(request_word | 1, 0),
            Err(DecodeError::ReservedBitsSet {
                first_word: 1,
                second_word: 0
            })
        );
        assert_eq!(
            Request::decode(request_word, 7),
            Err(DecodeError::ReservedBitsSet {
                first_word: 0,
                second_word: 7
            })
        );
    }
    for operation in [Operation::READ, Operation::WRITE] {
        let request_word = block::request(operation, 2).unwrap();
        assert_eq!(Request::decode(request_word, 7).unwrap().block_index, 7);
    }
}

#[test]
fn the_errors_say_what_was_refused() {
    extern crate std;
    use std::string::ToString;
    let refused = RequestError::BlockCountOutOfRange { blocks: 17 };
    assert_eq!(refused.to_string(), "block count 17 is outside 1..=16");
    let refused = DecodeError::ReservedBitsSet {
        first_word: 0x100,
        second_word: 0,
    };
    assert_eq!(
        refused.to_string(),
        "the request sets bits its operation does not define: 0x100 in the first word and 0x0 in \
         the second"
    );
    let refused = DecodeError::UnknownOperation {
        operation: Operation::from(9),
    };
    assert_eq!(
        refused.to_string(),
        "operation 9 is not an operation of the block protocol"
    );
    let refused = DecodeError::CountOutOfRange { count_field: 16 };
    assert_eq!(
        refused.to_string(),
        "the count field asks for 17 blocks, past 16"
    );
}

/// **The version is 1.0**: the breaking part in bits 31:16, the additions part zero.
#[test]
fn the_version_is_two_point_zero() {
    assert_eq!(block::VERSION >> 16, 2);
    assert_eq!(block::VERSION & 0xffff, 0);
    assert_eq!(KNOWN.len(), 6);
}

pinned_contract! {
    /// **This interface's numbers are pinned as literals**, here and not in the crate's own pinned
    /// lists, because this module's [`VERSION`] covers them and the crate's does not. A change to
    /// any of them is a new version of the interface, so it fails here first.
    /// `every_public_number_is_pinned` reads this module's public constants against the `PINS`
    /// this list makes, so one added to this module without its pin fails there.
    crate::block::INTERFACE_ID => 14,
    crate::block::VERSION => 0x0002_0000,
    crate::OPERATION_SHIFT => 56,
    crate::block::Operation::VERSION_QUERY => Operation::from(0u8),
    crate::block::Operation::READ => Operation::from(1u8),
    crate::block::Operation::WRITE => Operation::from(2u8),
    crate::block::Operation::GET_SIZE_BYTES => Operation::from(3u8),
    crate::block::Operation::FLUSH => Operation::from(4u8),
    crate::block::Operation::GET_LOGICAL_BLOCK_BYTES => Operation::from(5u8),
    crate::block::BLOCK_BYTES => 4096,
    crate::block::LOGICAL_BLOCK_BYTES => 512,
    crate::block::TRANSFER_BLOCKS => 16,
    crate::block::MAXIMUM_TRANSFER_BYTES => 65536,
}
