//! **Machine-checked proofs (Kani) of the socket contract's authority checks and words**, run with
//! `cargo kani`. The port grants are the authority checks, so each harness ranges over every pair
//! of bounds and every port rather than the cases a test lists.

use super::*;

/// Falsification: replayable `falsifications/socket.verification.a_listen_grant_admits_exactly_its_range.patch`
/// **A listen grant admits exactly its range**: for any bounds and any port, a word packed by
/// [`listen_grant`] lets [`listen_grant_allows`] admit the port exactly when the low bound is a port and
/// the port lies between the bounds, and it grants no UDP port at all.
#[kani::proof]
fn a_listen_grant_admits_exactly_its_range() {
    let lowest: u16 = kani::any();
    let highest: u16 = kani::any();
    let port: u16 = kani::any();
    let grant = listen_grant(lowest, highest);
    assert_eq!(
        listen_grant_allows(grant, port),
        lowest != 0 && lowest <= port && port <= highest
    );
    assert!(!udp_bind_grant_allows(grant, port));
}

/// Falsification: replayable `falsifications/socket.verification.a_bind_grant_admits_exactly_its_range.patch`
/// **A UDP bind grant admits exactly its range**: the same property for [`udp_bind_grant`] and
/// [`udp_bind_grant_allows`], and such a word grants no listen port at all.
#[kani::proof]
fn a_bind_grant_admits_exactly_its_range() {
    let lowest: u16 = kani::any();
    let highest: u16 = kani::any();
    let port: u16 = kani::any();
    let grant = udp_bind_grant(lowest, highest);
    assert_eq!(
        udp_bind_grant_allows(grant, port),
        lowest != 0 && lowest <= port && port <= highest
    );
    assert!(!listen_grant_allows(grant, port));
}

/// Falsification: replayable `falsifications/socket.verification.a_composed_grant_answers_each_question_from_its_own_half.patch`
/// **The two halves of a composed grant are independent**: for any listen range, any UDP range
/// and any port, the word the two make with `|` answers each question exactly as its own half
/// alone does.
#[kani::proof]
fn a_composed_grant_answers_each_question_from_its_own_half() {
    let listen = listen_grant(kani::any(), kani::any());
    let bind = udp_bind_grant(kani::any(), kani::any());
    let port: u16 = kani::any();
    let both = listen | bind;
    assert_eq!(
        listen_grant_allows(both, port),
        listen_grant_allows(listen, port)
    );
    assert_eq!(
        udp_bind_grant_allows(both, port),
        udp_bind_grant_allows(bind, port)
    );
}

/// Falsification: replayable `falsifications/socket.verification.a_peer_word_round_trips_for_every_host_and_port.patch`
/// **A peer word round-trips for every address and port**: for any four octets and any port,
/// [`Peer::decode`] of [`peer_word`] gives them back, and a word with a bit above 47 set is refused.
#[kani::proof]
fn a_peer_word_round_trips_for_every_host_and_port() {
    let octets: [u8; 4] = kani::any();
    let port: u16 = kani::any();
    let word = peer_word(octets, port);
    assert_eq!(word >> 48, 0);
    let read = Peer::decode(word).map(|peer| (peer.octets(), peer.port()));
    if word != 0 {
        assert_eq!(read, Ok((octets, port)));
    } else {
        assert_eq!(read, Err(PeerError::Absent));
    }
    let stray: u64 = kani::any();
    kani::assume(stray >> 48 != 0);
    assert_eq!(Peer::decode(stray), Err(PeerError::ReservedBitsSet));
}

/// Falsification: replayable `falsifications/socket.verification.a_wait_bound_is_accepted_exactly_in_its_32_bits.patch`
/// **A wait bound is accepted exactly in its 32 bits**: for any milliseconds, each of `RECEIVE`,
/// `CONNECT` and `ACCEPT` decodes with [`wait_bound`] of it, and [`wait_bound_milliseconds`] reads it
/// back, `None` only for 0; any argument word with a bit above 31 is refused.
#[kani::proof]
fn a_wait_bound_is_accepted_exactly_in_its_32_bits() {
    let milliseconds: u32 = kani::any();
    for operation in [Operation::RECEIVE, Operation::CONNECT, Operation::ACCEPT] {
        assert_eq!(
            Operation::decode(request(operation), wait_bound(milliseconds)),
            Ok(operation)
        );
    }
    assert_eq!(
        wait_bound_milliseconds(wait_bound(milliseconds)).map(core::num::NonZeroU32::get),
        (milliseconds != 0).then_some(milliseconds)
    );
    let stray: u64 = kani::any();
    kani::assume(stray >> 32 != 0);
    for operation in [Operation::RECEIVE, Operation::CONNECT, Operation::ACCEPT] {
        assert_eq!(
            Operation::decode(request(operation), stray),
            Err(DecodeError::ReservedBitsSet { word: 1 })
        );
    }
}
