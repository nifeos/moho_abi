//! **Machine-checked proofs (Kani) of every value a class driver controls**: the ring indices, the
//! request entries, the slot declarations, the call words and the setup packets of control
//! transfers. Each decoder answers every input without panicking, accepts exactly what its
//! documentation states, written here from the documentation rather than from the crate's own
//! code, and an accepted value reads back to its exact bytes. Behind `#[cfg(kani)]`, so only
//! `cargo kani` compiles them.

use super::*;

/// Falsification: replayable `falsifications/universal_serial_bus_transfer.verification.outstanding_refuses_exactly_a_producer_past_sixty_four.patch`
/// **[`outstanding`] answers every pair of indices, and refuses exactly a producer more than 64
/// ahead of its consumer** modulo 2^32, answering the distance otherwise.
#[kani::proof]
fn outstanding_refuses_exactly_a_producer_past_sixty_four() {
    let producer: u32 = kani::any();
    let consumer: u32 = kani::any();
    let distance = producer.wrapping_sub(consumer);
    match outstanding(producer, consumer) {
        Ok(waiting) => {
            assert!(distance <= 64);
            assert_eq!(waiting, distance);
        }
        Err(_) => assert!(distance > 64),
    }
    let index: u32 = kani::any();
    let request = request_entry_offset_bytes(index);
    let completion = completion_entry_offset_bytes(index);
    assert!(request >= 64 && request + 8 <= 576);
    assert!(completion >= 576 && completion + 8 <= 1088);
}

/// Falsification: replayable `falsifications/universal_serial_bus_transfer.verification.a_request_entry_is_refused_or_read_back_exactly.patch`
/// **[`TransferRequest::decode`] accepts exactly the entries with bytes 1 to 3 zero and a slot
/// below 64**, and an accepted entry encodes back to its exact bytes.
#[kani::proof]
fn a_request_entry_is_refused_or_read_back_exactly() {
    let bytes: [u8; 8] = kani::any();
    let valid = bytes[1] == 0 && bytes[2] == 0 && bytes[3] == 0 && bytes[0] < 64;
    match TransferRequest::decode(bytes) {
        Ok(request) => {
            assert!(valid);
            assert_eq!(request.encode(), bytes);
        }
        Err(_) => assert!(!valid),
    }
}

/// Falsification: replayable `falsifications/universal_serial_bus_transfer.verification.a_completion_entry_is_refused_or_read_back_exactly.patch`
/// **[`Completion::decode`] accepts exactly the entries with bytes 2 and 3 zero, a status of 1 to
/// 8 and a slot below 64**, and an accepted entry encodes back to its exact bytes.
#[kani::proof]
fn a_completion_entry_is_refused_or_read_back_exactly() {
    let bytes: [u8; 8] = kani::any();
    let valid = bytes[2] == 0 && bytes[3] == 0 && bytes[1] >= 1 && bytes[1] <= 8 && bytes[0] < 64;
    match Completion::decode(bytes) {
        Ok(completion) => {
            assert!(valid);
            assert_eq!(completion.encode(), bytes);
        }
        Err(_) => assert!(!valid),
    }
}

/// Falsification: replayable `falsifications/universal_serial_bus_transfer.verification.a_slot_declaration_is_accepted_exactly_when_it_is_the_callers_and_fits.patch`
/// **[`SlotDeclaration::decode`] accepts exactly a declaration with its reserved bytes zero, an
/// endpoint of the caller's, a length of at least 1 and a range inside the data pages**, for any
/// holding and any sixteen bytes, and an accepted declaration encodes back to its exact bytes.
#[kani::proof]
fn a_slot_declaration_is_accepted_exactly_when_it_is_the_callers_and_fits() {
    let bytes: [u8; 16] = kani::any();
    let endpoints: u32 = kani::any();
    let holding = Holding::new(kani::any(), EndpointSet(endpoints), kani::any());
    let byte = bytes[0];
    let number = u32::from(byte & 0x0f);
    let held = endpoints & (1 << (number + if byte & 0x80 != 0 { 16 } else { 0 })) != 0;
    let offset = u64::from(u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]));
    let length = u64::from(u32::from_le_bytes([
        bytes[8], bytes[9], bytes[10], bytes[11],
    ]));
    let valid = bytes[1] == 0
        && bytes[2] == 0
        && bytes[3] == 0
        && bytes[12] == 0
        && bytes[13] == 0
        && bytes[14] == 0
        && bytes[15] == 0
        && number != 0
        && byte & 0x70 == 0
        && held
        && length >= 1
        && offset + length <= 131_072;
    match SlotDeclaration::decode(bytes, &holding) {
        Ok(slot) => {
            assert!(valid);
            assert_eq!(slot.encode(), bytes);
        }
        Err(_) => assert!(!valid),
    }
}

/// Falsification: replayable `falsifications/universal_serial_bus_transfer.verification.a_call_is_refused_or_rebuilt_exactly.patch`
/// **[`Request::decode`] answers every pair of words, accepts exactly the words its documentation
/// defines, and a call it accepts is rebuilt to the same two words** by the builders.
#[kani::proof]
fn a_call_is_refused_or_rebuilt_exactly() {
    let first: u64 = kani::any();
    let second: u64 = kani::any();
    let operation = first >> 56;
    let low = first & 0x00ff_ffff_ffff_ffff;
    let valid = match operation {
        0 => second == 0 && low == 0,
        1 => second == 0 && (1..=64).contains(&low),
        2 => second == 0 && low == 0,
        3 => low <= 0xffff_ffff,
        4 => second == 0 && low <= 0xff && low & 0x0f != 0 && low & 0x70 == 0,
        5 => second == 0 && low <= 0xff,
        _ => false,
    };
    let rebuilt = match Request::decode(first, second) {
        Ok(Request::VersionQuery) => (Some(0), 0),
        Ok(Request::SetUp { slot_count }) => (set_up(slot_count as usize), 0),
        Ok(Request::Doorbell) => (Some(doorbell()), 0),
        Ok(Request::Control { data_offset, setup }) => {
            let (word, packet) = control(data_offset, setup);
            (Some(word), packet)
        }
        Ok(Request::ClearHalt { endpoint }) => (Some(clear_halt(endpoint)), 0),
        Ok(Request::SetAlternateSetting { alternate_setting }) => {
            (Some(set_alternate_setting(alternate_setting)), 0)
        }
        Err(refusal) => {
            assert!(!valid);
            assert!(matches!(
                refusal.code(),
                Code::UnknownOperation | Code::InvalidInput
            ));
            return;
        }
    };
    assert!(valid);
    assert_eq!(rebuilt, (Some(first), second));
}

/// Falsification: replayable `falsifications/universal_serial_bus_transfer.verification.a_control_transfer_is_admitted_exactly_by_the_allow_list.patch`
/// **[`ControlTransfer::admit`] admits exactly the setup packets the allow-list names, with a data
/// stage inside the data pages**, for any setup packet, data offset and holding, the allow-list
/// written here from the documentation. An admitted transfer carries its packet, its offset and
/// the direction of bit 7.
#[kani::proof]
fn a_control_transfer_is_admitted_exactly_by_the_allow_list() {
    let setup = SetupPacket::from_word(kani::any());
    let data_offset: u32 = kani::any();
    let interface_number: u8 = kani::any();
    let endpoints: u32 = kani::any();
    let every_interface: bool = kani::any();
    let holding = Holding::new(interface_number, EndpointSet(endpoints), every_interface);

    let request_type = setup.request_type();
    let device_to_host = request_type & 0x80 != 0;
    let recipient = request_type & 0x1f;
    let index = setup.index();
    let own_interface = index == u16::from(interface_number);
    let number = u32::from(index & 0x0f);
    let own_endpoint = index <= 0xff
        && number != 0
        && index & 0x70 == 0
        && endpoints & (1 << (number + if index & 0x80 != 0 { 16 } else { 0 })) != 0;
    let listed = match (request_type >> 5) & 3 {
        0 => match (setup.request(), recipient) {
            (6, 0) => device_to_host,
            (6, 1) => device_to_host && own_interface,
            (0, 1) => device_to_host && setup.value() == 0 && setup.length() == 2 && own_interface,
            (0, 2) => device_to_host && setup.value() == 0 && setup.length() == 2 && own_endpoint,
            _ => false,
        },
        1 => (recipient == 1 && own_interface) || (recipient == 2 && own_endpoint),
        2 => every_interface && recipient <= 3,
        _ => false,
    };
    let fits = u64::from(data_offset) + u64::from(setup.length()) <= 131_072;
    match ControlTransfer::admit(setup, data_offset, &holding) {
        Ok(transfer) => {
            assert!(listed && fits);
            assert_eq!(transfer.setup(), setup);
            assert_eq!(transfer.data_offset(), data_offset);
            assert_eq!(
                matches!(transfer.direction(), Direction::In),
                device_to_host
            );
        }
        Err(_) => assert!(!(listed && fits)),
    }
}

/// Falsification: replayable `falsifications/universal_serial_bus_transfer.verification.a_reply_word_is_refused_or_read_back_exactly.patch`
/// **[`ControlReply::decode`] reads exactly the words with bit 63 clear, no bit outside 7:0 and
/// 47:32, and a status of 1 to 8**, and a word it reads is the word [`ControlReply::word`] builds
/// back. A word with bit 63 set is always a refusal.
#[kani::proof]
fn a_reply_word_is_refused_or_read_back_exactly() {
    let word: u64 = kani::any();
    let status_byte = word & 0xff;
    let valid = word & !0x0000_ffff_0000_00ff == 0 && (1..=8).contains(&status_byte);
    match ControlReply::decode(word) {
        Ok(reply) => {
            assert!(valid);
            assert_eq!(reply.word(), word);
        }
        Err(ReplyError::Refused { word: refused }) => {
            assert!(word >> 63 == 1);
            assert_eq!(refused as u64, word);
        }
        Err(_) => assert!(!valid && word >> 63 == 0),
    }
}
