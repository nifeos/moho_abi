//! The socket contract wire format, shared by a network stack and its clients. Each socket is its
//! own capability: a process holds a front door that can
//! only make sockets, and one capability per open socket. Opening and `LISTEN` are `CALL`s on the
//! front door answered with the socket's capability; every other operation is a `CALL` on the
//! socket, with an opcode, one argument and one reply word. The stack names a socket only by its
//! kernel-stamped [`SOCKET_BADGE_BIT`], so a closed socket's copies reach nothing. A port claim is
//! granted at spawn ([`listen_grant`], [`udp_bind_grant`]), never assumed.
//!
//! # Vocabulary
//!
//! The contract assumes a small capability kernel. A *capability* is an unforgeable handle to one
//! object, and holding it is the right to use it. A *`CALL`* is the one synchronous request on a
//! capability: an opcode, one argument word, and a reply of one or two words (and sometimes a new
//! capability). A *badge* is a number the kernel stamps on every request that arrived through a
//! capability, so the receiver learns which object was meant without trusting the caller. The
//! *shared frame* is one page of memory a socket's holder and the stack both map, carrying the
//! destination and the payload (see [`PAYLOAD_OFFSET_BYTES`]); `SEND_CAPABILITY` delegates it. The
//! crate root defines the system calls and rights themselves.
//!
//! # BUGS
//!
//! - A grant is the stack's, shared by every holder of its front door; a per-client grant would
//!   ride on a badged front door, which nothing builds yet.
//! - A listener's backlog is one connection: a second arriving before `ACCEPT` is refused by the
//!   Transmission Control Protocol (TCP).
//! - A wait that a bound ends answers as a refusal does: `CONNECT` replies `ConnectOutcome::REFUSED`
//!   and `RECEIVE` and `ACCEPT` reply `REPLY_ERROR`. On the wire, a client cannot tell an expired
//!   bound from a refusal. It can only compare the time it waited with the bound it asked for.
//! - A client that does not ask [`Operation::VERSION_QUERY`] is not compared with its stack's
//!   versions. Built against another breaking version, it is caught only where
//!   [`Operation::decode`] refuses its request.

use crate::OPERATION_SHIFT;

// Operations. The opcode is the top byte of the request word; the low 56 bits are reserved.

/// The protocol's version, 2.1: the breaking part in bits 31 to 16 and the additions part in bits
/// 15 to 0. 2.1 adds the wait bound that `RECEIVE`, `CONNECT` and `ACCEPT` read from their
/// argument word ([`wait_bound`]); a 2.0 stack refuses a nonzero bound. It covers every
/// number a second party compiles in: [`OPERATION_SHIFT`] and each [`Operation`]'s opcode, which
/// operations read their argument word and how ([`MAXIMUM_PAYLOAD_BYTES`], the port's 16 bits,
/// the wait bound's 32 bits),
/// the reply words ([`REPLY_OK`], [`REPLY_ERROR`], [`ConnectOutcome`], [`PortClaim`]) and the
/// layout of [`peer_word`], [`SOCKET_BADGE_BIT`], the grant word ([`listen_grant`],
/// [`udp_bind_grant`]), [`stack_slots`], the shared frame's offsets and [`FRAME_BYTES`], and the
/// [`lease`] report's words. `VERSION` rides in no message, only in the pair a program declares.
pub const VERSION: u32 = 2 << 16 | 1;

/// This interface's identity in a program's `INTERFACES` note: 19, naming the socket protocol and
/// its shared frame. The number is this interface's for good: no other interface takes it, and a
/// format change is a new version, never a new number. The project that links these crates keeps the table of numbers and holds it to that rule. A
/// program declares the pair of this id and [`VERSION`].
pub const INTERFACE_ID: u64 = 19;

/// **An operation of the socket protocol**: the opcode in the top byte of a request's first word,
/// built by [`request`]. A value this module does not name survives [`operation`], and
/// [`Operation::decode`] refuses it as [`DecodeError::UnknownOperation`].
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Operation(u8);

impl Operation {
    /// **Which versions of this contract does the stack serve?** A `CALL` on the front door or on
    /// a socket's capability, with the argument word 0. Replies the
    /// [`ServedVersions`](crate::served_versions::ServedVersions) word, which is never
    /// [`REPLY_ERROR`]: a stack older than 2.0 answers that instead.
    pub const VERSION_QUERY: Self = Self(0);
    /// `SEND_CAPABILITY` on a socket's capability: delegate that socket's shared frame. Not a
    /// `CALL`: it has no argument word, and a `CALL` with this opcode is answered [`REPLY_ERROR`].
    pub const ATTACH_SHARED_PAGE: Self = Self(1);
    /// `CALL` on the front door: create a User Datagram Protocol (UDP) socket and bind an
    /// ephemeral local port. The argument word is reserved: pass 0. Answered [`REPLY_OK`] with the
    /// socket's capability.
    pub const OPEN_UDP: Self = Self(2);
    /// `CALL` on the front door: create a Transmission Control Protocol (TCP) socket. The argument
    /// word is reserved: pass 0. Answered [`REPLY_OK`] with the socket's capability.
    pub const OPEN_TCP: Self = Self(3);
    /// `CALL(udp socket, request(Operation::SEND_TO), length)`: UDP send. The argument word is the
    /// payload length in bytes, at most [`MAXIMUM_PAYLOAD_BYTES`]; a larger one is answered
    /// [`REPLY_ERROR`]. The destination is in the frame header and the payload at
    /// [`PAYLOAD_OFFSET_BYTES`]. The frame's [`PAYLOAD_LENGTH_OFFSET_BYTES`] is not read. Replies
    /// [`REPLY_OK`], or [`REPLY_ERROR`].
    #[doc(alias = "sendto")]
    pub const SEND_TO: Self = Self(4);
    /// `CALL(socket, request(Operation::RECEIVE), wait_bound(milliseconds))`: block until a
    /// datagram or segment arrives, and write it to the frame. The argument word is a wait bound
    /// ([`wait_bound`]): the stack gives up at the smaller of it and its own bound, and 0 asks for
    /// its own bound alone. A wait the bound ends answers as one the stack's own bound ends:
    /// [`REPLY_ERROR`]. Replies the payload
    /// length in bytes, which is also written at [`PAYLOAD_LENGTH_OFFSET_BYTES`]; 0 means the
    /// stream has closed, and [`REPLY_ERROR`] a failure. A UDP reply also writes the sender's
    /// address and port at [`DESTINATION_IPV4_ADDRESS_OFFSET_BYTES`] and
    /// [`DESTINATION_PORT_OFFSET_BYTES`].
    pub const RECEIVE: Self = Self(5);
    /// `CALL(tcp socket, request(Operation::CONNECT), wait_bound(milliseconds))`: connect to the
    /// destination in the frame header. The argument word is a wait bound ([`wait_bound`]): the
    /// stack gives up at the smaller of it and its own bound, and 0 asks for its own bound alone.
    /// A wait the bound ends answers as one the stack's own bound ends:
    /// [`ConnectOutcome::REFUSED`]. Replies a [`ConnectOutcome`], or
    /// [`REPLY_ERROR`].
    pub const CONNECT: Self = Self(6);
    /// `CALL(tcp socket, request(Operation::SEND), length)`: TCP send. The argument word is the
    /// payload length in bytes, at most [`MAXIMUM_PAYLOAD_BYTES`]; a larger one is answered
    /// [`REPLY_ERROR`]. The payload is at [`PAYLOAD_OFFSET_BYTES`]. The frame's
    /// [`PAYLOAD_LENGTH_OFFSET_BYTES`] is not read. Replies the count of bytes the stack accepted,
    /// which may be fewer than `length` when its buffer is short: send the rest.
    ///
    /// ```
    /// use moho_abi::socket::{
    ///     MAXIMUM_PAYLOAD_BYTES, Operation, PAYLOAD_LENGTH_OFFSET_BYTES, PAYLOAD_OFFSET_BYTES, request,
    /// };
    ///
    /// // A client's side of a send: the payload goes in the frame, and the length goes in the
    /// // argument word of the `CALL`. It never writes `PAYLOAD_LENGTH_OFFSET_BYTES`.
    /// let mut frame = [0u8; 4096];
    /// let payload = b"hello out!";
    /// let at = PAYLOAD_OFFSET_BYTES as usize;
    /// frame[at..at + payload.len()].copy_from_slice(payload);
    /// let (word, argument) = (request(Operation::SEND), payload.len() as u64);
    ///
    /// // The stack's side: the operation, then the length, checked against `MAXIMUM_PAYLOAD_BYTES`.
    /// assert_eq!(Operation::decode(word, argument), Ok(Operation::SEND));
    /// assert!(argument <= MAXIMUM_PAYLOAD_BYTES as u64);
    /// let sent = &frame[at..at + argument as usize];
    /// assert_eq!(sent, payload);
    /// // Nothing was written at `PAYLOAD_LENGTH_OFFSET_BYTES`.
    /// assert_eq!(frame[PAYLOAD_LENGTH_OFFSET_BYTES as usize..PAYLOAD_LENGTH_OFFSET_BYTES as usize + 2], [0, 0]);
    /// ```
    pub const SEND: Self = Self(7);
    /// `CALL(socket, request(Operation::CLOSE), 0)`: close the socket and drop its frame mapping.
    /// The argument word is reserved: pass 0. Replies [`REPLY_OK`].
    pub const CLOSE: Self = Self(8);
    /// `CALL(front door, request(Operation::LISTEN), port)`: start listening on `port`, which
    /// fills the argument word's low 16 bits; the rest are reserved. Replies a [`PortClaim`], and
    /// a granted one carries the listener's capability.
    pub const LISTEN: Self = Self(9);
    /// `CALL(listener, request(Operation::ACCEPT), wait_bound(milliseconds))`: block until a
    /// connection arrives on this listener, then answer [`REPLY_OK`] carrying the connection's
    /// capability, or [`REPLY_ERROR`]. The listener keeps listening, and the connection wants a
    /// frame attached before it carries bytes. The argument word is a wait bound ([`wait_bound`]):
    /// the stack gives up at the smaller of it and its own bound, and 0 asks for its own bound
    /// alone. A wait the bound ends answers as one the stack's own bound ends: [`REPLY_ERROR`].
    /// The reply's second word is the peer that
    /// connected, packed by [`peer_word`] and read back by [`Peer::decode`]: the Internet Protocol
    /// version 4 (IPv4) address in bits 47 to 16 and the port in bits 15 to 0. The word is the
    /// IPv4 answer only, and a peer of another family would need its own route.
    ///
    /// ```
    /// use moho_abi::socket::{Peer, peer_word};
    ///
    /// // The second reply word of an ACCEPT from 10.0.2.2, port 50161.
    /// assert_eq!(peer_word([10, 0, 2, 2], 50161), 0x0a00_0202_c3f1);
    /// let peer = Peer::decode(0x0a00_0202_c3f1).unwrap();
    /// assert_eq!((peer.octets(), peer.port()), ([10, 0, 2, 2], 50161));
    /// ```
    pub const ACCEPT: Self = Self(10);
    /// `CALL(front door, request(Operation::BIND_UDP), port)`: create a UDP socket bound to the
    /// fixed `port`, subject to the stack's [`udp_bind_grant`]. The port fills the argument word's
    /// low 16 bits; the rest are reserved. Replies a [`PortClaim`], and a granted one carries the
    /// socket's capability.
    pub const BIND_UDP: Self = Self(11);

    /// The operation of a `CALL`, read from its two words: refusing an opcode this contract does
    /// not define, then a request word that sets any reserved bit, then an argument word that sets
    /// a bit its operation reserves. A [`SEND_TO`](Self::SEND_TO) or [`SEND`](Self::SEND) takes
    /// any argument here, and the stack answers a length past [`MAXIMUM_PAYLOAD_BYTES`] with
    /// [`REPLY_ERROR`]. An [`ATTACH_SHARED_PAGE`](Self::ATTACH_SHARED_PAGE) carries no argument
    /// word, and its second word is not read.
    ///
    /// # Errors
    ///
    /// [`DecodeError::UnknownOperation`] when the opcode is not one of the twelve, whatever the
    /// other bits hold; otherwise [`DecodeError::ReservedBitsSet`] with `word` 0 when any of the
    /// request word's low 56 bits is set, and with `word` 1 when the argument word sets a bit its
    /// operation reserves: any bit for `VERSION_QUERY`, `OPEN_UDP`, `OPEN_TCP` and `CLOSE`, a bit
    /// above the 16 port bits for `LISTEN` and `BIND_UDP`, and a bit above the 32 bound bits for
    /// `RECEIVE`, `CONNECT` and `ACCEPT`.
    pub const fn decode(request_word: u64, argument_word: u64) -> Result<Self, DecodeError> {
        let operation = operation(request_word);
        if operation.0 > Self::BIND_UDP.0 {
            return Err(DecodeError::UnknownOperation { operation });
        }
        if request_word & ((1 << OPERATION_SHIFT) - 1) != 0 {
            return Err(DecodeError::ReservedBitsSet { word: 0 });
        }
        let reserved_argument_bits = match operation {
            Self::ATTACH_SHARED_PAGE | Self::SEND_TO | Self::SEND => 0,
            Self::LISTEN | Self::BIND_UDP => !(u16::MAX as u64),
            Self::RECEIVE | Self::CONNECT | Self::ACCEPT => !(u32::MAX as u64),
            _ => u64::MAX,
        };
        if argument_word & reserved_argument_bits != 0 {
            return Err(DecodeError::ReservedBitsSet { word: 1 });
        }
        Ok(operation)
    }
}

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

impl From<Operation> for u64 {
    fn from(operation: Operation) -> u64 {
        operation.0 as u64
    }
}

/// Build a request word: the opcode in the top byte, and the reserved bits zero.
///
/// ```
/// use moho_abi::OPERATION_SHIFT;
/// use moho_abi::socket::{Operation, operation, request};
///
/// let word = request(Operation::OPEN_TCP);
/// assert_eq!(word, 3 << OPERATION_SHIFT);
/// assert_eq!(operation(word), Operation::OPEN_TCP);
/// assert_eq!(Operation::decode(word, 0), Ok(Operation::OPEN_TCP));
/// ```
pub const fn request(operation: Operation) -> u64 {
    (operation.0 as u64) << OPERATION_SHIFT
}

/// **The argument word of a `RECEIVE`, `CONNECT` or `ACCEPT` that waits at most `milliseconds`**.
/// 0 is the stack's own bound, so a client that passes 0 waits as it always has. Bits 63:32 stay
/// zero, because [`Operation::decode`] refuses any of them.
///
/// ```
/// use moho_abi::socket::{Operation, request, wait_bound, wait_bound_milliseconds};
///
/// let word = wait_bound(1_000);
/// assert_eq!(Operation::decode(request(Operation::ACCEPT), word), Ok(Operation::ACCEPT));
/// assert_eq!(wait_bound_milliseconds(word).map(core::num::NonZeroU32::get), Some(1_000));
/// ```
pub const fn wait_bound(milliseconds: u32) -> u64 {
    milliseconds as u64
}

/// **The wait bound an argument word carries**, the stack's side of [`wait_bound`]: bits 31:0 as
/// milliseconds, and `None` for 0, which means the stack's own bound alone. It does not look at
/// bits 63:32, because [`Operation::decode`] refuses those first.
pub const fn wait_bound_milliseconds(argument_word: u64) -> Option<core::num::NonZeroU32> {
    // The bound is the low 32 bits of the word, so the truncation is the layout.
    core::num::NonZeroU32::new(argument_word as u32)
}

/// The opcode of a request word, whatever its reserved bits hold. [`Operation::decode`] is the
/// reader that refuses a set reserved bit.
pub const fn operation(word: u64) -> Operation {
    Operation((word >> OPERATION_SHIFT) as u8)
}

/// Why [`Operation::decode`] refused a `CALL`. Each variant is its own cause, in the order the
/// decoder checks them. The stack answers either with [`REPLY_ERROR`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DecodeError {
    /// The opcode is one this contract does not define. The decoder checks it first, so a word
    /// that also sets a reserved bit is refused for this.
    #[non_exhaustive]
    UnknownOperation {
        /// The opcode the request word carries.
        operation: Operation,
    },
    /// A bit the contract reserves is set: one of the low 56 bits of the request word, or a bit of
    /// the argument word that its operation does not read.
    #[non_exhaustive]
    ReservedBitsSet {
        /// Which word holds the bit: 0 for the request word, 1 for the argument word.
        word: u8,
    },
}

impl core::fmt::Display for DecodeError {
    fn fmt(&self, output: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            DecodeError::UnknownOperation { operation } => {
                write!(
                    output,
                    "the request's opcode {} is not defined",
                    operation.0
                )
            }
            DecodeError::ReservedBitsSet { word } => {
                write!(output, "the request sets a reserved bit in word {word}")
            }
        }
    }
}

impl core::error::Error for DecodeError {}

/// A connection's peer as the second reply word of [`Operation::ACCEPT`]: the IPv4 address in bits
/// 47 to 16, big-endian as an address is written, and the port in bits 15 to 0.
pub const fn peer_word(octets: [u8; 4], port: u16) -> u64 {
    // `+` and not `|`: the fields do not overlap, so the two agree, and a sum has no equivalent
    // mutant.
    ((u32::from_be_bytes(octets) as u64) << 16) + port as u64
}

/// **The peer an [`Operation::ACCEPT`] reply names**, read from its second word by
/// [`Peer::decode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Peer {
    octets: [u8; 4],
    port: u16,
}

impl Peer {
    /// The peer a [`peer_word`] names.
    ///
    /// # Errors
    ///
    /// [`PeerError::Absent`] for the word 0, which a reply without a peer carries, and
    /// [`PeerError::ReservedBitsSet`] for a word with any of the bits 63 to 48 set, which no stack
    /// writes.
    pub const fn decode(word: u64) -> Result<Self, PeerError> {
        if word >> 48 != 0 {
            return Err(PeerError::ReservedBitsSet);
        }
        if word == 0 {
            return Err(PeerError::Absent);
        }
        Ok(Peer {
            octets: ((word >> 16) as u32).to_be_bytes(),
            port: word as u16,
        })
    }

    /// The peer's IPv4 address, as written.
    pub const fn octets(&self) -> [u8; 4] {
        self.octets
    }

    /// The peer's port.
    pub const fn port(&self) -> u16 {
        self.port
    }
}

/// Why [`Peer::decode`] found no peer in a word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PeerError {
    /// The word is 0: the reply carries no peer.
    Absent,
    /// One of the bits 63 to 48 is set, which no stack writes.
    ReservedBitsSet,
}

impl core::fmt::Display for PeerError {
    fn fmt(&self, output: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        output.write_str(match self {
            PeerError::Absent => "the reply names no peer",
            PeerError::ReservedBitsSet => "the peer word sets a bit above bit 47",
        })
    }
}

impl core::error::Error for PeerError {}

/// The badge bit that marks a socket's capability. The stack mints every
/// socket's badge with this bit set, so a request whose badge has it names a socket and any other
/// badge is a front door. A closed socket's badge stays
/// in the socket range and leaves the stack's table, so it reaches nothing at all.
pub const SOCKET_BADGE_BIT: u64 = 1 << 63;

/// Does a request that arrived with `badge` name a socket? `false` means it came through a front
/// door.
///
/// # Examples
///
/// A badge in the socket range names a socket; any other badge is a front door:
///
/// ```
/// use moho_abi::socket::{SOCKET_BADGE_BIT, names_a_socket};
///
/// assert!(names_a_socket(SOCKET_BADGE_BIT | 1));
/// assert!(!names_a_socket(0)); // the unbadged front door a spawner hands out
/// assert!(!names_a_socket(7)); // a front door a spawner badged for its own reasons
/// ```
pub const fn names_a_socket(badge: u64) -> bool {
    badge & SOCKET_BADGE_BIT != 0
}

// Reply words. The connect and port-claim outcomes are their own small vocabularies, so a client
// can tell "refused" from "connected", and "not yours" from "taken".

/// Success. Non-negative is success, and `RECEIVE` and `SEND` reply a byte count here instead: from
/// `RECEIVE`, 0 is the end of the stream, and from `SEND`, a count below the length sent means send
/// the rest.
pub const REPLY_OK: u64 = 0;

/// A failure sentinel (a capability that names no live socket, a request [`Operation::decode`]
/// refuses, or a wait its bound ended). Bit 32 set, so it is never mistaken for a length, a
/// [`ConnectOutcome`] or a [`PortClaim`].
pub const REPLY_ERROR: u64 = 1 << 32;

/// **The reply word of an [`Operation::CONNECT`]**. A value this module does not name, such as
/// [`REPLY_ERROR`], survives `From<u64>`.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ConnectOutcome(u64);

impl ConnectOutcome {
    /// The connection is established.
    pub const ESTABLISHED: Self = Self(0);
    /// The peer sent a reset (RST), or the connect otherwise failed or closed.
    pub const REFUSED: Self = Self(1);
}

impl From<u64> for ConnectOutcome {
    fn from(word: u64) -> Self {
        Self(word)
    }
}

impl From<ConnectOutcome> for u64 {
    fn from(outcome: ConnectOutcome) -> u64 {
        outcome.0
    }
}

/// **The reply word of an [`Operation::LISTEN`] or [`Operation::BIND_UDP`]**, its own small
/// vocabulary because "never granted this port" and "somebody else holds it" call for opposite
/// responses: ask for authority, or pick another port. A value this module does not name, such as
/// [`REPLY_ERROR`] for a full table, survives `From<u64>`.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PortClaim(u64);

impl PortClaim {
    /// The port claim was granted; the reply carries the new capability.
    pub const GRANTED: Self = Self(0);
    /// The port is outside this stack's [`listen_grant`] or [`udp_bind_grant`]. The capability
    /// refusal: no retry, no other port in range will help unless the caller was granted it.
    pub const DENIED: Self = Self(1);
    /// The port is inside the grant but another socket already holds it. Exclusivity is the whole
    /// reason a port is a grantable thing; this is what enforcing it looks like from the client
    /// side.
    pub const IN_USE: Self = Self(2);
}

impl From<u64> for PortClaim {
    fn from(word: u64) -> Self {
        Self(word)
    }
}

impl From<PortClaim> for u64 {
    fn from(claim: PortClaim) -> u64 {
        claim.0
    }
}

/// No inbound authority at all, and the default a net server is spawned with.
pub const NO_PORT_GRANT: u64 = 0;

/// Pack an inclusive listen-port range into the one word a net server is spawned with. `start == 0` is
/// [`NO_PORT_GRANT`] whatever `end` says, because port 0 is not a port and a grant that starts at
/// "no port" grants nothing; that keeps the "no grant" case a single value a reader can recognize.
///
/// # Examples
///
/// The degenerate cases collapse to one value a reader can recognize:
///
/// ```
/// use moho_abi::socket::{NO_PORT_GRANT, listen_grant};
///
/// assert_eq!(listen_grant(0, 65535), NO_PORT_GRANT); // port 0 is not a port
/// assert_eq!(listen_grant(8080, 80), NO_PORT_GRANT); // an inverted range grants nothing
/// ```
pub const fn listen_grant(start: u16, end: u16) -> u64 {
    if start == 0 || end < start {
        return NO_PORT_GRANT;
    }
    (start as u64) + ((end as u64) << 16)
}

/// May a holder of a stack carrying `grant` listen on `port`? The whole authority check, in one
/// place both the server and its tests read, so a server-side widening cannot pass a test that
/// keeps its own copy of the range.
pub const fn listen_grant_allows(grant: u64, port: u16) -> bool {
    let lo = (grant & 0xffff) as u16;
    let hi = ((grant >> 16) & 0xffff) as u16;
    lo != 0 && port >= lo && port <= hi
}

/// Pack an inclusive UDP bind port range into the high half of the spawn word (the
/// [`listen_grant`] holds the low half, and the two compose with `|`). The same degenerate cases as the listen grant, for the same reasons: `start == 0` grants nothing, and
/// an inverted range is a spawn-site mistake whose safe reading is "grants nothing".
///
/// # Examples
///
/// The two inbound authorities share one word and are independent: UDP 5353 is not TCP 5353.
///
/// ```
/// use moho_abi::socket::{
///     NO_PORT_GRANT, listen_grant_allows, listen_grant, udp_bind_grant, udp_bind_grant_allows,
/// };
///
/// // What an mDNS responder is spawned with: one UDP port, no TCP listen authority at all.
/// let responder = udp_bind_grant(5353, 5353);
/// assert!(udp_bind_grant_allows(responder, 5353));
/// assert!(!listen_grant_allows(responder, 5353)); // the same number, and not the same authority
///
/// // What a file server is spawned with: SMB's port, and nothing on the UDP side.
/// let smb = listen_grant(445, 445);
/// assert!(listen_grant_allows(smb, 445));
/// assert!(!udp_bind_grant_allows(smb, 445));
///
/// // Both at once is one word, and neither half leaks into the other.
/// let both = smb | responder;
/// assert!(listen_grant_allows(both, 445) && udp_bind_grant_allows(both, 5353));
/// assert!(!listen_grant_allows(both, 5353) && !udp_bind_grant_allows(both, 445));
///
/// // The default, and what every outbound-only client is spawned with: nothing inbound.
/// assert!(!listen_grant_allows(NO_PORT_GRANT, 445));
/// assert!(!udp_bind_grant_allows(NO_PORT_GRANT, 5353));
/// ```
pub const fn udp_bind_grant(start: u16, end: u16) -> u64 {
    if start == 0 || end < start {
        return NO_PORT_GRANT;
    }
    ((start as u64) << 32) + ((end as u64) << 48)
}

/// May a holder of a stack carrying `grant` bind a UDP socket to the fixed `port`? [`listen_grant_allows`]
/// for the word's UDP half; the two halves are independent authorities, so granting a TCP listen
/// range grants no UDP port and the reverse.
pub const fn udp_bind_grant_allows(grant: u64, port: u16) -> bool {
    let lo = ((grant >> 32) & 0xffff) as u16;
    let hi = ((grant >> 48) & 0xffff) as u16;
    lo != 0 && port >= lo && port <= hi
}

/// Where a network stack finds the two capabilities that per-socket capabilities added to its
/// spawn, which its spawners and the stack itself must agree on, so they are here rather than
/// spelled per program.
pub mod stack_slots {
    /// The stack's own endpoint again, `WRITE | GRANT`: what each socket's capability is minted
    /// from with `BADGE`, which keeps the source's rights. Not the `READ` copy the stack serves on,
    /// because a socket minted from that could take other clients' requests.
    pub const MINTING_ENDPOINT_SLOT: u64 = 7;
    /// The stack's own address space, `WRITE`: so `CLOSE` can `UNMAP` a socket's page before its
    /// table entry takes another client's.
    pub const OWN_ADDRESS_SPACE_SLOT: u64 = 8;
}

/// The destination address's offset in the `PageFrame`: the first header field. The frame is
/// one region reused per synchronous `CALL`, not a ring.
///
/// ```text
///   +0x000  u8[4]  destination_address    destination (SENDTO / CONNECT); source on a UDP RECEIVE reply
///   +0x004  u16    destination_port  little-endian, the same two roles
///   +0x006  u16    len       payload length, written by RECEIVE only
///   +0x008  ...    payload   up to MAXIMUM_PAYLOAD_BYTES bytes
/// ```
pub const DESTINATION_IPV4_ADDRESS_OFFSET_BYTES: u64 = 0x000;
/// The destination port, right after the destination Internet Protocol (IP) address.
pub const DESTINATION_PORT_OFFSET_BYTES: u64 = 0x004;
/// The payload length of a received datagram or segment. Every multi-byte frame field is
/// little-endian; the lease word, by contrast, carries its address big-endian in its low 32 bits,
/// because that is the order an address is read in. Only `RECEIVE` writes it,
/// and nothing in this contract reads it: a send carries its length in the argument word of its
/// `CALL`, checked against [`MAXIMUM_PAYLOAD_BYTES`], and ignores this field. A client may clear it before
/// a `RECEIVE` to watch for the reply.
pub const PAYLOAD_LENGTH_OFFSET_BYTES: u64 = 0x006;
/// Where the payload bytes start.
pub const PAYLOAD_OFFSET_BYTES: u64 = 0x008;

/// The shared frame's size in bytes: one 4 KiB page. [`MAXIMUM_PAYLOAD_BYTES`] derives from it, and a client
/// runtime that maps the frame can import it.
pub const FRAME_BYTES: usize = 4096;

/// The largest payload the frame carries (a 4 KiB frame minus the header).
pub const MAXIMUM_PAYLOAD_BYTES: usize = FRAME_BYTES - PAYLOAD_OFFSET_BYTES as usize;

/// The lease report the network stack sends its spawner once the Dynamic Host Configuration Protocol (DHCP) completes. Word 0 is the leased Internet Protocol version 4
/// (IPv4) address, big-endian in the low 32 bits; word 1 the first Domain Name System (DNS) server the lease named, for the
/// resolver's spawner (the name resolver is its own confined program), the same encoding or
/// [`lease::NO_NAME_SERVER`]; word 2 is zero and reserved.
///
/// ```
/// use moho_abi::socket::lease;
///
/// let word = lease::ipv4_to_word([10, 0, 2, 3]);
/// assert_eq!(lease::Ipv4::decode(word).map(|a| a.octets()), Ok([10, 0, 2, 3]));
/// assert_eq!(
///     lease::Ipv4::decode(lease::NO_NAME_SERVER),
///     Err(lease::DecodeError::Unset)
/// );
/// ```
pub mod lease {
    /// Word 1 when the lease named no DNS server. 0.0.0.0 is never a nameserver, so it cannot
    /// collide with one.
    pub const NO_NAME_SERVER: u64 = 0;

    /// An IPv4 address as a report word: big-endian in the low 32 bits.
    pub const fn ipv4_to_word(octets: [u8; 4]) -> u64 {
        u32::from_be_bytes(octets) as u64
    }

    /// **An IPv4 address a lease report carries**, read from its word by [`Ipv4::decode`].
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct Ipv4([u8; 4]);

    impl Ipv4 {
        /// A report word back to an address.
        ///
        /// # Errors
        ///
        /// [`DecodeError::ReservedBitsSet`] for a word with any of the high 32 bits set, which no
        /// encoder here produces, and [`DecodeError::Unset`] for [`NO_NAME_SERVER`], the word 0.
        pub const fn decode(word: u64) -> Result<Self, DecodeError> {
            if word > u32::MAX as u64 {
                return Err(DecodeError::ReservedBitsSet);
            }
            if word == NO_NAME_SERVER {
                return Err(DecodeError::Unset);
            }
            Ok(Ipv4((word as u32).to_be_bytes()))
        }

        /// The address, as written.
        pub const fn octets(&self) -> [u8; 4] {
            self.0
        }
    }

    /// Why [`Ipv4::decode`] found no address in a report word.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    #[non_exhaustive]
    pub enum DecodeError {
        /// The word is 0, [`NO_NAME_SERVER`]: the lease named no server.
        Unset,
        /// One of the high 32 bits is set, which no encoder writes.
        ReservedBitsSet,
    }

    impl core::fmt::Display for DecodeError {
        fn fmt(&self, output: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            output.write_str(match self {
                DecodeError::Unset => "the lease word names no address",
                DecodeError::ReservedBitsSet => "the lease word sets a bit above bit 31",
            })
        }
    }

    impl core::error::Error for DecodeError {}
}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(kani)]
mod verification;
