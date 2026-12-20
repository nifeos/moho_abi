//! Machine-checked proofs (Kani) of the file protocol's packers and decoders, beside the rights
//! proofs in [`directory`]: every field a word carries comes back out unchanged, no field bleeds
//! into another, the verb table is total over the opcode space, and every walk over a shared page
//! ends. Behind `#[cfg(kani)]`, so only `cargo kani` compiles them.

use crate::OPERATION_SHIFT;
use crate::file_system::{self, directory, directory_entry, extended_attribute, verb};

/// Falsification: replayable `falsifications/file_system.verification.a_file_request_round_trips.patch`
/// **A file request word round-trips for every in-range opcode, handle and length, and no field
/// bleeds into another.** The destination half of a rename uses the same fields and is read back
/// the same way.
#[kani::proof]
fn a_file_request_round_trips() {
    let operation = file_system::Operation::from(kani::any::<u8>());
    let handle: u64 = kani::any();
    let length: u64 = kani::any();
    kani::assume(handle <= u64::from(u32::MAX));
    kani::assume(length <= file_system::MAXIMUM_LENGTH_BYTES);
    let request_word = file_system::request(operation, handle, length).unwrap();
    assert!(file_system::operation(request_word) == operation);
    assert!(file_system::request_handle(request_word) == handle);
    assert!(file_system::request_length_bytes(request_word) as u64 == length);
    let destination_word = file_system::rename_destination(handle, length).unwrap();
    assert!(file_system::destination_handle(destination_word) == handle);
    assert!(file_system::destination_length_bytes(destination_word) as u64 == length);
}

/// Falsification: replayable
/// `falsifications/file_system.verification.a_file_request_refuses_exactly_what_does_not_fit.patch` **A file request
/// builder refuses exactly a handle or a length its field cannot hold**, for every operation,
/// handle and length, and so never masks one into a different request.
#[kani::proof]
fn a_file_request_refuses_exactly_what_does_not_fit() {
    let operation = file_system::Operation::from(kani::any::<u8>());
    let handle: u64 = kani::any();
    let length: u64 = kani::any();
    let fits = handle <= u64::from(u32::MAX) && length <= file_system::MAXIMUM_LENGTH_BYTES;
    assert!(file_system::request(operation, handle, length).is_ok() == fits);
    assert!(file_system::rename_destination(handle, length).is_ok() == fits);
}

/// Falsification: replayable
/// `falsifications/file_system.verification.a_file_decode_refuses_exactly_the_reserved_bits.patch` **A file server's
/// decoder refuses exactly the bits a verb leaves undefined**, for every pair of words: bits 23:17
/// of every first word and of a rename destination, the length of a verb that carries none, the
/// second word of a verb that carries none, the top byte of a rename destination, the handle and
/// length the badge verbs omit, and every operand of the version query. A request with none of those
/// set is refused only for its length.
#[kani::proof]
fn a_file_decode_refuses_exactly_the_reserved_bits() {
    use file_system::{DecodeError, Operation, Request};
    let request_word: u64 = kani::any();
    let argument_word: u64 = kani::any();
    let operation = file_system::operation(request_word);
    let handle = file_system::request_handle(request_word);
    let length = file_system::request_length_bytes(request_word) as u64;
    let outcome = Request::decode(request_word, argument_word);
    // Bits 23:17 of a word that holds a handle and a length.
    let between = |word: u64| (word >> 17) & 0x7f != 0;
    let reserved_set = match verb::of(operation) {
        Some(verb) => {
            let rename = matches!(verb.operand(), verb::Operand::Rename);
            between(request_word)
                || (!verb.carries_len() && length != 0)
                || (!verb.carries_second_word() && argument_word != 0)
                || (rename && (argument_word >> OPERATION_SHIFT != 0 || between(argument_word)))
        }
        None if operation == Operation::VERSION_QUERY => {
            handle != 0 || between(request_word) || length != 0 || argument_word != 0
        }
        None if operation == Operation::BIND => between(request_word) || length != 0,
        None if operation == Operation::UNBIND || operation == Operation::BIND_SYNC => {
            handle != 0 || between(request_word) || length != 0
        }
        None => {
            assert!(matches!(outcome, Err(DecodeError::UnknownOperation { .. })));
            return;
        }
    };
    assert!(matches!(outcome, Err(DecodeError::ReservedBitsSet { .. })) == reserved_set);
    if !reserved_set {
        let region = if operation == Operation::RENAME {
            length + file_system::destination_length_bytes(argument_word) as u64
        } else {
            length
        };
        assert!(outcome.is_ok() == (region <= file_system::MAXIMUM_TRANSFER_BYTES as u64));
    }
}

/// Falsification: replayable `falsifications/file_system.verification.an_attribute_reply_is_never_an_error.patch`
/// **An attribute reply is non-negative for every kind and length, and round-trips.** A negative
/// reply word is a refusal, so a kind that set the sign bit would read as an error.
#[kani::proof]
fn an_attribute_reply_is_never_an_error() {
    let kind: u32 = kani::any();
    let value_len: u32 = kani::any();
    kani::assume(kind <= extended_attribute::MAXIMUM_KIND);
    let r0 = extended_attribute::reply(kind, value_len as usize);
    assert!(r0 >= 0);
    assert!(extended_attribute::reply_kind(r0) == kind);
    assert!(extended_attribute::reply_value_len(r0) == value_len as usize);
}

/// Falsification: replayable `falsifications/file_system.verification.the_verb_table_is_total.patch`
/// **`verb::of` answers `None` outside `FIRST..=LAST` and the row filed under the opcode inside
/// it, for every opcode, without indexing out of bounds.**
#[kani::proof]
fn the_verb_table_is_total() {
    let operation = file_system::Operation::from(kani::any::<u8>());
    let inside = (verb::FIRST.0..=verb::LAST.0).contains(&operation.0);
    match verb::of(operation) {
        Some(row) => {
            assert!(inside);
            assert!(row.operation() == operation);
        }
        None => assert!(!inside),
    }
}

/// Falsification: replayable `falsifications/file_system.verification.a_resolved_request_never_widens.patch`
/// **The server's path never widens: whatever a request says, including the sentinel that means
/// "the parent's own rights", the child is a subset of the parent.** `attenuate_never_widens` in
/// [`directory`] covers `attenuate`; this adds [`directory::Rights::substitute_parent_rights`] in
/// front of it.
#[kani::proof]
fn a_resolved_request_never_widens() {
    let parent = directory::Rights::root(kani::any());
    let requested: u64 = kani::any();
    let child = parent.attenuate(parent.substitute_parent_rights(requested));
    assert!(child.bits() & !parent.bits() == 0);
    // `attenuate` masks whatever `substitute_parent_rights` answers, so the line above alone cannot
    // see `substitute_parent_rights` widen. The sentinel is the one word `substitute_parent_rights`
    // rewrites, and it must become the parent's own.
    assert!(parent.substitute_parent_rights(directory::rights::PARENT_RIGHTS) == parent.bits());
}

/// Falsification: replayable `falsifications/file_system.verification.the_directory_entry_walk_ends.patch`
/// **A directory listing's walk ends, and every entry it yields is a whole record inside the
/// buffer.** The records it yields take at most the buffer's bytes, and each takes at least its
/// two-byte header, so a buffer of `n` bytes yields at most `n / 2` entries. Kani's unwinding check
/// proves the loop ends on every buffer of up to eight bytes. Nothing in `next` reads the buffer's
/// length except through a bounds check, and each step moves forward by at least two bytes, so the
/// same count bounds a page; `a_page_of_the_smallest_records_walks_to_its_end` in the tests walks
/// one.
#[kani::proof]
#[kani::unwind(6)]
fn the_directory_entry_walk_ends() {
    let bytes: [u8; 8] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= bytes.len());
    let (mut consumed, mut records) = (0, 0);
    for entry in directory_entry::iter(&bytes[..length]) {
        let name = entry.name;
        consumed += directory_entry::record_len(name.len());
        records += 1;
    }
    assert!(consumed <= length);
    assert!(records * directory_entry::record_len(0) <= length);
}

/// Falsification: replayable `falsifications/file_system.verification.a_directory_entry_kind_round_trips.patch`
/// **A record's kind byte is read exactly when a kind defines it, and encodes back to itself.**
/// For every byte: a record whose kind byte is 0 to 3 is read and re-encodes to the same three
/// bytes, and any other byte ends the walk at that record.
#[kani::proof]
#[kani::unwind(4)]
fn a_directory_entry_kind_round_trips() {
    let record = [kani::any(), 1, b'x'];
    let mut walk = directory_entry::iter(&record);
    match walk.next() {
        Some(entry) => {
            assert!(record[0] <= 3);
            let mut out = [0u8; 3];
            assert!(directory_entry::encode(entry.name, entry.kind, &mut out) == Some(3));
            assert!(out == record);
        }
        None => {
            assert!(record[0] > 3);
            assert!(walk.damage_offset() == Some(0));
        }
    }
}

/// Falsification: replayable `falsifications/file_system.verification.the_attribute_list_walk_ends.patch`
/// **An attribute listing's walk ends, and every name it yields is a whole record inside the
/// buffer.** Each record takes at least two bytes, since a zero length ends the walk, for the
/// directory listing's reason above.
#[kani::proof]
#[kani::unwind(6)]
fn the_attribute_list_walk_ends() {
    let bytes: [u8; 8] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= bytes.len());
    let (mut consumed, mut records) = (0, 0);
    for name in extended_attribute::list::iter(&bytes[..length]) {
        consumed += extended_attribute::list::record_len(name.len());
        records += 1;
    }
    assert!(consumed <= length);
    assert!(records * extended_attribute::list::record_len(1) <= length);
}

/// Falsification: replayable `falsifications/file_system.verification.the_attribute_store_walk_ends.patch`
/// **An attribute store's walk ends, and every attribute it yields is a whole record inside the
/// blob.** Each record takes at least its header and one byte of name, for the directory listing's
/// reason above. Sixteen bytes hold two of the smallest records.
#[kani::proof]
#[kani::unwind(4)]
fn the_attribute_store_walk_ends() {
    let bytes: [u8; 16] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= bytes.len());
    let (mut consumed, mut records) = (0, 0);
    for attribute in extended_attribute::store::iter(&bytes[..length]) {
        let (name, value) = (attribute.name, attribute.value);
        consumed += extended_attribute::store::record_len(name.len(), value.len());
        records += 1;
    }
    assert!(consumed <= length);
    assert!(records * extended_attribute::store::record_len(1, 0) <= length);
}
