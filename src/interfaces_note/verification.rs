//! Machine-checked proofs (Kani) of the interfaces note's codec: a list round-trips, one list has
//! one encoding, the pair rule holds for any two words, and the decoder never panics. Behind
//! `#[cfg(kani)]`, so only `cargo kani` compiles them.

use super::*;

/// Falsification: replayable `falsifications/interfaces_note.verification.a_decoded_interface_list_encodes_back_to_its_bytes.patch`
/// **Whatever `Interfaces::decode` accepts, `encode_interfaces` spells back byte for byte**,
/// for a list of two. This is the one-encoding claim: one list has one encoding.
///
#[kani::proof]
#[kani::unwind(33)]
fn a_decoded_interface_list_encodes_back_to_its_bytes() {
    let d: [u8; descriptor_size_bytes(2)] = kani::any();
    if let Ok(list) = Interfaces::decode(&d) {
        let mut declared = [DeclaredInterface { id: 0, version: 0 }; 2];
        let mut n = 0;
        for entry in list.iter() {
            declared[n] = entry;
            n += 1;
        }
        assert!(n == 2);
        let again = encode_interfaces_format::<{ descriptor_size_bytes(2) }>(
            list.descriptor_format(),
            &declared,
        );
        assert!(again == d);
    }
}

/// Falsification: replayable `falsifications/interfaces_note.verification.an_encoded_interface_list_decodes_back_to_itself.patch`
/// **Whatever `encode_interfaces` writes, `Interfaces::decode` reads back**, for a list of two
/// with symbolic versions and symbolic ascending ids: the other direction of the one-encoding
/// claim.
///
#[kani::proof]
#[kani::unwind(33)]
fn an_encoded_interface_list_decodes_back_to_itself() {
    let (first_id, second_id): (u64, u64) = (kani::any(), kani::any());
    kani::assume(first_id < second_id);
    let list = [
        DeclaredInterface {
            id: first_id,
            version: kani::any(),
        },
        DeclaredInterface {
            id: second_id,
            version: kani::any(),
        },
    ];
    let bytes: [u8; descriptor_size_bytes(2)] = encode_interfaces(&list);
    let Ok(decoded) = Interfaces::decode(&bytes) else {
        panic!("an encoded list was refused");
    };
    let mut n = 0;
    for entry in decoded.iter() {
        assert!(n < 2 && entry == list[n]);
        n += 1;
    }
    assert!(n == 2);
}

/// Falsification: replayable `falsifications/interfaces_note.verification.a_version_is_served_when_breaking_parts_match_and_additions_do_not_exceed.patch`
/// **A host serves a version exactly when the breaking parts are equal and the program's additions
/// part is at most the host's**, for any two words, and the pair survives a trip through its
/// word.
///
#[kani::proof]
fn a_version_is_served_when_breaking_parts_match_and_additions_do_not_exceed() {
    let (program, host): (u32, u32) = (kani::any(), kani::any());
    let served =
        InterfaceVersion::from_word(program).is_served_by(InterfaceVersion::from_word(host));
    assert!(served == ((program >> 16) == (host >> 16) && (program & 0xffff) <= (host & 0xffff)));
    assert!(InterfaceVersion::from_word(program).word() == program);
}

/// Falsification: replayable `falsifications/interfaces_note.verification.decode_never_panics.patch`
/// **`Interfaces::decode` never panics, at any length up to one past a list of two.**
///
#[kani::proof]
#[kani::unwind(34)]
fn decode_never_panics() {
    let d: [u8; descriptor_size_bytes(2) + 1] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= d.len());
    let _ = Interfaces::decode(&d[..len]);
}
