# The shape: slots declared at setup

The class driver declares its transfers once, at setup, as up to [`MAXIMUM_SLOTS`] slots. A slot
fixes an endpoint of the caller's own interface (bulk or interrupt), a range in the window's
data pages and a maximum length ([`SlotDeclaration`]). The host server checks each slot once,
then a request names only a slot index and a length ([`TransferRequest`]). Per request the host
server checks that the index is below the declared count, that the slot is idle and that the
length is within the slot's maximum. The slot index is the tag a completion carries back.

A slot is idle, in flight, or done: done from the moment the host server writes its completion
until the class driver's completion consumer index passes that completion. Only an idle slot
takes a request, so no more than [`MAXIMUM_SLOTS`] completions are ever unread and the
completion ring, of [`RING_ENTRIES`], cannot overflow.

This is FreeBSD's shape (`usbd_transfer_setup` takes a `struct usb_config` table that fixes
each transfer's endpoint, direction and buffer size, and a driver starts nothing outside the
table), with queued requests in place of FreeBSD's callbacks, as Fuchsia's
`fuchsia.hardware.usb.endpoint` and Genode's interface session queue them across a process
boundary, each with a cap of 64.

# The window

[`WINDOW_PAGES`] pages: one control page, then [`DATA_PAGES`] data pages. The host server fixes
the window's size when it grants it, and never points a transfer at the control page. Every
offset a slot or a control transfer names counts from the first data page. Every number in the
window is little-endian.

| control page bytes | contents | written by |
|---|---|---|
| 0 to 3 | request producer index | class driver |
| 4 to 7 | request consumer index | host server |
| 8 to 11 | completion producer index | host server |
| 12 to 15 | completion consumer index | class driver |
| 16 to 63 | reserved, zero | |
| 64 to 575 | the request ring: [`RING_ENTRIES`] [`TransferRequest`]s of [`ENTRY_BYTES`] | class driver |
| 576 to 1087 | the completion ring: [`RING_ENTRIES`] [`Completion`]s of [`ENTRY_BYTES`] | host server |
| 1088 to 4095 | reserved, zero | |

The indices run free and wrap at 2^32; entry `i` of a ring sits at position `i % RING_ENTRIES`
([`request_entry_offset_bytes`], [`completion_entry_offset_bytes`]). A producer writes an entry,
then its index with release ordering; a consumer reads the index with acquire ordering, then
the entry. The host server reads each index and entry once, into its own memory, before it
checks it, and [`outstanding`] refuses a producer more than [`RING_ENTRIES`] ahead of its
consumer.

At setup the class driver writes its slot table at the start of the data pages
([`SLOT_TABLE_OFFSET_BYTES`]): [`SlotDeclaration`]s of [`SLOT_DECLARATION_BYTES`], one per
slot. The host server reads the table once, during [`Operation::SET_UP`], and the bytes are the
class driver's again when the call returns.

# The calls

Every call sends two words and blocks for a reply word. The first word carries the
[`Operation`] in bits 63:56 ([`crate::OPERATION_SHIFT`]); [`Request::decode`] reads both words
and refuses a bit an operation does not define. A refused call answers the word of a
[`Code`] ([`DecodeError::code`]).

- [`Operation::SET_UP`] declares the slots, once.
- [`Operation::DOORBELL`] says requests wait in the request ring. Completions come back in the
  completion ring, and a notification the host server signals says they wait.
- [`Operation::CONTROL`] makes one control transfer on endpoint 0, synchronously, if
  [`ControlTransfer::admit`] allows it.
- [`Operation::CLEAR_HALT`] clears a halted endpoint of the caller's: the host server resets the
  endpoint on the controller and sends `CLEAR_FEATURE(ENDPOINT_HALT)` to the device.
- [`Operation::SET_ALTERNATE_SETTING`] selects an alternate setting of the caller's interface:
  the host server reconfigures the controller's endpoints first, then sends `SET_INTERFACE`.

The three Universal Serial Bus (USB) calls answer a [`ControlReply`] word: a [`Status`] and the
bytes moved.

# A stall

A stall completes the stalled slot with [`Status::Stalled`], and the host server completes every
other slot still queued on that endpoint with [`Status::Canceled`]. A request that names the
endpoint before the class driver clears the halt completes with [`Status::Canceled`] too. The
driver clears the halt ([`Operation::CLEAR_HALT`]) and submits again. This keeps a status read
queued behind a stalled data stage from reaching an endpoint the device still holds halted, the
bulk-only transport's section 6.7.2. OpenBSD keeps its pipe's queue running after a stall; this
interface stops it.
