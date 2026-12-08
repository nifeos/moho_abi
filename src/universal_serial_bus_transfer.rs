//! **The USB transfer interface** (class driver to host server): how a USB class driver that runs
//! as its own process asks the one process that owns the host controller to move bytes on the
//! endpoints of the interface it holds.
//!
//! The host server alone programs the controller. A class driver holds a window, a range of the
//! memory the controller may reach, and names transfers into it; it never writes the controller's
//! own work items. The controller has one requester id, so every class driver's window sits in one
//! input-output memory management unit (IOMMU) domain, and the host server's checks are what keep
//! one driver's buffers apart from another's. This module holds the shared half of those checks: the
//! layout, the entries and their decoders, the slot declarations and the control-transfer allow-list.
//! The host server keeps the state (which slot is in flight, which endpoint is halted).
//!
//! # The shape: slots declared at setup
//!
//! The class driver declares its transfers once, at setup, as up to [`MAXIMUM_SLOTS`] slots. A slot
//! fixes an endpoint of the caller's own interface (bulk or interrupt), a range in the window's
//! data pages and a maximum length ([`SlotDeclaration`]). The host server checks each slot once,
//! then a request names only a slot index and a length ([`TransferRequest`]). Per request the host
//! server checks that the index is below the declared count, that the slot is idle and that the
//! length is within the slot's maximum. The slot index is the tag a completion carries back.
//!
//! A slot is idle, in flight, or done: done from the moment the host server writes its completion
//! until the class driver's completion consumer index passes that completion. Only an idle slot
//! takes a request, so no more than [`MAXIMUM_SLOTS`] completions are ever unread and the
//! completion ring, of [`RING_ENTRIES`], cannot overflow.
//!
//! This is FreeBSD's shape (`usbd_transfer_setup` takes a `struct usb_config` table that fixes
//! each transfer's endpoint, direction and buffer size, and nothing outside the table can be
//! started), with queued requests in place of FreeBSD's callbacks, as Fuchsia's
//! `fuchsia.hardware.usb.endpoint` and Genode's interface session queue them across a process
//! boundary, each with a cap of 64.
//!
//! # The window
//!
//! [`WINDOW_PAGES`] pages: one control page, then [`DATA_PAGES`] data pages. The host server fixes
//! the window's size when it grants it, and never points a transfer at the control page. Every
//! offset a slot or a control transfer names counts from the first data page. Every number in the
//! window is little-endian.
//!
//! | control page bytes | contents | written by |
//! |---|---|---|
//! | 0 to 3 | request producer index | class driver |
//! | 4 to 7 | request consumer index | host server |
//! | 8 to 11 | completion producer index | host server |
//! | 12 to 15 | completion consumer index | class driver |
//! | 16 to 63 | reserved, zero | |
//! | 64 to 575 | the request ring: [`RING_ENTRIES`] [`TransferRequest`]s of [`ENTRY_BYTES`] | class driver |
//! | 576 to 1087 | the completion ring: [`RING_ENTRIES`] [`Completion`]s of [`ENTRY_BYTES`] | host server |
//! | 1088 to 4095 | reserved, zero | |
//!
//! The indices run free and wrap at 2^32; entry `i` of a ring sits at position `i % RING_ENTRIES`
//! ([`request_entry_offset_bytes`], [`completion_entry_offset_bytes`]). A producer writes an entry,
//! then its index with release ordering; a consumer reads the index with acquire ordering, then
//! the entry. The host server reads each index and entry once, into its own memory, before it
//! checks it, and [`outstanding`] refuses a producer more than [`RING_ENTRIES`] ahead of its
//! consumer.
//!
//! At setup the class driver writes its slot table at the start of the data pages
//! ([`SLOT_TABLE_OFFSET_BYTES`]): [`SlotDeclaration`]s of [`SLOT_DECLARATION_BYTES`], one per
//! slot. The host server reads the table once, during [`Operation::SET_UP`], and the bytes are the
//! class driver's again when the call returns.
//!
//! # The calls
//!
//! Every call sends two words and blocks for a reply word. The first word carries the
//! [`Operation`] in bits 63:56 ([`crate::OPERATION_SHIFT`]); [`Request::decode`] reads both words
//! and refuses a bit an operation does not define. A refused call answers the word of a
//! [`Code`] ([`DecodeError::code`]).
//!
//! - [`Operation::SET_UP`] declares the slots, once.
//! - [`Operation::DOORBELL`] says requests wait in the request ring. Completions come back in the
//!   completion ring, and a notification the host server signals says they wait.
//! - [`Operation::CONTROL`] makes one control transfer on endpoint 0, synchronously, if
//!   [`ControlTransfer::admit`] allows it.
//! - [`Operation::CLEAR_HALT`] clears a halted endpoint of the caller's: the host server resets the
//!   endpoint on the controller and sends `CLEAR_FEATURE(ENDPOINT_HALT)` to the device.
//! - [`Operation::SET_ALTERNATE_SETTING`] selects an alternate setting of the caller's interface:
//!   the host server reconfigures the controller's endpoints first, then sends `SET_INTERFACE`.
//!
//! The three USB calls answer a [`ControlReply`] word: a [`Status`] and the bytes moved.
//!
//! # A stall
//!
//! A stall completes the stalled slot with [`Status::Stalled`], and the host server completes every
//! other slot still queued on that endpoint with [`Status::Cancelled`]. A request that names the
//! endpoint before the halt is cleared completes with [`Status::Cancelled`] too. The class driver
//! clears the halt ([`Operation::CLEAR_HALT`]) and submits again. This keeps a status read queued
//! behind a stalled data stage from reaching an endpoint the device still holds halted, the
//! bulk-only transport's section 6.7.2. OpenBSD keeps its pipe's queue running after a stall; this
//! interface stops it.
//!
//! # Identity
//!
//! [`INTERFACE_ID`] 27 and [`VERSION`] `1 << 16`. The crate's own [`VERSION`](crate::VERSION)
//! does not cover this module.
//!
//! *(The module's name and every name in it are provisional.)*
//!
//! # Examples
//!
//! ```
//! use moho_abi::universal_serial_bus_transfer::{
//!     self as transfer, Completion, EndpointAddress, EndpointSet, Holding, SlotDeclaration,
//!     Status, TransferRequest,
//! };
//!
//! // A mass-storage driver holds interface 0 with bulk OUT 1 and bulk IN 2.
//! let bulk_out = EndpointAddress::new(0x01).unwrap();
//! let bulk_in = EndpointAddress::new(0x82).unwrap();
//! let holding = Holding::new(0, EndpointSet::new().with(bulk_out).with(bulk_in), false);
//!
//! // Slot 1 reads up to 64 KiB into data pages 1 to 16.
//! let slot = SlotDeclaration::new(bulk_in, 4096, 65_536);
//! assert_eq!(SlotDeclaration::decode(slot.encode(), &holding), Ok(slot));
//!
//! // A request names only the slot and a length; its completion names the slot back.
//! let asked = TransferRequest::new(1, 65_536).unwrap();
//! assert_eq!(TransferRequest::decode(asked.encode()), Ok(asked));
//! let done = Completion::new(1, Status::Completed, 512).unwrap();
//! assert_eq!(Completion::decode(done.encode()), Ok(done));
//! assert_eq!(transfer::outstanding(3, 0), Ok(3));
//! ```

use crate::service_error::Code;

/// The interface's version, 1.0: the breaking part in bits 31:16 and the additions part in bits
/// 15:0.
///
/// The version covers every number a peer compiles in: the window's layout, the entries, the slot
/// declaration, each [`Operation`] and its words, each [`Status`] and the control allow-list. A new
/// operation or a new status is an additions change; a change to the meaning of anything already
/// here raises the breaking part. Raising [`MAXIMUM_SLOTS`] is an additions change only together
/// with the rings it bounds, so it is breaking today.
///
/// No request carries the version. A program declares it beside [`INTERFACE_ID`] in the note that
/// lists its interfaces.
pub const VERSION: u32 = 1 << 16;

/// This interface's number: 27, naming the USB transfer interface. The number is this interface's
/// for good; a format change is a new version, never a new number.
pub const INTERFACE_ID: u64 = 27;

/// One page of the window, in bytes.
pub const PAGE_BYTES: usize = 4096;

/// The data pages that follow the control page: 32, so 128 KiB of transfer buffers.
pub const DATA_PAGES: usize = 32;

/// The data pages' size in bytes, the bound every offset and range is checked against.
pub const DATA_BYTES: u32 = 131_072;

/// The window's size in pages: the control page and the data pages.
pub const WINDOW_PAGES: usize = 33;

/// The most slots one class driver declares, and so the most transfers it has outstanding.
pub const MAXIMUM_SLOTS: usize = 64;

/// The entries in each ring: as many as there are slots, so a slot that is not idle always has a
/// place in each.
pub const RING_ENTRIES: u32 = 64;

/// One ring entry, request or completion, in bytes.
pub const ENTRY_BYTES: usize = 8;

/// Where the request producer index sits in the control page, written by the class driver.
pub const REQUEST_PRODUCER_OFFSET_BYTES: usize = 0;

/// Where the request consumer index sits in the control page, written by the host server.
pub const REQUEST_CONSUMER_OFFSET_BYTES: usize = 4;

/// Where the completion producer index sits in the control page, written by the host server.
pub const COMPLETION_PRODUCER_OFFSET_BYTES: usize = 8;

/// Where the completion consumer index sits in the control page, written by the class driver.
pub const COMPLETION_CONSUMER_OFFSET_BYTES: usize = 12;

/// Where the request ring starts in the control page.
pub const REQUEST_RING_OFFSET_BYTES: usize = 64;

/// Where the completion ring starts in the control page.
pub const COMPLETION_RING_OFFSET_BYTES: usize = 576;

/// The first byte of the control page past the completion ring. Every byte from here to the
/// page's end is reserved and zero.
pub const RINGS_END_OFFSET_BYTES: usize = 1088;

/// One slot declaration, in bytes.
pub const SLOT_DECLARATION_BYTES: usize = 16;

/// Where the slot table sits at setup, counted from the first data page: its start.
pub const SLOT_TABLE_OFFSET_BYTES: u32 = 0;

// The layout's arithmetic, checked by the build.
const _: () = {
    assert!(DATA_BYTES as usize == DATA_PAGES * PAGE_BYTES);
    assert!(WINDOW_PAGES == DATA_PAGES + 1);
    assert!(RING_ENTRIES as usize == MAXIMUM_SLOTS);
    assert!(
        REQUEST_RING_OFFSET_BYTES + RING_ENTRIES as usize * ENTRY_BYTES
            == COMPLETION_RING_OFFSET_BYTES
    );
    assert!(
        COMPLETION_RING_OFFSET_BYTES + RING_ENTRIES as usize * ENTRY_BYTES
            == RINGS_END_OFFSET_BYTES
    );
    assert!(RINGS_END_OFFSET_BYTES <= PAGE_BYTES);
    assert!(COMPLETION_CONSUMER_OFFSET_BYTES + 4 <= REQUEST_RING_OFFSET_BYTES);
    assert!(
        SLOT_TABLE_OFFSET_BYTES as usize + MAXIMUM_SLOTS * SLOT_DECLARATION_BYTES <= PAGE_BYTES
    );
    // A slot index fits the one byte an entry gives it.
    assert!(MAXIMUM_SLOTS <= 256);
};

/// **How many entries wait in a ring**: `producer - consumer`, wrapping at 2^32.
///
/// # Errors
///
/// [`RingError::ProducerTooFarAhead`] when the producer is more than [`RING_ENTRIES`] ahead of
/// the consumer, which no honest producer writes. A host server that gets it from a class driver
/// refuses the call that read it.
///
/// # Examples
///
/// ```
/// use moho_abi::universal_serial_bus_transfer::{RingError, outstanding};
///
/// assert_eq!(outstanding(2, u32::MAX), Ok(3)); // the indices wrap
/// assert!(matches!(outstanding(65, 0), Err(RingError::ProducerTooFarAhead { .. })));
/// ```
pub const fn outstanding(producer: u32, consumer: u32) -> Result<u32, RingError> {
    let waiting = producer.wrapping_sub(consumer);
    if waiting > RING_ENTRIES {
        return Err(RingError::ProducerTooFarAhead { producer, consumer });
    }
    Ok(waiting)
}

/// Why [`outstanding`] refused a pair of indices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RingError {
    /// The producer index is more than [`RING_ENTRIES`] ahead of the consumer index.
    #[non_exhaustive]
    ProducerTooFarAhead {
        /// The producer index read.
        producer: u32,
        /// The consumer index it was measured from.
        consumer: u32,
    },
}

impl core::fmt::Display for RingError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            RingError::ProducerTooFarAhead { producer, consumer } => write!(
                formatter,
                "producer index {producer} is more than {RING_ENTRIES} ahead of consumer index \
                 {consumer}"
            ),
        }
    }
}

impl core::error::Error for RingError {}

/// The control-page offset of request entry `index`: the request ring's start plus its position.
#[must_use]
pub const fn request_entry_offset_bytes(index: u32) -> usize {
    REQUEST_RING_OFFSET_BYTES + (index % RING_ENTRIES) as usize * ENTRY_BYTES
}

/// The control-page offset of completion entry `index`: the completion ring's start plus its
/// position.
#[must_use]
pub const fn completion_entry_offset_bytes(index: u32) -> usize {
    COMPLETION_RING_OFFSET_BYTES + (index % RING_ENTRIES) as usize * ENTRY_BYTES
}

/// **An endpoint address**: the endpoint number in bits 3:0 and the direction in bit 7 (set for
/// IN, device to host), as USB 2.0 section 9.6.6 spells `bEndpointAddress`.
///
/// Endpoint 0 is the control endpoint, which only the host server uses, so [`EndpointAddress::new`]
/// refuses it along with any address with a bit of 6:4 set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EndpointAddress(u8);

impl EndpointAddress {
    /// The direction bit: set for IN.
    const IN: u8 = 0x80;

    /// **An endpoint address a class driver may name**, or `None` for endpoint 0 or a reserved
    /// bit.
    #[must_use]
    pub const fn new(address: u8) -> Option<Self> {
        if address & 0x70 != 0 || address & 0x0f == 0 {
            return None;
        }
        Some(Self(address))
    }

    /// The address as the device's descriptor spells it.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    /// The endpoint number, 1 to 15.
    #[must_use]
    pub const fn number(self) -> u8 {
        self.0 & 0x0f
    }

    /// `true` for an IN endpoint, which moves bytes from the device to the host.
    #[must_use]
    pub const fn is_in(self) -> bool {
        self.0 & Self::IN != 0
    }

    /// This endpoint's bit in an [`EndpointSet`]: the number, plus 16 for IN.
    const fn bit(self) -> u32 {
        1 << (self.number() as u32 + if self.is_in() { 16 } else { 0 })
    }
}

/// **A set of endpoint addresses**, one bit each: the endpoints the host server hands a class
/// driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct EndpointSet(u32);

impl EndpointSet {
    /// The set that holds no endpoint.
    #[must_use]
    pub const fn new() -> Self {
        Self(0)
    }

    /// This set with `endpoint` in it.
    #[must_use]
    pub const fn with(self, endpoint: EndpointAddress) -> Self {
        Self(self.0 | endpoint.bit())
    }

    /// `true` when `endpoint` is in the set.
    #[must_use]
    pub const fn contains(self, endpoint: EndpointAddress) -> bool {
        self.0 & endpoint.bit() != 0
    }

    /// `true` when the set holds no endpoint.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// **What a class driver holds**, as the host server knows it: the number of its interface, the
/// bulk and interrupt endpoints of that interface's current alternate setting, and whether it holds
/// every interface of the device.
///
/// The host server builds it from the device's descriptors, never from anything the class driver
/// says, and checks each slot and control transfer against it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Holding {
    interface_number: u8,
    endpoints: EndpointSet,
    every_interface: bool,
}

impl Holding {
    /// A class driver's holding: interface `interface_number`, its bulk and interrupt `endpoints`,
    /// and `every_interface` when the device has no other interface or the driver holds them all.
    #[must_use]
    pub const fn new(interface_number: u8, endpoints: EndpointSet, every_interface: bool) -> Self {
        Self {
            interface_number,
            endpoints,
            every_interface,
        }
    }

    /// The interface's number, `bInterfaceNumber`.
    #[must_use]
    pub const fn interface_number(self) -> u8 {
        self.interface_number
    }

    /// The interface's bulk and interrupt endpoints.
    #[must_use]
    pub const fn endpoints(self) -> EndpointSet {
        self.endpoints
    }

    /// `true` when the driver holds every interface of the device, which is what admits a vendor
    /// request.
    #[must_use]
    pub const fn holds_every_interface(self) -> bool {
        self.every_interface
    }
}

/// **One slot, as the class driver declares it at setup**: an endpoint, where its bytes go in the
/// data pages, and the most one transfer on it moves.
///
/// Its [`SLOT_DECLARATION_BYTES`] bytes:
///
/// | bytes | field |
/// |---|---|
/// | 0 | the endpoint address |
/// | 1 to 3 | reserved, zero |
/// | 4 to 7 | the data offset, counted from the first data page |
/// | 8 to 11 | the maximum length, at least 1 |
/// | 12 to 15 | reserved, zero |
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SlotDeclaration {
    endpoint: EndpointAddress,
    data_offset: u32,
    maximum_length: u32,
}

impl SlotDeclaration {
    /// A slot on `endpoint` whose transfers use `maximum_length` bytes from `data_offset` on.
    /// [`SlotDeclaration::decode`] is what checks it.
    #[must_use]
    pub const fn new(endpoint: EndpointAddress, data_offset: u32, maximum_length: u32) -> Self {
        Self {
            endpoint,
            data_offset,
            maximum_length,
        }
    }

    /// The slot's endpoint.
    #[must_use]
    pub const fn endpoint(self) -> EndpointAddress {
        self.endpoint
    }

    /// Where the slot's bytes start, counted from the first data page.
    #[must_use]
    pub const fn data_offset(self) -> u32 {
        self.data_offset
    }

    /// The most bytes one transfer on the slot moves.
    #[must_use]
    pub const fn maximum_length(self) -> u32 {
        self.maximum_length
    }

    /// The declaration's bytes.
    #[must_use]
    pub const fn encode(self) -> [u8; SLOT_DECLARATION_BYTES] {
        let offset = self.data_offset.to_le_bytes();
        let length = self.maximum_length.to_le_bytes();
        [
            self.endpoint.0,
            0,
            0,
            0,
            offset[0],
            offset[1],
            offset[2],
            offset[3],
            length[0],
            length[1],
            length[2],
            length[3],
            0,
            0,
            0,
            0,
        ]
    }

    /// **Read one slot declaration and check it against what the caller holds**, once, at setup.
    ///
    /// # Errors
    ///
    /// The checks run in this order, and the first that fails is the refusal:
    ///
    /// - [`SlotError::ReservedBytesSet`] when byte 1, 2, 3 or 12 to 15 is not zero.
    /// - [`SlotError::NotAnEndpoint`] when byte 0 names endpoint 0 or sets a bit of 6:4.
    /// - [`SlotError::EndpointNotHeld`] when the endpoint is not one of `holding`'s.
    /// - [`SlotError::ZeroLength`] when the maximum length is zero.
    /// - [`SlotError::OutsideData`] when the range runs past [`DATA_BYTES`], the sum taken without
    ///   wrapping.
    pub const fn decode(
        bytes: [u8; SLOT_DECLARATION_BYTES],
        holding: &Holding,
    ) -> Result<Self, SlotError> {
        // Bytes 1 to 3 are the first word's high bytes, and bytes 12 to 15 the last word.
        let first = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let last = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
        if first >> 8 != 0 || last != 0 {
            return Err(SlotError::ReservedBytesSet);
        }
        let Some(endpoint) = EndpointAddress::new(bytes[0]) else {
            return Err(SlotError::NotAnEndpoint { address: bytes[0] });
        };
        if !holding.endpoints.contains(endpoint) {
            return Err(SlotError::EndpointNotHeld { endpoint });
        }
        let data_offset = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        let maximum_length = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        if maximum_length == 0 {
            return Err(SlotError::ZeroLength);
        }
        if !range_fits(data_offset, maximum_length) {
            return Err(SlotError::OutsideData {
                data_offset,
                maximum_length,
            });
        }
        Ok(Self {
            endpoint,
            data_offset,
            maximum_length,
        })
    }
}

/// `true` when `length` bytes from `offset` lie inside the data pages, the sum taken in 64 bits so
/// it cannot wrap.
const fn range_fits(offset: u32, length: u32) -> bool {
    offset as u64 + length as u64 <= DATA_BYTES as u64
}

/// Why [`SlotDeclaration::decode`] refused a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SlotError {
    /// A reserved byte is not zero.
    ReservedBytesSet,
    /// Byte 0 is endpoint 0 or sets a reserved bit.
    #[non_exhaustive]
    NotAnEndpoint {
        /// The byte as declared.
        address: u8,
    },
    /// The endpoint is not a bulk or interrupt endpoint of the caller's interface.
    #[non_exhaustive]
    EndpointNotHeld {
        /// The endpoint declared.
        endpoint: EndpointAddress,
    },
    /// The maximum length is zero.
    ZeroLength,
    /// The range runs past the data pages.
    #[non_exhaustive]
    OutsideData {
        /// The data offset declared.
        data_offset: u32,
        /// The maximum length declared.
        maximum_length: u32,
    },
}

impl core::fmt::Display for SlotError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            SlotError::ReservedBytesSet => {
                formatter.write_str("a reserved byte of the slot declaration is not zero")
            }
            SlotError::NotAnEndpoint { address } => {
                write!(
                    formatter,
                    "{address:#04x} is not an endpoint a class driver may name"
                )
            }
            SlotError::EndpointNotHeld { endpoint } => write!(
                formatter,
                "endpoint {:#04x} is not one of the caller's",
                endpoint.get()
            ),
            SlotError::ZeroLength => formatter.write_str("the slot's maximum length is zero"),
            SlotError::OutsideData {
                data_offset,
                maximum_length,
            } => write!(
                formatter,
                "{maximum_length} bytes from offset {data_offset} run past the {DATA_BYTES} \
                 bytes of data pages"
            ),
        }
    }
}

impl core::error::Error for SlotError {}

/// **A request entry**: a slot index and the length to move.
///
/// Its [`ENTRY_BYTES`] bytes: the slot index (byte 0), three reserved zero bytes, and the length
/// (bytes 4 to 7). The length may be zero, which sends or asks for a zero-length packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TransferRequest {
    slot: u8,
    length: u32,
}

impl TransferRequest {
    /// A request on `slot` for `length` bytes, or `None` when `slot` is not below
    /// [`MAXIMUM_SLOTS`].
    #[must_use]
    pub const fn new(slot: u8, length: u32) -> Option<Self> {
        if slot as usize >= MAXIMUM_SLOTS {
            return None;
        }
        Some(Self { slot, length })
    }

    /// The slot index.
    #[must_use]
    pub const fn slot(self) -> u8 {
        self.slot
    }

    /// The length to move.
    #[must_use]
    pub const fn length(self) -> u32 {
        self.length
    }

    /// The entry's bytes.
    #[must_use]
    pub const fn encode(self) -> [u8; ENTRY_BYTES] {
        let length = self.length.to_le_bytes();
        [
            self.slot, 0, 0, 0, length[0], length[1], length[2], length[3],
        ]
    }

    /// **Read a request entry**, as the host server reads one it copied out of the ring. It checks
    /// the entry alone: the host server then checks the slot against the declared count, its
    /// state, and the length against its maximum.
    ///
    /// # Errors
    ///
    /// [`EntryError::ReservedBytesSet`] when byte 1, 2 or 3 is not zero, then
    /// [`EntryError::SlotOutOfRange`] when the slot index is not below [`MAXIMUM_SLOTS`].
    pub const fn decode(bytes: [u8; ENTRY_BYTES]) -> Result<Self, EntryError> {
        if bytes[1] | bytes[2] | bytes[3] != 0 {
            return Err(EntryError::ReservedBytesSet);
        }
        let length = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        match Self::new(bytes[0], length) {
            Some(request) => Ok(request),
            None => Err(EntryError::SlotOutOfRange { slot: bytes[0] }),
        }
    }
}

/// **How a transfer ended**: one byte from a closed set. A reader treats a value it does not know
/// as an error ([`Status::try_from`]); a new value is an additions change of [`VERSION`]. Zero is
/// no status, so a completion entry nobody wrote never reads as a success.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Status {
    /// The transfer ended normally. The bytes moved may be fewer than asked, a short transfer.
    Completed = 1,
    /// The device stalled the endpoint, which stays halted until the class driver clears it.
    Stalled = 2,
    /// The device sent more than the transfer could take.
    Babble = 3,
    /// The bus failed the transaction (a CRC, timeout or bit-stuffing error, for example).
    TransactionError = 4,
    /// The transfer did not finish in its time.
    Timeout = 5,
    /// The device is no longer attached.
    DeviceGone = 6,
    /// The host server cancelled the transfer, because an earlier one on the endpoint stalled.
    Cancelled = 7,
    /// The host server would not make the transfer: a request it refuses, or a control transfer
    /// outside the allow-list.
    Refused = 8,
}

impl TryFrom<u8> for Status {
    type Error = EntryError;

    fn try_from(value: u8) -> Result<Self, EntryError> {
        status(value)
    }
}

impl From<Status> for u8 {
    fn from(status: Status) -> u8 {
        status as u8
    }
}

/// The [`Status`] `value` spells, or [`EntryError::UnknownStatus`].
const fn status(value: u8) -> Result<Status, EntryError> {
    Ok(match value {
        1 => Status::Completed,
        2 => Status::Stalled,
        3 => Status::Babble,
        4 => Status::TransactionError,
        5 => Status::Timeout,
        6 => Status::DeviceGone,
        7 => Status::Cancelled,
        8 => Status::Refused,
        _ => return Err(EntryError::UnknownStatus { value }),
    })
}

/// **A completion entry**: the slot that finished, how, and the bytes it moved.
///
/// Its [`ENTRY_BYTES`] bytes: the slot index (byte 0), the [`Status`] (byte 1), two reserved zero
/// bytes, and the bytes moved (bytes 4 to 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Completion {
    slot: u8,
    status: Status,
    bytes_moved: u32,
}

impl Completion {
    /// A completion of `slot`, or `None` when `slot` is not below [`MAXIMUM_SLOTS`].
    #[must_use]
    pub const fn new(slot: u8, status: Status, bytes_moved: u32) -> Option<Self> {
        if slot as usize >= MAXIMUM_SLOTS {
            return None;
        }
        Some(Self {
            slot,
            status,
            bytes_moved,
        })
    }

    /// The slot index.
    #[must_use]
    pub const fn slot(self) -> u8 {
        self.slot
    }

    /// How the transfer ended.
    #[must_use]
    pub const fn status(self) -> Status {
        self.status
    }

    /// The bytes the transfer moved.
    #[must_use]
    pub const fn bytes_moved(self) -> u32 {
        self.bytes_moved
    }

    /// The entry's bytes.
    #[must_use]
    pub const fn encode(self) -> [u8; ENTRY_BYTES] {
        let moved = self.bytes_moved.to_le_bytes();
        [
            self.slot,
            self.status as u8,
            0,
            0,
            moved[0],
            moved[1],
            moved[2],
            moved[3],
        ]
    }

    /// **Read a completion entry**, as a class driver reads one out of the ring.
    ///
    /// # Errors
    ///
    /// In this order: [`EntryError::ReservedBytesSet`] when byte 2 or 3 is not zero,
    /// [`EntryError::UnknownStatus`] when byte 1 is not a [`Status`], and
    /// [`EntryError::SlotOutOfRange`] when the slot index is not below [`MAXIMUM_SLOTS`].
    pub const fn decode(bytes: [u8; ENTRY_BYTES]) -> Result<Self, EntryError> {
        if bytes[2] | bytes[3] != 0 {
            return Err(EntryError::ReservedBytesSet);
        }
        let status = match status(bytes[1]) {
            Ok(status) => status,
            Err(refused) => return Err(refused),
        };
        let moved = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        match Self::new(bytes[0], status, moved) {
            Some(completion) => Ok(completion),
            None => Err(EntryError::SlotOutOfRange { slot: bytes[0] }),
        }
    }
}

/// Why a ring entry or a status byte was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum EntryError {
    /// A reserved byte is not zero.
    ReservedBytesSet,
    /// The slot index is not below [`MAXIMUM_SLOTS`].
    #[non_exhaustive]
    SlotOutOfRange {
        /// The slot index as written.
        slot: u8,
    },
    /// The status byte is not one of [`Status`].
    #[non_exhaustive]
    UnknownStatus {
        /// The byte as written.
        value: u8,
    },
}

impl core::fmt::Display for EntryError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            EntryError::ReservedBytesSet => {
                formatter.write_str("a reserved byte of the entry is not zero")
            }
            EntryError::SlotOutOfRange { slot } => {
                write!(formatter, "slot {slot} is not below {MAXIMUM_SLOTS}")
            }
            EntryError::UnknownStatus { value } => {
                write!(formatter, "{value} is not a status of this interface")
            }
        }
    }
}

impl core::error::Error for EntryError {}

/// **An operation of the USB transfer interface**: the opcode in bits 63:56 of a call's first word.
/// A value this crate does not name survives [`From<u8>`], so a host server can refuse it as
/// unknown ([`Request::decode`]).
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Operation(u8);

impl From<u8> for Operation {
    fn from(opcode: u8) -> Self {
        Self(opcode)
    }
}

impl From<Operation> for u8 {
    fn from(operation: Operation) -> u8 {
        operation.0
    }
}

impl Operation {
    /// **Declare the slots**: the slot count (1 to [`MAXIMUM_SLOTS`]) in bits 7:0 of the first
    /// word, the second word 0, and the table at [`SLOT_TABLE_OFFSET_BYTES`]. Reply 0, or the word
    /// of [`Code::InvalidInput`] for a slot [`SlotDeclaration::decode`] refuses, or of
    /// [`Code::BadState`] after a setup that succeeded. A host server takes one setup in the life
    /// of a window, and serves [`Operation::DOORBELL`] only after it.
    pub const SET_UP: Self = Self(1);
    /// **Requests wait in the request ring.** Both words carry nothing else. Reply 0, or the word
    /// of [`Code::InvalidInput`] for an index or entry the host server refuses, or of
    /// [`Code::BadState`] before setup.
    pub const DOORBELL: Self = Self(2);
    /// **One control transfer on endpoint 0**: the data stage's offset in the data pages in bits
    /// 31:0 of the first word, and the eight-byte setup packet in the second word
    /// ([`SetupPacket::from_word`]). Reply a [`ControlReply`] word; [`Status::Refused`] for a
    /// transfer [`ControlTransfer::admit`] refuses.
    pub const CONTROL: Self = Self(3);
    /// **Clear a halted endpoint**: its address in bits 7:0 of the first word, the second word 0.
    /// The host server resets the endpoint on the controller and sends
    /// `CLEAR_FEATURE(ENDPOINT_HALT)`. Reply a [`ControlReply`] word with no bytes moved;
    /// [`Status::Refused`] for an endpoint the caller does not hold.
    pub const CLEAR_HALT: Self = Self(4);
    /// **Select an alternate setting** of the caller's interface: the setting in bits 7:0 of the
    /// first word, the second word 0. Served only before [`Operation::SET_UP`], because the slots
    /// name the endpoints of the setting in force when they are checked: after setup the reply is
    /// the word of [`Code::BadState`]. Otherwise a [`ControlReply`] word with no bytes moved.
    pub const SET_ALTERNATE_SETTING: Self = Self(5);
}

/// The operation's bits of a first word.
const OPERATION_BITS: u64 = 0xff << crate::OPERATION_SHIFT;

/// The first word of a call: `operation` in bits 63:56 and `low` below them.
const fn first_word(operation: Operation, low: u64) -> u64 {
    ((operation.0 as u64) << crate::OPERATION_SHIFT) | low
}

/// The first word of [`Operation::SET_UP`] for `slot_count` slots, or `None` outside 1 to
/// [`MAXIMUM_SLOTS`].
#[must_use]
pub const fn set_up(slot_count: usize) -> Option<u64> {
    if slot_count < 1 || slot_count > MAXIMUM_SLOTS {
        return None;
    }
    Some(first_word(Operation::SET_UP, slot_count as u64))
}

/// The first word of [`Operation::DOORBELL`].
#[must_use]
pub const fn doorbell() -> u64 {
    first_word(Operation::DOORBELL, 0)
}

/// The two words of [`Operation::CONTROL`]: a data stage at `data_offset` in the data pages, and
/// `setup`.
#[must_use]
pub const fn control(data_offset: u32, setup: SetupPacket) -> (u64, u64) {
    (
        first_word(Operation::CONTROL, data_offset as u64),
        setup.to_word(),
    )
}

/// The first word of [`Operation::CLEAR_HALT`] for `endpoint`.
#[must_use]
pub const fn clear_halt(endpoint: EndpointAddress) -> u64 {
    first_word(Operation::CLEAR_HALT, endpoint.0 as u64)
}

/// The first word of [`Operation::SET_ALTERNATE_SETTING`] for `alternate_setting`.
#[must_use]
pub const fn set_alternate_setting(alternate_setting: u8) -> u64 {
    first_word(Operation::SET_ALTERNATE_SETTING, alternate_setting as u64)
}

/// **A call a host server accepts**: an operation this interface defines, with nothing set where
/// it carries nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Request {
    /// [`Operation::SET_UP`] for this many slots, 1 to [`MAXIMUM_SLOTS`].
    #[non_exhaustive]
    SetUp {
        /// The slot count.
        slot_count: u8,
    },
    /// [`Operation::DOORBELL`].
    Doorbell,
    /// [`Operation::CONTROL`]. The setup packet is not yet checked against the allow-list:
    /// [`ControlTransfer::admit`] does that.
    #[non_exhaustive]
    Control {
        /// The data stage's offset in the data pages.
        data_offset: u32,
        /// The setup packet.
        setup: SetupPacket,
    },
    /// [`Operation::CLEAR_HALT`]. The endpoint is not yet checked against the caller's holding.
    #[non_exhaustive]
    ClearHalt {
        /// The endpoint.
        endpoint: EndpointAddress,
    },
    /// [`Operation::SET_ALTERNATE_SETTING`].
    #[non_exhaustive]
    SetAlternateSetting {
        /// The alternate setting, `bAlternateSetting`.
        alternate_setting: u8,
    },
}

impl Request {
    /// **Read a call's two words, refusing one a host server does not serve.** Refusing a set
    /// reserved bit, rather than ignoring it, leaves the bit free for a later version.
    ///
    /// # Errors
    ///
    /// In this order:
    ///
    /// - [`DecodeError::UnknownOperation`] when the operation is not 1 to 5.
    /// - [`DecodeError::ReservedBitsSet`] when a bit the operation does not define is set: bits
    ///   55:8 of the first word for every operation but [`Operation::CONTROL`], bits 55:32 for it,
    ///   bits 7:0 too for [`Operation::DOORBELL`], and the second word for every operation but
    ///   [`Operation::CONTROL`].
    /// - [`DecodeError::SlotCountOutOfRange`] when a setup's count is 0 or past
    ///   [`MAXIMUM_SLOTS`].
    /// - [`DecodeError::NotAnEndpoint`] when a clear-halt names endpoint 0 or a reserved bit.
    pub const fn decode(first_word: u64, second_word: u64) -> Result<Self, DecodeError> {
        let operation = Operation((first_word >> crate::OPERATION_SHIFT) as u8);
        let defined_low: u64 = match operation.0 {
            1 | 4 | 5 => 0xff,
            2 => 0,
            3 => 0xffff_ffff,
            _ => return Err(DecodeError::UnknownOperation { operation }),
        };
        let reserved_first = first_word & !OPERATION_BITS & !defined_low;
        let reserved_second = if operation.0 == Operation::CONTROL.0 {
            0
        } else {
            second_word
        };
        if reserved_first != 0 || reserved_second != 0 {
            return Err(DecodeError::ReservedBitsSet {
                first_word: reserved_first,
                second_word: reserved_second,
            });
        }
        let low = first_word & defined_low;
        Ok(match operation.0 {
            1 => {
                if low < 1 || low > MAXIMUM_SLOTS as u64 {
                    return Err(DecodeError::SlotCountOutOfRange { count: low as u8 });
                }
                Request::SetUp {
                    slot_count: low as u8,
                }
            }
            2 => Request::Doorbell,
            3 => Request::Control {
                data_offset: low as u32,
                setup: SetupPacket::from_word(second_word),
            },
            4 => match EndpointAddress::new(low as u8) {
                Some(endpoint) => Request::ClearHalt { endpoint },
                None => {
                    return Err(DecodeError::NotAnEndpoint { address: low as u8 });
                }
            },
            _ => Request::SetAlternateSetting {
                alternate_setting: low as u8,
            },
        })
    }
}

/// Why [`Request::decode`] refused a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DecodeError {
    /// The operation is not one this interface defines.
    #[non_exhaustive]
    UnknownOperation {
        /// The operation the first word carries.
        operation: Operation,
    },
    /// A bit the operation does not define is set.
    #[non_exhaustive]
    ReservedBitsSet {
        /// The set bits of the first word the operation leaves undefined.
        first_word: u64,
        /// The set bits of the second word the operation leaves undefined.
        second_word: u64,
    },
    /// A setup's slot count is 0 or past [`MAXIMUM_SLOTS`].
    #[non_exhaustive]
    SlotCountOutOfRange {
        /// The count as sent.
        count: u8,
    },
    /// A clear-halt names endpoint 0 or sets a reserved bit.
    #[non_exhaustive]
    NotAnEndpoint {
        /// The address as sent.
        address: u8,
    },
}

impl DecodeError {
    /// **The [`Code`] a host server answers a refused call with**: [`Code::UnknownOperation`] for
    /// an operation this interface does not define, and [`Code::InvalidInput`] for every other
    /// refusal.
    #[must_use]
    pub const fn code(self) -> Code {
        match self {
            DecodeError::UnknownOperation { .. } => Code::UnknownOperation,
            DecodeError::ReservedBitsSet { .. }
            | DecodeError::SlotCountOutOfRange { .. }
            | DecodeError::NotAnEndpoint { .. } => Code::InvalidInput,
        }
    }
}

impl core::fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            DecodeError::UnknownOperation { operation } => write!(
                formatter,
                "operation {} is not an operation of the USB transfer interface",
                operation.0
            ),
            DecodeError::ReservedBitsSet {
                first_word,
                second_word,
            } => write!(
                formatter,
                "the call sets bits its operation does not define: {first_word:#x} in the first \
                 word and {second_word:#x} in the second"
            ),
            DecodeError::SlotCountOutOfRange { count } => {
                write!(
                    formatter,
                    "slot count {count} is outside 1..={MAXIMUM_SLOTS}"
                )
            }
            DecodeError::NotAnEndpoint { address } => {
                write!(
                    formatter,
                    "{address:#04x} is not an endpoint a class driver may name"
                )
            }
        }
    }
}

impl core::error::Error for DecodeError {}

/// **A USB setup packet**, the eight bytes that open a control transfer (USB 2.0 section 9.3), in
/// its wire order: `bmRequestType`, `bRequest`, then `wValue`, `wIndex` and `wLength`, each
/// little-endian.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SetupPacket {
    request_type: u8,
    request: u8,
    value: u16,
    index: u16,
    length: u16,
}

impl SetupPacket {
    /// A setup packet of the five fields.
    #[must_use]
    pub const fn new(request_type: u8, request: u8, value: u16, index: u16, length: u16) -> Self {
        Self {
            request_type,
            request,
            value,
            index,
            length,
        }
    }

    /// The packet from a call's second word, its eight bytes in little-endian order, so byte 0 is
    /// `bmRequestType`.
    #[must_use]
    pub const fn from_word(word: u64) -> Self {
        let bytes = word.to_le_bytes();
        Self {
            request_type: bytes[0],
            request: bytes[1],
            value: u16::from_le_bytes([bytes[2], bytes[3]]),
            index: u16::from_le_bytes([bytes[4], bytes[5]]),
            length: u16::from_le_bytes([bytes[6], bytes[7]]),
        }
    }

    /// The packet as a call's second word: [`SetupPacket::from_word`]'s inverse.
    #[must_use]
    pub const fn to_word(self) -> u64 {
        let value = self.value.to_le_bytes();
        let index = self.index.to_le_bytes();
        let length = self.length.to_le_bytes();
        u64::from_le_bytes([
            self.request_type,
            self.request,
            value[0],
            value[1],
            index[0],
            index[1],
            length[0],
            length[1],
        ])
    }

    /// `bmRequestType`.
    #[must_use]
    pub const fn request_type(self) -> u8 {
        self.request_type
    }

    /// `bRequest`.
    #[must_use]
    pub const fn request(self) -> u8 {
        self.request
    }

    /// `wValue`.
    #[must_use]
    pub const fn value(self) -> u16 {
        self.value
    }

    /// `wIndex`.
    #[must_use]
    pub const fn index(self) -> u16 {
        self.index
    }

    /// `wLength`, the data stage's length.
    #[must_use]
    pub const fn length(self) -> u16 {
        self.length
    }
}

/// Which way a control transfer's data stage moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Host to device.
    Out,
    /// Device to host.
    In,
}

/// `bRequest` of `GET_STATUS` (USB 2.0 table 9-4).
const GET_STATUS: u8 = 0;
/// `bRequest` of `GET_DESCRIPTOR`.
const GET_DESCRIPTOR: u8 = 6;

/// **A control transfer the host server makes for a class driver**: the setup packet as read once,
/// the direction taken once from `bmRequestType`, and where the data stage lies.
///
/// The host server uses [`ControlTransfer::direction`] for the setup packet, the data stage and the
/// bounds check alike, so the three can never disagree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ControlTransfer {
    setup: SetupPacket,
    direction: Direction,
    data_offset: u32,
}

impl ControlTransfer {
    /// **Check one control transfer against the allow-list and the window.**
    ///
    /// Allowed, and nothing else:
    ///
    /// - a class request whose recipient is the caller's interface (`wIndex` its number) or one of
    ///   its endpoints (`wIndex` the endpoint's address);
    /// - a standard `GET_DESCRIPTOR`, device to host, to the device or to the caller's interface;
    /// - a standard `GET_STATUS`, device to host, with `wValue` 0 and `wLength` 2, to the caller's
    ///   interface or one of its endpoints;
    /// - a vendor request to any recipient, only when the caller holds every interface of the
    ///   device, because the device alone decides what a vendor request does.
    ///
    /// A class request to the device or to the "other" recipient is never allowed, nor is any
    /// other standard request: clearing a halt and selecting an alternate setting are host-server
    /// operations of their own. The data stage, `wLength` bytes from `data_offset`, must lie inside
    /// the data pages, the sum taken without wrapping.
    ///
    /// # Errors
    ///
    /// A [`ControlRefusal`] naming the first rule the transfer breaks. The host server answers it
    /// with [`Status::Refused`].
    pub const fn admit(
        setup: SetupPacket,
        data_offset: u32,
        holding: &Holding,
    ) -> Result<Self, ControlRefusal> {
        let request_type = setup.request_type;
        let direction = if request_type & 0x80 != 0 {
            Direction::In
        } else {
            Direction::Out
        };
        let recipient = request_type & 0x1f;
        let index = setup.index;
        let own_interface = index == holding.interface_number as u16;
        let own_endpoint = index <= 0xff
            && match EndpointAddress::new(index as u8) {
                Some(endpoint) => holding.endpoints.contains(endpoint),
                None => false,
            };
        let allowed = match (request_type >> 5) & 0b11 {
            // Standard.
            0 => match (setup.request, recipient) {
                (GET_DESCRIPTOR, 0) => matches!(direction, Direction::In),
                (GET_DESCRIPTOR, 1) => matches!(direction, Direction::In) && own_interface,
                (GET_STATUS, 1 | 2) => {
                    matches!(direction, Direction::In)
                        && setup.value == 0
                        && setup.length == 2
                        && if recipient == 1 {
                            own_interface
                        } else {
                            own_endpoint
                        }
                }
                _ => return Err(ControlRefusal::StandardRequest),
            },
            // Class.
            1 => match recipient {
                1 => own_interface,
                2 => own_endpoint,
                _ => return Err(ControlRefusal::ClassRecipient),
            },
            // Vendor.
            2 => {
                if !holding.every_interface {
                    return Err(ControlRefusal::VendorRequest);
                }
                recipient <= 3
            }
            _ => return Err(ControlRefusal::ReservedType),
        };
        if !allowed {
            return Err(ControlRefusal::NotTheCallers);
        }
        if !range_fits(data_offset, setup.length as u32) {
            return Err(ControlRefusal::OutsideData);
        }
        Ok(Self {
            setup,
            direction,
            data_offset,
        })
    }

    /// The setup packet, as read once.
    #[must_use]
    pub const fn setup(self) -> SetupPacket {
        self.setup
    }

    /// The data stage's direction, from bit 7 of `bmRequestType`.
    #[must_use]
    pub const fn direction(self) -> Direction {
        self.direction
    }

    /// Where the data stage starts in the data pages; it runs `setup().length()` bytes.
    #[must_use]
    pub const fn data_offset(self) -> u32 {
        self.data_offset
    }
}

/// Why [`ControlTransfer::admit`] refused a control transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ControlRefusal {
    /// A standard request other than `GET_DESCRIPTOR` and `GET_STATUS`, or one of those to a
    /// recipient the allow-list does not name.
    StandardRequest,
    /// A class request to the device, to "other", or to a reserved recipient.
    ClassRecipient,
    /// A vendor request from a caller that does not hold every interface of the device.
    VendorRequest,
    /// The reserved request type, 3.
    ReservedType,
    /// The request names an interface or endpoint that is not the caller's, or breaks the form
    /// the allow-list gives it (the direction, `wValue` or `wLength` of a standard request, or a
    /// reserved recipient of a vendor request).
    NotTheCallers,
    /// The data stage runs past the data pages.
    OutsideData,
}

impl core::fmt::Display for ControlRefusal {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            ControlRefusal::StandardRequest => "the standard request is not on the allow-list",
            ControlRefusal::ClassRecipient => {
                "a class request goes only to the caller's interface or endpoints"
            }
            ControlRefusal::VendorRequest => "a vendor request needs every interface of the device",
            ControlRefusal::ReservedType => "request type 3 is reserved",
            ControlRefusal::NotTheCallers => {
                "the request names what the caller does not hold, or breaks its allowed form"
            }
            ControlRefusal::OutsideData => "the data stage runs past the data pages",
        })
    }
}

impl core::error::Error for ControlRefusal {}

/// **The reply to a USB call** ([`Operation::CONTROL`], [`Operation::CLEAR_HALT`],
/// [`Operation::SET_ALTERNATE_SETTING`]): the [`Status`] in bits 7:0 and the bytes moved in bits
/// 47:32, every other bit zero. A refusal of the call's words is instead the word of a
/// [`Code`], which is negative, so bit 63 tells the two apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ControlReply {
    status: Status,
    bytes_moved: u16,
}

/// The bits of a reply word [`ControlReply`] defines.
const REPLY_BITS: u64 = 0x0000_ffff_0000_00ff;

impl ControlReply {
    /// A reply of `status` with `bytes_moved` bytes.
    #[must_use]
    pub const fn new(status: Status, bytes_moved: u16) -> Self {
        Self {
            status,
            bytes_moved,
        }
    }

    /// How the call ended.
    #[must_use]
    pub const fn status(self) -> Status {
        self.status
    }

    /// The bytes the data stage moved.
    #[must_use]
    pub const fn bytes_moved(self) -> u16 {
        self.bytes_moved
    }

    /// The reply word.
    #[must_use]
    pub const fn word(self) -> u64 {
        self.status as u64 | (self.bytes_moved as u64) << 32
    }

    /// **Read a reply word.**
    ///
    /// # Errors
    ///
    /// [`ReplyError::Refused`] with the word when bit 63 is set (a [`Code`] the host server
    /// answered the call's words with), then [`ReplyError::ReservedBitsSet`] for a bit
    /// [`ControlReply`] does not define, then [`ReplyError::UnknownStatus`].
    pub const fn decode(word: u64) -> Result<Self, ReplyError> {
        if word >> 63 != 0 {
            return Err(ReplyError::Refused { word: word as i64 });
        }
        if word & !REPLY_BITS != 0 {
            return Err(ReplyError::ReservedBitsSet {
                bits: word & !REPLY_BITS,
            });
        }
        match status(word as u8) {
            Ok(status) => Ok(Self {
                status,
                bytes_moved: (word >> 32) as u16,
            }),
            Err(_) => Err(ReplyError::UnknownStatus { value: word as u8 }),
        }
    }
}

/// Why [`ControlReply::decode`] did not read a reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ReplyError {
    /// The host server refused the call's words; the word is a [`Code`]'s
    /// ([`crate::service_error::Code::from_word`] reads it).
    #[non_exhaustive]
    Refused {
        /// The reply word.
        word: i64,
    },
    /// A bit the reply does not define is set.
    #[non_exhaustive]
    ReservedBitsSet {
        /// The set bits.
        bits: u64,
    },
    /// Bits 7:0 are not a [`Status`].
    #[non_exhaustive]
    UnknownStatus {
        /// The byte as written.
        value: u8,
    },
}

impl core::fmt::Display for ReplyError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ReplyError::Refused { word } => {
                write!(formatter, "the host server refused the call ({word})")
            }
            ReplyError::ReservedBitsSet { bits } => {
                write!(
                    formatter,
                    "the reply sets bits it does not define: {bits:#x}"
                )
            }
            ReplyError::UnknownStatus { value } => {
                write!(formatter, "{value} is not a status of this interface")
            }
        }
    }
}

impl core::error::Error for ReplyError {}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(kani)]
mod verification;
