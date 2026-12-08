//! Fuzz every decoder of the USB transfer interface with the bytes a class driver controls. The
//! input is read as a holding (seven bytes), then a request entry, a completion entry, a slot
//! declaration, a call's two words, a data offset and a reply word. Everything a decoder accepts
//! must encode back to the bytes it was read from, and an admitted control transfer must lie inside
//! the data pages.

#![no_main]

use libfuzzer_sys::fuzz_target;
use moho_abi::universal_serial_bus_transfer::{
    self as transfer, Completion, ControlReply, ControlTransfer, DATA_BYTES, EndpointAddress,
    EndpointSet, Holding, Request, SetupPacket, SlotDeclaration, TransferRequest,
};

/// The next `N` bytes of the input, zero past its end.
fn take<const N: usize>(bytes: &mut &[u8]) -> [u8; N] {
    let mut out = [0; N];
    let count = bytes.len().min(N);
    out[..count].copy_from_slice(&bytes[..count]);
    *bytes = &bytes[count..];
    out
}

fuzz_target!(|input: &[u8]| {
    let mut bytes = input;
    let head = take::<7>(&mut bytes);
    let mut endpoints = EndpointSet::new();
    for address in &head[2..6] {
        if let Some(endpoint) = EndpointAddress::new(*address) {
            endpoints = endpoints.with(endpoint);
        }
    }
    let holding = Holding::new(head[0], endpoints, head[1] & 1 != 0);

    let entry = take::<8>(&mut bytes);
    if let Ok(request) = TransferRequest::decode(entry) {
        assert_eq!(request.encode(), entry);
        assert!(usize::from(request.slot()) < transfer::MAXIMUM_SLOTS);
    }
    let entry = take::<8>(&mut bytes);
    if let Ok(completion) = Completion::decode(entry) {
        assert_eq!(completion.encode(), entry);
    }
    let declaration = take::<16>(&mut bytes);
    if let Ok(slot) = SlotDeclaration::decode(declaration, &holding) {
        assert_eq!(slot.encode(), declaration);
        assert!(holding.endpoints().contains(slot.endpoint()));
        assert!(slot.maximum_length() >= 1);
        assert!(
            u64::from(slot.data_offset()) + u64::from(slot.maximum_length())
                <= u64::from(DATA_BYTES)
        );
    }
    let first = u64::from_le_bytes(take::<8>(&mut bytes));
    let second = u64::from_le_bytes(take::<8>(&mut bytes));
    if let Ok(call) = Request::decode(first, second) {
        let rebuilt = match call {
            Request::SetUp { slot_count, .. } => (transfer::set_up(slot_count.into()), 0),
            Request::Doorbell => (Some(transfer::doorbell()), 0),
            Request::Control {
                data_offset, setup, ..
            } => {
                let (word, packet) = transfer::control(data_offset, setup);
                (Some(word), packet)
            }
            Request::ClearHalt { endpoint, .. } => (Some(transfer::clear_halt(endpoint)), 0),
            Request::SetAlternateSetting {
                alternate_setting, ..
            } => (Some(transfer::set_alternate_setting(alternate_setting)), 0),
            _ => unreachable!("a call this target does not know"),
        };
        assert_eq!(rebuilt, (Some(first), second));
    }
    let setup = SetupPacket::from_word(second);
    let offset = u32::from_le_bytes(take::<4>(&mut bytes));
    if let Ok(admitted) = ControlTransfer::admit(setup, offset, &holding) {
        assert_eq!(admitted.setup(), setup);
        assert!(u64::from(offset) + u64::from(setup.length()) <= u64::from(DATA_BYTES));
    }
    let word = u64::from_le_bytes(take::<8>(&mut bytes));
    if let Ok(reply) = ControlReply::decode(word) {
        assert_eq!(reply.word(), word);
    }
    let producer = u32::from_le_bytes(take::<4>(&mut bytes));
    let consumer = u32::from_le_bytes(take::<4>(&mut bytes));
    if let Ok(waiting) = transfer::outstanding(producer, consumer) {
        assert!(waiting <= transfer::RING_ENTRIES);
    }
});
