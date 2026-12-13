//! The socket contract's tests: the request words and their decoder, the reply vocabularies, the
//! peer and lease words, the port grants, the shared frame's layout, and the pinned identity.

use super::*;

pinned_contract! {
    /// **This interface's numbers are pinned as literals**, here and not in the crate's own pinned
    /// lists, because this module's [`VERSION`] covers them and the crate's does not. A change to
    /// any of them is a new version of the interface, so it fails here first.
    /// `every_public_number_is_pinned` reads this module's public constants against the `PINS`
    /// this list makes, so one added to this module without its pin fails there.
    crate::socket::VERSION => 0x0002_0001,
    crate::socket::Operation::VERSION_QUERY => Operation::from(0u8),
    crate::socket::INTERFACE_ID => 19,
    crate::OPERATION_SHIFT => 56,
    crate::socket::Operation::ATTACH_SHARED_PAGE => Operation::from(1u8),
    crate::socket::Operation::OPEN_UDP => Operation::from(2u8),
    crate::socket::Operation::OPEN_TCP => Operation::from(3u8),
    crate::socket::Operation::SEND_TO => Operation::from(4u8),
    crate::socket::Operation::RECEIVE => Operation::from(5u8),
    crate::socket::Operation::CONNECT => Operation::from(6u8),
    crate::socket::Operation::SEND => Operation::from(7u8),
    crate::socket::Operation::CLOSE => Operation::from(8u8),
    crate::socket::Operation::LISTEN => Operation::from(9u8),
    crate::socket::Operation::ACCEPT => Operation::from(10u8),
    crate::socket::Operation::BIND_UDP => Operation::from(11u8),
    crate::socket::SOCKET_BADGE_BIT => 0x8000_0000_0000_0000,
    crate::socket::REPLY_OK => 0,
    crate::socket::REPLY_ERROR => 0x1_0000_0000,
    crate::socket::ConnectOutcome::ESTABLISHED => ConnectOutcome::from(0u64),
    crate::socket::ConnectOutcome::REFUSED => ConnectOutcome::from(1u64),
    crate::socket::PortClaim::GRANTED => PortClaim::from(0u64),
    crate::socket::PortClaim::DENIED => PortClaim::from(1u64),
    crate::socket::PortClaim::IN_USE => PortClaim::from(2u64),
    crate::socket::NO_PORT_GRANT => 0,
    crate::socket::stack_slots::MINTING_ENDPOINT_SLOT => 7,
    crate::socket::stack_slots::OWN_ADDRESS_SPACE_SLOT => 8,
    crate::socket::DESTINATION_IPV4_ADDRESS_OFFSET_BYTES => 0x000,
    crate::socket::DESTINATION_PORT_OFFSET_BYTES => 0x004,
    crate::socket::PAYLOAD_LENGTH_OFFSET_BYTES => 0x006,
    crate::socket::PAYLOAD_OFFSET_BYTES => 0x008,
    crate::socket::FRAME_BYTES => 4096,
    crate::socket::MAXIMUM_PAYLOAD_BYTES => 4088,
    crate::socket::lease::NO_NAME_SERVER => 0,
}

#[test]
fn a_peer_word_round_trips_and_refuses_what_no_stack_writes() {
    let read = |word| Peer::decode(word).map(|p| (p.octets(), p.port()));
    assert_eq!(peer_word([10, 0, 2, 2], 50161), 0x0a00_0202_c3f1);
    assert_eq!(read(0x0a00_0202_c3f1), Ok(([10, 0, 2, 2], 50161)));
    assert_eq!(
        read(peer_word([255; 4], u16::MAX)),
        Ok(([255; 4], u16::MAX))
    );
    assert_eq!(read(peer_word([0, 0, 0, 1], 0)), Ok(([0, 0, 0, 1], 0)));
    assert_eq!(read(0), Err(PeerError::Absent));
    assert_eq!(read(1 << 48), Err(PeerError::ReservedBitsSet));
    // A word with a reserved bit set is refused for that, even when the rest is zero.
    assert_eq!(read(u64::MAX), Err(PeerError::ReservedBitsSet));
}

#[test]
fn a_lease_word_round_trips_and_refuses_what_no_encoder_writes() {
    let read = |word| lease::Ipv4::decode(word).map(|a| a.octets());
    assert_eq!(lease::ipv4_to_word([10, 0, 2, 3]), 0x0a00_0203);
    assert_eq!(read(0x0a00_0203), Ok([10, 0, 2, 3]));
    assert_eq!(read(lease::NO_NAME_SERVER), Err(lease::DecodeError::Unset));
    assert_eq!(read(1 << 32), Err(lease::DecodeError::ReservedBitsSet));
    assert_eq!(read(u32::MAX as u64), Ok([255; 4]));
}

/// Every opcode the contract defines, in one place: a list repeated per property will one day
/// be missing an entry in exactly the property that would have caught it.
const OPERATIONS: &[Operation] = &[
    Operation::VERSION_QUERY,
    Operation::ATTACH_SHARED_PAGE,
    Operation::OPEN_UDP,
    Operation::OPEN_TCP,
    Operation::SEND_TO,
    Operation::RECEIVE,
    Operation::CONNECT,
    Operation::SEND,
    Operation::CLOSE,
    Operation::LISTEN,
    Operation::ACCEPT,
    Operation::BIND_UDP,
];

/// Zero is the version query alone, so an empty word asks for versions and changes nothing, and
/// every opcode survives [`request`] and [`Operation::decode`] with the argument its operation
/// takes.
#[test]
fn only_the_version_query_is_zero_and_every_opcode_round_trips() {
    assert_eq!(Operation::decode(0, 0), Ok(Operation::VERSION_QUERY));
    assert_eq!(
        Operation::decode(0, 1),
        Err(DecodeError::ReservedBitsSet { word: 1 })
    );
    for &each in &OPERATIONS[1..] {
        assert_ne!(u8::from(each), 0);
    }
    for &each in OPERATIONS {
        assert_eq!(operation(request(each)), each);
        assert_eq!(Operation::decode(request(each), 0), Ok(each));
    }
}

/// The decoder refuses an opcode the contract does not define, before it looks at anything
/// else, so an unknown request is never answered as if it were a known one.
#[test]
fn an_unknown_opcode_is_refused_first() {
    for opcode in [12u8, 0x7f, 0xff] {
        let unknown = Operation::from(opcode);
        assert_eq!(
            Operation::decode(request(unknown) | 1, u64::MAX),
            Err(DecodeError::UnknownOperation { operation: unknown })
        );
    }
}

/// A request word that sets any of its low 56 bits is refused, including the opcode alone as
/// the whole word, which is what a client of the old layout sends.
#[test]
fn a_reserved_request_bit_is_refused() {
    for &operation in OPERATIONS {
        for bit in [0u32, 8, 32, 55] {
            assert_eq!(
                Operation::decode(request(operation) | 1 << bit, 0),
                Err(DecodeError::ReservedBitsSet { word: 0 })
            );
        }
    }
    assert_eq!(
        Operation::decode(u8::from(Operation::SEND) as u64, 0),
        Err(DecodeError::ReservedBitsSet { word: 0 })
    );
}

/// The argument word: a length for the sends, which the stack bounds; a 16-bit port for
/// `LISTEN` and `BIND_UDP`, with the bits above reserved; a 32-bit wait bound for `RECEIVE`,
/// `CONNECT` and `ACCEPT`, with the bits above reserved; and reserved whole for the rest.
#[test]
fn a_reserved_argument_bit_is_refused() {
    let refused = Err(DecodeError::ReservedBitsSet { word: 1 });
    for operation in [
        Operation::SEND_TO,
        Operation::SEND,
        Operation::ATTACH_SHARED_PAGE,
    ] {
        assert_eq!(
            Operation::decode(request(operation), u64::MAX),
            Ok(operation)
        );
    }
    for operation in [Operation::LISTEN, Operation::BIND_UDP] {
        assert_eq!(Operation::decode(request(operation), 65535), Ok(operation));
        assert_eq!(Operation::decode(request(operation), 1 << 16), refused);
    }
    for operation in [Operation::OPEN_UDP, Operation::OPEN_TCP, Operation::CLOSE] {
        assert_eq!(Operation::decode(request(operation), 1), refused);
        assert_eq!(Operation::decode(request(operation), 1 << 63), refused);
    }
    for operation in [Operation::RECEIVE, Operation::CONNECT, Operation::ACCEPT] {
        assert_eq!(
            Operation::decode(request(operation), u32::MAX as u64),
            Ok(operation)
        );
        assert_eq!(Operation::decode(request(operation), 1 << 32), refused);
        assert_eq!(Operation::decode(request(operation), 1 << 63), refused);
    }
}

/// **A wait bound reads back as the milliseconds it was made from, and zero is the stack's own
/// bound**
#[test]
fn a_wait_bound_reads_back_and_zero_is_the_stacks_own() {
    assert_eq!(wait_bound(0), 0);
    assert_eq!(wait_bound(1_000), 1_000);
    assert_eq!(wait_bound(u32::MAX), 0xffff_ffff);
    assert_eq!(wait_bound_milliseconds(0), None);
    assert_eq!(
        wait_bound_milliseconds(wait_bound(1_000)).map(core::num::NonZeroU32::get),
        Some(1_000)
    );
}

/// Opcodes are distinct. Two sharing a number is one operation silently performing another.
#[test]
fn opcodes_are_distinct() {
    for (i, a) in OPERATIONS.iter().enumerate() {
        for b in &OPERATIONS[i + 1..] {
            assert_ne!(a, b, "two opcodes share a number");
        }
    }
}

/// The socket range and the front door never overlap. A badge either names a socket or is
/// a front door; if one value could be both, a closed socket's capability would open new
/// sockets, or a front door would reach someone's socket.
#[test]
fn a_badge_is_a_socket_or_a_front_door_and_never_both() {
    assert!(!names_a_socket(0), "the unbadged front door names a socket");
    for b in [1u64, 7, 1 << 62, (1 << 63) - 1] {
        assert!(!names_a_socket(b), "front door badge {b:#x} names a socket");
    }
    for b in [SOCKET_BADGE_BIT, SOCKET_BADGE_BIT | 1, u64::MAX] {
        assert!(
            names_a_socket(b),
            "socket badge {b:#x} reads as a front door"
        );
    }
}

/// The shared frame's header fields do not overlap, and the payload starts after all of them.
/// An overlap here means a destination port written over an address, which would send bytes to
/// the wrong host rather than failing.
#[test]
fn the_frame_header_fields_do_not_overlap() {
    let mut offs: [u64; 3] = [
        DESTINATION_IPV4_ADDRESS_OFFSET_BYTES,
        DESTINATION_PORT_OFFSET_BYTES,
        PAYLOAD_LENGTH_OFFSET_BYTES,
    ];
    offs.sort_unstable();
    for w in offs.windows(2) {
        assert_ne!(w[0], w[1], "two header fields share an offset");
    }
    for o in offs {
        assert!(
            o < PAYLOAD_OFFSET_BYTES,
            "header field {o} runs into the payload"
        );
    }
}

/// The payload is exactly the rest of the frame: the header, then bytes to the last one on the
/// page. Larger and a full-size send writes past the end of the frame the client was granted;
/// smaller and part of a granted page is unreachable, which nothing anywhere would report.
#[test]
fn a_full_payload_fills_the_shared_frame_exactly() {
    assert_eq!(
        PAYLOAD_OFFSET_BYTES as usize + MAXIMUM_PAYLOAD_BYTES,
        4096,
        "the payload is not the whole frame minus its header"
    );
}

/// The connect outcomes are distinguishable from each other and from the generic reply codes,
/// which is the whole reason they have their own vocabulary.
#[test]
fn connect_outcomes_are_their_own_vocabulary() {
    let [established, refused] =
        [ConnectOutcome::ESTABLISHED, ConnectOutcome::REFUSED].map(u64::from);
    assert_ne!(established, refused);
    assert_ne!(established, REPLY_ERROR);
    assert_ne!(refused, REPLY_ERROR);
}

/// The same for `LISTEN`'s three outcomes, and for the same reason: a client that cannot tell
/// a refusal of *authority* from a collision on a port cannot do the right thing about either.
#[test]
fn listen_outcomes_are_their_own_vocabulary() {
    let outcomes: [u64; 4] = [
        PortClaim::GRANTED.into(),
        PortClaim::DENIED.into(),
        PortClaim::IN_USE.into(),
        REPLY_ERROR,
    ];
    for (i, a) in outcomes.iter().enumerate() {
        for b in &outcomes[i + 1..] {
            assert_ne!(a, b, "two listen outcomes share a value");
        }
    }
}

/// A grant admits exactly its range and nothing else. This is the authority check itself,
/// so an off-by-one here is a server binding a port it was never granted, which no other test
/// in the tree would see: the on-device gate asks for one allowed port and one denied one.
#[test]
fn a_listen_grant_admits_its_range_and_refuses_everything_outside_it() {
    let g = listen_grant(7778, 7780);
    assert!(
        !listen_grant_allows(g, 7777),
        "one below the range was allowed"
    );
    for p in 7778..=7780 {
        assert!(
            listen_grant_allows(g, p),
            "port {p} inside the range was refused"
        );
    }
    assert!(
        !listen_grant_allows(g, 7781),
        "one above the range was allowed"
    );
    assert!(
        !listen_grant_allows(g, 80),
        "a well-known port outside was allowed"
    );

    // A single-port grant is the common case (one server, one port) and the tightest one.
    let one = listen_grant(80, 80);
    assert!(listen_grant_allows(one, 80));
    assert!(!listen_grant_allows(one, 81));
}

/// No grant means no port. The default a server is spawned with must admit nothing, or
/// "inbound authority is granted, never assumed" is a sentence in a doc comment and not a
/// property of the system. Port 0 is refused under every grant, including one that names it,
/// because it is not a port anything can listen on.
#[test]
fn the_default_grant_admits_no_port_at_all() {
    for p in [0u16, 1, 80, 7778, 65535] {
        assert!(
            !listen_grant_allows(NO_PORT_GRANT, p),
            "port {p} was allowed with no grant"
        );
    }
    assert_eq!(listen_grant(0, 65535), NO_PORT_GRANT);
    assert!(!listen_grant_allows(listen_grant(0, 65535), 7778));
    assert!(!listen_grant_allows(listen_grant(1, 65535), 0));
    // An inverted range is a mistake at the spawn site, and the safe reading of a mistake in a
    // grant is "grants nothing", never "grants the ports between them in the other order".
    assert_eq!(listen_grant(7780, 7778), NO_PORT_GRANT);
}

/// The UDP bind grant admits exactly its range, the twin of the listen-grant test above
/// and for the same reason: this is the authority check itself, and the on-device gate asks
/// for one allowed port and one denied one, so an off-by-one here is a server binding a UDP
/// port it was never granted with no other test to see it.
#[test]
fn a_udp_bind_grant_admits_its_range_and_refuses_everything_outside_it() {
    let g = udp_bind_grant(5353, 5355);
    assert!(
        !udp_bind_grant_allows(g, 5352),
        "one below the range was allowed"
    );
    for p in 5353..=5355 {
        assert!(
            udp_bind_grant_allows(g, p),
            "port {p} inside the range was refused"
        );
    }
    assert!(
        !udp_bind_grant_allows(g, 5356),
        "one above the range was allowed"
    );

    // The single-port grant is the one the multicast name service actually spawns with (5353).
    let one = udp_bind_grant(5353, 5353);
    assert!(udp_bind_grant_allows(one, 5353));
    assert!(!udp_bind_grant_allows(one, 5354));

    // The degenerate cases read as "grants nothing", exactly as the listen grant's do.
    assert_eq!(udp_bind_grant(0, 65535), NO_PORT_GRANT);
    assert_eq!(udp_bind_grant(5355, 5353), NO_PORT_GRANT);
    for p in [0u16, 1, 5353, 65535] {
        assert!(
            !udp_bind_grant_allows(NO_PORT_GRANT, p),
            "port {p} allowed with no grant"
        );
    }
}

/// The two grants share one word and neither leaks into the other. They are different
/// authorities (receive TCP connections on a port, versus claim a fixed UDP port), so a spawn
/// that grants one must not have granted the other, and the composed word must answer each
/// question from its own half only. A packing overlap here is a stack granting mDNS's port to
/// anything that was granted a TCP listen range, silently.
#[test]
fn the_listen_and_udp_bind_grants_compose_without_leaking() {
    let listen_only = listen_grant(7778, 7778);
    assert!(listen_grant_allows(listen_only, 7778));
    assert!(
        !udp_bind_grant_allows(listen_only, 7778),
        "a listen grant granted a UDP bind"
    );

    let udp_only = udp_bind_grant(5353, 5353);
    assert!(udp_bind_grant_allows(udp_only, 5353));
    assert!(
        !listen_grant_allows(udp_only, 5353),
        "a UDP bind grant granted a TCP listen"
    );

    let both = listen_grant(7778, 7778) | udp_bind_grant(5353, 5353);
    assert!(listen_grant_allows(both, 7778));
    assert!(udp_bind_grant_allows(both, 5353));
    assert!(
        !listen_grant_allows(both, 5353),
        "the UDP half answered a listen question"
    );
    assert!(
        !udp_bind_grant_allows(both, 7778),
        "the listen half answered a UDP question"
    );

    // The top of the port space survives the high half's packing.
    let top = udp_bind_grant(65535, 65535);
    assert!(udp_bind_grant_allows(top, 65535));
    assert!(!udp_bind_grant_allows(top, 65534));
}

/// A grant round-trips through the one word a spawn argument carries, up to the top of the
/// port space. It rides in a `u64` beside nothing else, so the only way to lose a bit is to
/// pack it wrong.
#[test]
fn a_grant_survives_the_word_it_is_spawned_with() {
    for (lo, hi) in [
        (1u16, 65535u16),
        (49152, 65535),
        (65535, 65535),
        (7778, 7778),
    ] {
        let g = listen_grant(lo, hi);
        assert!(
            listen_grant_allows(g, lo),
            "the low end was lost for {lo}..={hi}"
        );
        assert!(
            listen_grant_allows(g, hi),
            "the high end was lost for {lo}..={hi}"
        );
    }
}

/// **Each refusal prints its cause and is an error**, and an operation widens to its byte and its
/// word.
#[test]
fn each_refusal_prints_its_cause_and_is_an_error() {
    extern crate std;
    use std::string::ToString;

    fn is_an_error(_: &dyn core::error::Error) {}
    let unknown = DecodeError::UnknownOperation {
        operation: Operation::from(200u8),
    };
    assert_eq!(
        unknown.to_string(),
        "the request's opcode 200 is not defined"
    );
    let reserved = DecodeError::ReservedBitsSet { word: 1 };
    assert_eq!(
        reserved.to_string(),
        "the request sets a reserved bit in word 1"
    );
    assert_eq!(PeerError::Absent.to_string(), "the reply names no peer");
    assert_eq!(
        PeerError::ReservedBitsSet.to_string(),
        "the peer word sets a bit above bit 47"
    );
    assert_eq!(
        lease::DecodeError::Unset.to_string(),
        "the lease word names no address"
    );
    assert_eq!(
        lease::DecodeError::ReservedBitsSet.to_string(),
        "the lease word sets a bit above bit 31"
    );
    is_an_error(&unknown);
    is_an_error(&PeerError::Absent);
    is_an_error(&lease::DecodeError::Unset);
    assert_eq!(u8::from(Operation::CONNECT), 6);
    assert_eq!(u64::from(Operation::CONNECT), 6);
}
