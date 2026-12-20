use super::{
    Completion, ControlRefusal, ControlReply, ControlTransfer, DecodeError, Direction,
    EndpointAddress, EndpointSet, EntryError, Holding, Operation, ReplyError, Request, RingError,
    SetupPacket, SlotDeclaration, SlotError, Status, TransferRequest,
};
use crate::service_error::Code;
use crate::universal_serial_bus_transfer as transfer;

extern crate std;
use std::string::ToString;

pinned_contract! {
    /// **This interface's numbers are pinned as literals**, here and not in the crate's own pinned
    /// lists, because this module's [`VERSION`](super::VERSION) covers them and the crate's does
    /// not. A drifted offset makes the host server read the class driver's index as its own; a
    /// drifted status turns a stall into a success. `every_public_number_is_pinned` reads this
    /// module's public constants against the `PINS` this list makes, so one added without its pin
    /// fails there.
    crate::universal_serial_bus_transfer::INTERFACE_ID => 27,
    crate::universal_serial_bus_transfer::VERSION => 0x0001_0001,
    crate::OPERATION_SHIFT => 56,
    crate::universal_serial_bus_transfer::PAGE_BYTES => 4096,
    crate::universal_serial_bus_transfer::DATA_PAGES => 32,
    crate::universal_serial_bus_transfer::DATA_BYTES => 131_072,
    crate::universal_serial_bus_transfer::WINDOW_PAGES => 33,
    crate::universal_serial_bus_transfer::MAXIMUM_SLOTS => 64,
    crate::universal_serial_bus_transfer::RING_ENTRIES => 64,
    crate::universal_serial_bus_transfer::ENTRY_BYTES => 8,
    crate::universal_serial_bus_transfer::REQUEST_PRODUCER_OFFSET_BYTES => 0,
    crate::universal_serial_bus_transfer::REQUEST_CONSUMER_OFFSET_BYTES => 4,
    crate::universal_serial_bus_transfer::COMPLETION_PRODUCER_OFFSET_BYTES => 8,
    crate::universal_serial_bus_transfer::COMPLETION_CONSUMER_OFFSET_BYTES => 12,
    crate::universal_serial_bus_transfer::REQUEST_RING_OFFSET_BYTES => 64,
    crate::universal_serial_bus_transfer::COMPLETION_RING_OFFSET_BYTES => 576,
    crate::universal_serial_bus_transfer::RINGS_END_OFFSET_BYTES => 1088,
    crate::universal_serial_bus_transfer::SLOT_DECLARATION_BYTES => 16,
    crate::universal_serial_bus_transfer::SLOT_TABLE_OFFSET_BYTES => 0,
    crate::universal_serial_bus_transfer::Operation::VERSION_QUERY => Operation::from(0u8),
    crate::universal_serial_bus_transfer::Operation::SET_UP => Operation::from(1u8),
    crate::universal_serial_bus_transfer::Operation::DOORBELL => Operation::from(2u8),
    crate::universal_serial_bus_transfer::Operation::CONTROL => Operation::from(3u8),
    crate::universal_serial_bus_transfer::Operation::CLEAR_HALT => Operation::from(4u8),
    crate::universal_serial_bus_transfer::Operation::SET_ALTERNATE_SETTING => Operation::from(5u8),
    crate::universal_serial_bus_transfer::Status::Completed as i128 => 1,
    crate::universal_serial_bus_transfer::Status::Stalled as i128 => 2,
    crate::universal_serial_bus_transfer::Status::Babble as i128 => 3,
    crate::universal_serial_bus_transfer::Status::TransactionError as i128 => 4,
    crate::universal_serial_bus_transfer::Status::Timeout as i128 => 5,
    crate::universal_serial_bus_transfer::Status::DeviceGone as i128 => 6,
    crate::universal_serial_bus_transfer::Status::Canceled as i128 => 7,
    crate::universal_serial_bus_transfer::Status::Refused as i128 => 8,
}

/// A small deterministic generator (xorshift64), so the fuzz-shaped tests below cover many inputs
/// without a dependency and fail the same way on every run.
struct Inputs(u64);

impl Inputs {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn bytes<const N: usize>(&mut self) -> [u8; N] {
        let mut out = [0; N];
        for byte in &mut out {
            *byte = self.next() as u8;
        }
        out
    }

    /// Mostly-valid bytes: each byte zero half the time, so the decoders' accepting paths are
    /// reached as often as their refusals.
    fn sparse_bytes<const N: usize>(&mut self) -> [u8; N] {
        let mut out = self.bytes::<N>();
        for byte in &mut out {
            if self.next() & 1 == 0 {
                *byte = 0;
            }
        }
        out
    }
}

/// The holding the tests use: interface 2, bulk `OUT` 1, bulk `IN` 2 and interrupt
/// `IN` 3.
fn holding(every_interface: bool) -> Holding {
    let mut endpoints = EndpointSet::new();
    for byte in [0x01, 0x82, 0x83] {
        endpoints = endpoints.with(EndpointAddress::new(byte).unwrap());
    }
    Holding::new(2, endpoints, every_interface)
}

/// The layout as the module documentation's table states it, written from the table and not from
/// the constants.
#[test]
fn the_rings_sit_where_the_table_says() {
    assert_eq!(transfer::request_entry_offset_bytes(0), 64);
    assert_eq!(transfer::request_entry_offset_bytes(63), 64 + 63 * 8);
    assert_eq!(transfer::request_entry_offset_bytes(64), 64);
    assert_eq!(transfer::request_entry_offset_bytes(u32::MAX), 64 + 63 * 8);
    assert_eq!(transfer::completion_entry_offset_bytes(0), 576);
    assert_eq!(transfer::completion_entry_offset_bytes(63), 1080);
    assert_eq!(transfer::completion_entry_offset_bytes(130), 576 + 2 * 8);
    for index in [0, 1, 63, 64, 1000, u32::MAX] {
        let request = transfer::request_entry_offset_bytes(index);
        let completion = transfer::completion_entry_offset_bytes(index);
        assert!((64..576).contains(&request) && request + 8 <= 576);
        assert!((576..1088).contains(&completion) && completion + 8 <= 1088);
    }
}

/// **A producer more than 64 ahead is refused**, measured across the wrap at 2^32.
#[test]
fn outstanding_refuses_a_producer_too_far_ahead() {
    assert_eq!(transfer::outstanding(0, 0), Ok(0));
    assert_eq!(transfer::outstanding(64, 0), Ok(64));
    assert_eq!(transfer::outstanding(31, u32::MAX - 32), Ok(64));
    assert_eq!(
        transfer::outstanding(65, 0),
        Err(RingError::ProducerTooFarAhead {
            producer: 65,
            consumer: 0
        })
    );
    // A producer behind its consumer is far ahead modulo 2^32.
    assert!(transfer::outstanding(0, 1).is_err());
    let mut inputs = Inputs(0x9e37_79b9_7f4a_7c15);
    for _ in 0..10_000 {
        let producer = inputs.next() as u32;
        let consumer = inputs.next() as u32;
        let distance = u64::from(producer.wrapping_sub(consumer));
        assert_eq!(
            transfer::outstanding(producer, consumer).is_ok(),
            distance <= 64
        );
    }
}

/// **Every byte reads as an endpoint address exactly when USB 2.0 section 9.6.6 makes it one a
/// class driver may name**: number 1 to 15, bits 6:4 zero.
#[test]
fn every_endpoint_byte_is_judged_by_the_specification() {
    for byte in 0..=u8::MAX {
        let expected = (byte & 0x0f) != 0 && (byte & 0x70) == 0;
        let endpoint = EndpointAddress::new(byte);
        assert_eq!(endpoint.is_some(), expected, "{byte:#04x}");
        if let Some(endpoint) = endpoint {
            assert_eq!(endpoint.get(), byte);
            assert_eq!(endpoint.number(), byte & 0x0f);
            assert_eq!(endpoint.is_in(), byte & 0x80 != 0);
        }
    }
}

/// **An endpoint set holds exactly what was put in it**: `IN` 1 and `OUT` 1 are two endpoints.
#[test]
fn an_endpoint_set_tells_the_directions_apart() {
    let in_one = EndpointAddress::new(0x81).unwrap();
    let out_one = EndpointAddress::new(0x01).unwrap();
    let set = EndpointSet::new().with(in_one);
    assert!(set.contains(in_one));
    assert!(!set.contains(out_one));
    assert!(EndpointSet::new().is_empty());
    assert!(!set.is_empty());
    let mut every = EndpointSet::new();
    for byte in 0..=u8::MAX {
        if let Some(endpoint) = EndpointAddress::new(byte) {
            assert!(!every.contains(endpoint));
            every = every.with(endpoint);
        }
    }
}

/// **A request entry reads back as written**, and the refusals come in their documented order.
#[test]
fn a_request_entry_reads_back_and_refuses_in_order() {
    let request = TransferRequest::new(63, 0x0102_0304).unwrap();
    assert_eq!(request.encode(), [63, 0, 0, 0, 4, 3, 2, 1]);
    assert_eq!(TransferRequest::decode(request.encode()), Ok(request));
    assert_eq!(
        TransferRequest::decode([0, 0, 0, 0, 0, 0, 0, 0]),
        Ok(TransferRequest::new(0, 0).unwrap()),
        "a zero length is a zero-length packet"
    );
    assert_eq!(TransferRequest::new(64, 1), None);
    assert_eq!(
        TransferRequest::decode([64, 0, 0, 0, 1, 0, 0, 0]),
        Err(EntryError::SlotOutOfRange { slot: 64 })
    );
    assert_eq!(
        TransferRequest::decode([200, 1, 0, 0, 0, 0, 0, 0]),
        Err(EntryError::ReservedBytesSet),
        "a reserved byte is refused before the slot"
    );
}

/// **Fuzz-shaped: every request entry the class driver could write** is either refused or read
/// back to its exact bytes, and it is refused exactly when a reserved byte is set or the slot is
/// 64 or more.
#[test]
fn any_request_entry_is_refused_or_read_back_exactly() {
    let mut inputs = Inputs(0x1234_5678_9abc_def1);
    for _ in 0..50_000 {
        let mut bytes = inputs.sparse_bytes::<8>();
        if inputs.next() & 1 == 0 {
            bytes[0] &= 0x3f;
        }
        let valid = bytes[1] == 0 && bytes[2] == 0 && bytes[3] == 0 && bytes[0] < 64;
        match TransferRequest::decode(bytes) {
            Ok(request) => {
                assert!(valid);
                assert_eq!(request.encode(), bytes);
            }
            Err(_) => assert!(!valid),
        }
    }
}

/// **Every status byte is a [`Status`] or an error**: 1 to 8 read as the variants pinned above,
/// and 0 and 9 to 255 are refused, so a zeroed or newer entry never reads as a success.
#[test]
fn an_unknown_status_is_an_error() {
    for value in 0..=u8::MAX {
        match Status::try_from(value) {
            Ok(status) => {
                assert!((1..=8).contains(&value));
                assert_eq!(u8::from(status), value);
            }
            Err(refusal) => {
                assert!(!(1..=8).contains(&value));
                assert_eq!(refusal, EntryError::UnknownStatus { value });
            }
        }
    }
}

/// **A completion entry reads back as written**, and the refusals come in their documented order.
#[test]
fn a_completion_entry_reads_back_and_refuses_in_order() {
    let completion = Completion::new(5, Status::Stalled, 13).unwrap();
    assert_eq!(completion.encode(), [5, 2, 0, 0, 13, 0, 0, 0]);
    assert_eq!(Completion::decode(completion.encode()), Ok(completion));
    assert_eq!(
        Completion::decode([0; 8]),
        Err(EntryError::UnknownStatus { value: 0 }),
        "an entry nobody wrote is not a success"
    );
    assert_eq!(
        Completion::decode([99, 0, 1, 0, 0, 0, 0, 0]),
        Err(EntryError::ReservedBytesSet)
    );
    assert_eq!(
        Completion::decode([99, 9, 0, 0, 0, 0, 0, 0]),
        Err(EntryError::UnknownStatus { value: 9 })
    );
    assert_eq!(
        Completion::decode([99, 1, 0, 0, 0, 0, 0, 0]),
        Err(EntryError::SlotOutOfRange { slot: 99 })
    );
    assert_eq!(Completion::new(64, Status::Completed, 0), None);
}

/// **Fuzz-shaped: every completion entry** is either refused or read back to its exact bytes.
#[test]
fn any_completion_entry_is_refused_or_read_back_exactly() {
    let mut inputs = Inputs(0x0fed_cba9_8765_4321);
    for _ in 0..50_000 {
        let mut bytes = inputs.sparse_bytes::<8>();
        bytes[0] &= if inputs.next() & 1 == 0 { 0x3f } else { 0xff };
        bytes[1] %= if inputs.next() & 1 == 0 { 10 } else { 255 };
        let valid = bytes[2] == 0 && bytes[3] == 0 && (1..=8).contains(&bytes[1]) && bytes[0] < 64;
        match Completion::decode(bytes) {
            Ok(completion) => {
                assert!(valid);
                assert_eq!(completion.encode(), bytes);
            }
            Err(_) => assert!(!valid),
        }
    }
}

/// **A slot declaration reads back as written**, and each refusal is the one its documentation
/// names.
#[test]
fn a_slot_declaration_reads_back_and_refuses_in_order() {
    let held = holding(false);
    let bulk_in = EndpointAddress::new(0x82).unwrap();
    let slot = SlotDeclaration::new(bulk_in, 4096, 65_536);
    assert_eq!(
        slot.encode(),
        [0x82, 0, 0, 0, 0, 0x10, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0]
    );
    assert_eq!(SlotDeclaration::decode(slot.encode(), &held), Ok(slot));
    assert_eq!(slot.endpoint(), bulk_in);
    assert_eq!(slot.data_offset(), 4096);
    assert_eq!(slot.maximum_length(), 65_536);

    let mut reserved = slot.encode();
    reserved[15] = 1;
    assert_eq!(
        SlotDeclaration::decode(reserved, &held),
        Err(SlotError::ReservedBytesSet)
    );
    let mut endpoint_zero = slot.encode();
    endpoint_zero[0] = 0x80;
    assert_eq!(
        SlotDeclaration::decode(endpoint_zero, &held),
        Err(SlotError::NotAnEndpoint { byte: 0x80 })
    );
    let not_held = SlotDeclaration::new(EndpointAddress::new(0x02).unwrap(), 0, 1);
    assert_eq!(
        SlotDeclaration::decode(not_held.encode(), &held),
        Err(SlotError::EndpointNotHeld {
            endpoint: EndpointAddress::new(0x02).unwrap()
        }),
        "OUT 2 is not IN 2"
    );
    assert_eq!(
        SlotDeclaration::decode(SlotDeclaration::new(bulk_in, 0, 0).encode(), &held),
        Err(SlotError::ZeroLength)
    );
    assert_eq!(
        SlotDeclaration::decode(SlotDeclaration::new(bulk_in, 0, 131_072).encode(), &held)
            .map(SlotDeclaration::maximum_length),
        Ok(131_072),
        "the whole data area is one slot's"
    );
    assert_eq!(
        SlotDeclaration::decode(SlotDeclaration::new(bulk_in, 1, 131_072).encode(), &held),
        Err(SlotError::OutsideData {
            data_offset: 1,
            maximum_length_bytes: 131_072
        })
    );
    assert_eq!(
        SlotDeclaration::decode(
            SlotDeclaration::new(bulk_in, u32::MAX, u32::MAX).encode(),
            &held
        ),
        Err(SlotError::OutsideData {
            data_offset: u32::MAX,
            maximum_length_bytes: u32::MAX
        }),
        "an offset and length whose 32-bit sum wraps are refused"
    );
}

/// **Fuzz-shaped: every slot declaration the class driver could write** is accepted exactly when
/// the documented checks pass, written here from the documentation, and an accepted one reads back
/// to its exact bytes and lies inside the data pages.
#[test]
fn any_slot_declaration_is_judged_by_the_documented_checks() {
    let held = holding(false);
    let mut inputs = Inputs(0x5555_aaaa_3333_cccc);
    for _ in 0..50_000 {
        let mut bytes = inputs.sparse_bytes::<16>();
        if inputs.next() & 1 == 0 {
            bytes[0] = [0x01, 0x82, 0x83, 0x02, 0x81][(inputs.next() % 5) as usize];
            bytes[6] &= 0x01;
            bytes[7] = 0;
            bytes[10] &= 0x01;
            bytes[11] = 0;
        }
        let offset = u64::from(u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]));
        let length = u64::from(u32::from_le_bytes([
            bytes[8], bytes[9], bytes[10], bytes[11],
        ]));
        let valid = bytes[1..4] == [0, 0, 0]
            && bytes[12..16] == [0, 0, 0, 0]
            && matches!(bytes[0], 0x01 | 0x82 | 0x83)
            && length >= 1
            && offset + length <= 131_072;
        match SlotDeclaration::decode(bytes, &held) {
            Ok(slot) => {
                assert!(valid, "{bytes:?}");
                assert_eq!(slot.encode(), bytes);
            }
            Err(_) => assert!(!valid, "{bytes:?}"),
        }
    }
}

/// **Each call builder makes a word [`Request::decode`] reads back**, and the builders refuse a
/// slot count outside 1 to 64.
#[test]
fn every_builder_reads_back() {
    assert_eq!(transfer::set_up(0), None);
    assert_eq!(transfer::set_up(65), None);
    assert_eq!(transfer::set_up(1), Some(0x0100_0000_0000_0001));
    assert_eq!(
        Request::decode(transfer::set_up(64).unwrap(), 0),
        Ok(Request::SetUp { slot_count: 64 })
    );
    assert_eq!(Request::decode(0, 0), Ok(Request::VersionQuery));
    assert!(Request::decode(1, 0).is_err() && Request::decode(0, 1).is_err());
    assert_eq!(transfer::doorbell(), 0x0200_0000_0000_0000);
    assert_eq!(
        Request::decode(transfer::doorbell(), 0),
        Ok(Request::Doorbell)
    );
    let setup = SetupPacket::new(0xa1, 0xfe, 0, 2, 1);
    let (first, setup_word) = transfer::control(0x1_0000, setup);
    assert_eq!(first, 0x0300_0000_0001_0000);
    assert_eq!(setup_word, 0x0001_0002_0000_fea1);
    assert_eq!(
        Request::decode(first, setup_word),
        Ok(Request::Control {
            data_offset: 0x1_0000,
            setup
        })
    );
    let endpoint = EndpointAddress::new(0x82).unwrap();
    assert_eq!(transfer::clear_halt(endpoint), 0x0400_0000_0000_0082);
    assert_eq!(
        Request::decode(transfer::clear_halt(endpoint), 0),
        Ok(Request::ClearHalt { endpoint })
    );
    assert_eq!(transfer::set_alternate_setting(3), 0x0500_0000_0000_0003);
    assert_eq!(
        Request::decode(transfer::set_alternate_setting(3), 0),
        Ok(Request::SetAlternateSetting {
            alternate_setting: 3
        })
    );
}

/// **Each refusal of a call is the one its documentation names**, with the code a host server
/// answers.
#[test]
fn a_refused_call_carries_its_code() {
    let unknown = Request::decode(0x0600_0000_0000_0000, 0).unwrap_err();
    assert_eq!(
        unknown,
        DecodeError::UnknownOperation {
            operation: Operation::from(6)
        }
    );
    assert_eq!(unknown.code(), Code::UnknownOperation);
    assert_eq!(
        Request::decode(0x00ff_0000_0000_0000, 0)
            .unwrap_err()
            .code(),
        Code::InvalidInput,
        "operation 0 is the version query, which carries nothing"
    );
    let reserved = Request::decode(0x0200_0000_0000_0001, 0).unwrap_err();
    assert_eq!(
        reserved,
        DecodeError::ReservedBitsSet {
            first_word: 1,
            second_word: 0
        }
    );
    assert_eq!(reserved.code(), Code::InvalidInput);
    assert_eq!(
        Request::decode(0x0100_0000_0000_0001, 7),
        Err(DecodeError::ReservedBitsSet {
            first_word: 0,
            second_word: 7
        }),
        "the second word of a setup is reserved"
    );
    assert_eq!(
        Request::decode(0x0300_0001_0000_0000, 0),
        Err(DecodeError::ReservedBitsSet {
            first_word: 1 << 32,
            second_word: 0
        })
    );
    assert_eq!(
        Request::decode(0x0100_0000_0000_0041, 0),
        Err(DecodeError::SlotCountOutOfRange { count: 65 })
    );
    assert_eq!(
        Request::decode(0x0100_0000_0000_0000, 0),
        Err(DecodeError::SlotCountOutOfRange { count: 0 })
    );
    assert_eq!(
        Request::decode(0x0400_0000_0000_0080, 0),
        Err(DecodeError::NotAnEndpoint { byte: 0x80 })
    );
    for refusal in [
        DecodeError::SlotCountOutOfRange { count: 0 },
        DecodeError::NotAnEndpoint { byte: 0 },
    ] {
        assert_eq!(refusal.code(), Code::InvalidInput);
        assert!(!refusal.to_string().is_empty());
    }
}

/// **Fuzz-shaped: every pair of words** is refused or read back: a decoded call rebuilt with the
/// builders gives the same two words.
#[test]
fn any_call_is_refused_or_rebuilt_exactly() {
    let mut inputs = Inputs(0xdead_beef_cafe_f00d);
    for _ in 0..100_000 {
        let operation = inputs.next() % 7;
        let mut first = (operation << 56) | (inputs.next() & 0x00ff_ffff_ffff_ffff);
        if inputs.next() & 3 != 0 {
            first &= 0xff00_0000_ffff_ffff;
        }
        if inputs.next() & 3 != 0 {
            first &= 0xff00_0000_0000_00ff;
        }
        let argument_word = if inputs.next() & 1 == 0 {
            0
        } else {
            inputs.next()
        };
        let rebuilt = match Request::decode(first, argument_word) {
            Ok(Request::VersionQuery) => (0, 0),
            Ok(Request::SetUp { slot_count }) => (transfer::set_up(slot_count.into()).unwrap(), 0),
            Ok(Request::Doorbell) => (transfer::doorbell(), 0),
            Ok(Request::Control { data_offset, setup }) => transfer::control(data_offset, setup),
            Ok(Request::ClearHalt { endpoint }) => (transfer::clear_halt(endpoint), 0),
            Ok(Request::SetAlternateSetting { alternate_setting }) => {
                (transfer::set_alternate_setting(alternate_setting), 0)
            }
            Err(refusal) => {
                assert!(matches!(
                    refusal.code(),
                    Code::UnknownOperation | Code::InvalidInput
                ));
                continue;
            }
        };
        assert_eq!(rebuilt, (first, argument_word));
    }
}

/// **A setup packet's word is its eight wire bytes**, `bmRequestType` first.
#[test]
fn a_setup_packet_is_its_wire_bytes() {
    let packet = SetupPacket::new(0x80, 6, 0x0100, 0, 18);
    assert_eq!(packet.to_word().to_le_bytes(), [0x80, 6, 0, 1, 0, 0, 18, 0]);
    let mut inputs = Inputs(77);
    for _ in 0..10_000 {
        let word = inputs.next();
        let packet = SetupPacket::from_word(word);
        assert_eq!(packet.to_word(), word);
        let bytes = word.to_le_bytes();
        assert_eq!(packet.request_type(), bytes[0]);
        assert_eq!(packet.request(), bytes[1]);
        assert_eq!(packet.value(), u16::from_le_bytes([bytes[2], bytes[3]]));
        assert_eq!(packet.index(), u16::from_le_bytes([bytes[4], bytes[5]]));
        assert_eq!(packet.length(), u16::from_le_bytes([bytes[6], bytes[7]]));
    }
}

/// The allow-list as [`ControlTransfer::admit`]'s documentation states it, written out here
/// independently, for the holding [`holding`] builds.
fn is_allowed_by_the_documentation(setup: SetupPacket, every_interface: bool) -> bool {
    let kind = (setup.request_type() >> 5) & 3;
    let recipient = setup.request_type() & 0x1f;
    let device_to_host = setup.request_type() & 0x80 != 0;
    let own_interface = setup.index() == 2;
    let own_endpoint = matches!(setup.index(), 0x01 | 0x82 | 0x83);
    match kind {
        0 => match (setup.request(), recipient) {
            (6, 0) => device_to_host,
            (6, 1) => device_to_host && own_interface,
            (0, 1) => device_to_host && setup.value() == 0 && setup.length() == 2 && own_interface,
            (0, 2) => device_to_host && setup.value() == 0 && setup.length() == 2 && own_endpoint,
            _ => false,
        },
        1 => match recipient {
            1 => own_interface,
            2 => own_endpoint,
            _ => false,
        },
        2 => every_interface && recipient <= 3,
        _ => false,
    }
}

/// **The allow-list, case by case**: what a keyboard and a mass-storage driver send is allowed,
/// and the requests that would reach past the caller's interface are refused with their reason.
#[test]
fn the_allow_list_admits_the_class_requests_and_refuses_the_rest() {
    let held = holding(false);
    let admit = |setup| ControlTransfer::admit(setup, 0, &held);
    // SET_IDLE and SET_PROTOCOL to the caller's interface (HID 1.11 section 7.2).
    assert!(admit(SetupPacket::new(0x21, 0x0a, 0, 2, 0)).is_ok());
    assert!(admit(SetupPacket::new(0x21, 0x0b, 0, 2, 0)).is_ok());
    // GET_MAX_LUN and BULK_ONLY_RESET (BBB section 3).
    let lun = admit(SetupPacket::new(0xa1, 0xfe, 0, 2, 1)).unwrap();
    assert_eq!(lun.direction(), Direction::In);
    assert_eq!(
        admit(SetupPacket::new(0x21, 0xff, 0, 2, 0))
            .unwrap()
            .direction(),
        Direction::Out
    );
    // GET_DESCRIPTOR of the device, and of the caller's interface (a HID report descriptor).
    assert!(admit(SetupPacket::new(0x80, 6, 0x0100, 0, 18)).is_ok());
    assert!(admit(SetupPacket::new(0x81, 6, 0x2200, 2, 63)).is_ok());
    // GET_STATUS of an endpoint the caller holds.
    assert!(admit(SetupPacket::new(0x82, 0, 0, 0x82, 2)).is_ok());

    assert_eq!(
        admit(SetupPacket::new(0x21, 0x0a, 0, 3, 0)),
        Err(ControlRefusal::NotTheCallers),
        "another interface"
    );
    assert_eq!(
        admit(SetupPacket::new(0x21, 0x0a, 0, 0x0102, 0)),
        Err(ControlRefusal::NotTheCallers),
        "wIndex's high byte is not ignored"
    );
    assert_eq!(
        admit(SetupPacket::new(0x20, 0x01, 0, 0, 0)),
        Err(ControlRefusal::ClassRecipient),
        "a class request to the device"
    );
    assert_eq!(
        admit(SetupPacket::new(0x00, 9, 1, 0, 0)),
        Err(ControlRefusal::StandardRequest),
        "SET_CONFIGURATION is the host server's"
    );
    assert_eq!(
        admit(SetupPacket::new(0x02, 1, 0, 0x82, 0)),
        Err(ControlRefusal::StandardRequest),
        "CLEAR_FEATURE goes through CLEAR_HALT"
    );
    assert_eq!(
        admit(SetupPacket::new(0x01, 11, 1, 2, 0)),
        Err(ControlRefusal::StandardRequest),
        "SET_INTERFACE goes through SET_ALTERNATE_SETTING"
    );
    assert_eq!(
        admit(SetupPacket::new(0x00, 6, 0x0100, 0, 18)),
        Err(ControlRefusal::NotTheCallers),
        "GET_DESCRIPTOR host to device"
    );
    assert_eq!(
        admit(SetupPacket::new(0xc0, 1, 0, 0, 4)),
        Err(ControlRefusal::VendorRequest)
    );
    assert!(ControlTransfer::admit(SetupPacket::new(0xc0, 1, 0, 0, 4), 0, &holding(true)).is_ok());
    assert_eq!(
        admit(SetupPacket::new(0x60, 1, 0, 0, 0)),
        Err(ControlRefusal::ReservedType)
    );
    assert_eq!(
        ControlTransfer::admit(SetupPacket::new(0xa1, 0xfe, 0, 2, 2), 131_071, &held),
        Err(ControlRefusal::OutsideData)
    );
    assert!(ControlTransfer::admit(SetupPacket::new(0xa1, 0xfe, 0, 2, 1), 131_071, &held).is_ok());
    assert!(
        ControlTransfer::admit(SetupPacket::new(0x21, 0x0a, 0, 2, 0), 131_072, &held).is_ok(),
        "a transfer with no data stage may name the end of the data pages"
    );
}

/// **Fuzz-shaped: every setup packet and data offset** is admitted exactly when the documented
/// allow-list and the bounds admit it, and an admitted transfer carries the setup packet it was
/// given, its offset, and the direction of bit 7.
#[test]
fn any_control_transfer_is_judged_by_the_documented_allow_list() {
    let mut inputs = Inputs(0x0123_4567_89ab_cdef);
    for round in 0..200_000_u32 {
        let every_interface = round % 2 == 0;
        let held = holding(every_interface);
        let mut word = inputs.next();
        // Steer toward the accepting paths: small requests, indices the holding knows, short
        // lengths.
        if inputs.next() & 1 == 0 {
            let bytes = word.to_le_bytes();
            let index = [0u16, 2, 3, 0x01, 0x82, 0x83, 0x02][(inputs.next() % 7) as usize];
            word = SetupPacket::new(
                bytes[0] & 0xe3,
                bytes[1] % 12,
                if inputs.next() & 1 == 0 {
                    0
                } else {
                    u16::from(bytes[2])
                },
                index,
                [0u16, 1, 2, 18, 4096][(inputs.next() % 5) as usize],
            )
            .to_word();
        }
        let setup = SetupPacket::from_word(word);
        let offset = match inputs.next() % 4 {
            0 => 0,
            1 => 131_072 - u32::from(setup.length()),
            2 => 131_073 - u32::from(setup.length()),
            _ => inputs.next() as u32,
        };
        let fits = u64::from(offset) + u64::from(setup.length()) <= 131_072;
        let expected = is_allowed_by_the_documentation(setup, every_interface) && fits;
        match ControlTransfer::admit(setup, offset, &held) {
            Ok(transfer) => {
                assert!(expected, "{setup:?} at {offset}");
                assert_eq!(transfer.setup(), setup);
                assert_eq!(transfer.data_offset(), offset);
                let direction = if setup.request_type() & 0x80 != 0 {
                    Direction::In
                } else {
                    Direction::Out
                };
                assert_eq!(transfer.direction(), direction);
            }
            Err(_) => assert!(!expected, "{setup:?} at {offset}"),
        }
    }
}

/// **A reply word reads back**, a negative word is a refusal, and a word with an undefined bit or
/// status is not read as a reply.
#[test]
fn a_reply_word_reads_back_and_tells_a_refusal_apart() {
    let reply = ControlReply::new(Status::Completed, 18);
    assert_eq!(reply.word(), 0x0000_0012_0000_0001);
    assert_eq!(ControlReply::decode(reply.word()), Ok(reply));
    let refused = Code::InvalidInput.word();
    assert_eq!(
        ControlReply::decode(refused as u64),
        Err(ReplyError::Refused { word: refused })
    );
    assert_eq!(
        ControlReply::decode(0x100 | 1),
        Err(ReplyError::ReservedBitsSet { bits: 0x100 })
    );
    assert_eq!(
        ControlReply::decode(0),
        Err(ReplyError::UnknownStatus { value: 0 })
    );
    let mut inputs = Inputs(4242);
    for _ in 0..50_000 {
        let mut word = inputs.next();
        if inputs.next() & 1 == 0 {
            word &= 0x0000_ffff_0000_000f;
        }
        if let Ok(reply) = ControlReply::decode(word) {
            assert_eq!(reply.word(), word);
        }
    }
}

/// Every refusal type says something when displayed, so a log line is never empty.
#[test]
fn every_refusal_displays() {
    let texts = [
        RingError::ProducerTooFarAhead {
            producer: 65,
            consumer: 0,
        }
        .to_string(),
        SlotError::ReservedBytesSet.to_string(),
        SlotError::NotAnEndpoint { byte: 0 }.to_string(),
        SlotError::EndpointNotHeld {
            endpoint: EndpointAddress::new(1).unwrap(),
        }
        .to_string(),
        SlotError::ZeroLength.to_string(),
        SlotError::OutsideData {
            data_offset: 1,
            maximum_length_bytes: 131_072,
        }
        .to_string(),
        EntryError::ReservedBytesSet.to_string(),
        EntryError::SlotOutOfRange { slot: 64 }.to_string(),
        EntryError::UnknownStatus { value: 0 }.to_string(),
        DecodeError::UnknownOperation {
            operation: Operation::from(9),
        }
        .to_string(),
        DecodeError::ReservedBitsSet {
            first_word: 1,
            second_word: 0,
        }
        .to_string(),
        ControlRefusal::StandardRequest.to_string(),
        ControlRefusal::ClassRecipient.to_string(),
        ControlRefusal::VendorRequest.to_string(),
        ControlRefusal::ReservedType.to_string(),
        ControlRefusal::NotTheCallers.to_string(),
        ControlRefusal::OutsideData.to_string(),
        ReplyError::Refused { word: -1 }.to_string(),
        ReplyError::ReservedBitsSet { bits: 2 }.to_string(),
        ReplyError::UnknownStatus { value: 0 }.to_string(),
    ];
    for text in texts {
        assert!(!text.is_empty());
    }
    assert_eq!(u8::from(Operation::SET_UP), 1);
    let held = holding(true);
    assert_eq!(held.interface_number(), 2);
    assert!(held.holds_every_interface());
    assert!(
        held.endpoints()
            .contains(EndpointAddress::new(0x83).unwrap())
    );
}

/// **Every accessor answers the field it names**, and the refusals that compare several bytes see
/// each byte: two reserved bytes set to one value are still refused.
#[test]
fn the_accessors_answer_their_fields() {
    let request = TransferRequest::new(7, 0x0102_0304).unwrap();
    assert_eq!((request.slot(), request.length()), (7, 0x0102_0304));
    let completion = Completion::new(9, Status::Babble, 0x0a0b_0c0d).unwrap();
    assert_eq!(
        (
            completion.slot(),
            completion.status(),
            completion.bytes_moved()
        ),
        (9, Status::Babble, 0x0a0b_0c0d)
    );
    let reply = ControlReply::new(Status::Timeout, 0x1234);
    assert_eq!(
        (reply.status(), reply.bytes_moved()),
        (Status::Timeout, 0x1234)
    );
    assert_eq!(u8::from(Operation::SET_ALTERNATE_SETTING), 5);
    assert!(!holding(false).holds_every_interface());

    let endpoint = EndpointAddress::new(0x83).unwrap();
    let twice = EndpointSet::new().with(endpoint).with(endpoint);
    assert!(
        twice.contains(endpoint),
        "adding an endpoint again keeps it"
    );

    let held = holding(false);
    let mut slot = SlotDeclaration::new(endpoint, 0, 8).encode();
    slot[1] = 1;
    slot[2] = 1;
    assert_eq!(
        SlotDeclaration::decode(slot, &held),
        Err(SlotError::ReservedBytesSet)
    );
    let mut slot = SlotDeclaration::new(endpoint, 0, 8).encode();
    slot[3] = 1;
    slot[12] = 1;
    assert_eq!(
        SlotDeclaration::decode(slot, &held),
        Err(SlotError::ReservedBytesSet)
    );
    let mut slot = SlotDeclaration::new(endpoint, 0, 8).encode();
    slot[13] = 2;
    slot[14] = 2;
    assert_eq!(
        SlotDeclaration::decode(slot, &held),
        Err(SlotError::ReservedBytesSet)
    );
    let mut slot = SlotDeclaration::new(endpoint, 0, 8).encode();
    slot[14] = 4;
    slot[15] = 4;
    assert_eq!(
        SlotDeclaration::decode(slot, &held),
        Err(SlotError::ReservedBytesSet)
    );
    assert_eq!(
        Request::decode(transfer::set_up(1).unwrap(), 0),
        Ok(Request::SetUp { slot_count: 1 }),
        "one slot is a setup"
    );
}
