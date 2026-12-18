//! **What a name resolver, the program that spawns it and the clients that ask it agree on.** The
//! resolver is a program of its own, confined to asking one name server, and a client may resolve
//! only names inside the zone its spawner granted it. The spawner grants each client badge a zone
//! ([`grant_messages`]), and only badge 0 is read as a grant; a client attaches a page, writes a
//! host name into it and `CALL`s [`OPERATION_RESOLVE`]; the resolver judges the name against its
//! [`Grants`] before it sends anything. [The contract](../docs/domain-name-resolution.md) has the
//! sequence and its diagram.
//!
//! The acronyms, once: the Domain Name System (DNS) maps names to Internet Protocol version 4
//! (IPv4) addresses, and the Internet standard `RFC 1035` defines it. A name server answers over
//! the User Datagram Protocol (UDP) or the Transmission Control Protocol (TCP). An answer carries
//! its time to live, how many seconds a client may keep it, and `NXDOMAIN` is a server's answer
//! that a name does not exist. The Dynamic Host Configuration Protocol (DHCP) lease is where a
//! spawner learns which name server to use.
//!
//! | bytes | field | written by |
//! |---|---|---|
//! | [`NAME_OFFSET_BYTES`].. | the host name, dotted ASCII, at most [`MAXIMUM_NAME_FIELD_BYTES`] bytes, a trailing dot included | the client |
//! | [`IPV4_ADDRESSES_OFFSET_BYTES`].. | up to [`MAXIMUM_IPV4_ADDRESSES`] IPv4 addresses, four bytes each | the resolver |
//!
//! The page and the reply name nothing outside this file, so a standard library that cannot
//! depend on this crate copies that half and leaves the rest behind.

//! # Identity
//!
//! [`INTERFACE_ID`] is 11 and [`VERSION`] is 1.0 (`1 << 16`); the crate's own
//! [`VERSION`](crate::VERSION) does not cover this module. The names the crate's review package
//! marked provisional stay provisional until a names round, and [the
//! contract](../docs/domain-name-resolution.md) lists them; the architect's 2026-11-14, 19 and 20
//! rulings ratified the folded crate name `domain_name_resolution_contract`, `INTERFACE_ID`,
//! `VERSION`, `NAME_OFFSET_BYTES`, `OPERATION_ATTACH_SHARED_PAGE` and
//! `network_step::UNKNOWN_TRANSPORT`, and the parameter and field renames.

//! # BUGS
//!
//! - A grant lasts until the spawner sends [`OPERATION_FORGET`], and at most [`MAXIMUM_GRANTS`]
//!   are in force at once.
//! - One zone per badge: two unrelated domains need two badges, or their common parent.
//! - A grant message carries eight bytes of zone text, so a 253-byte zone crosses in 32 messages,
//!   once per client.
//! - A grant applies to the name asked, not to the alias chain its answer follows.
//! - Contract-layout rulings 03c, 03d and 03e are follow-up work here: the operations and statuses
//!   stay plain words, a refusal stays a status with a `refusal` detail, and no reader fails. The
//!   architect waived ruling 03b's wait for this fold with nifeos/nife#5017 on 2026-12-18.

/// This interface's identity in a program's `INTERFACES` note: 11, naming the name resolution
/// contract. The number is this interface's for good: no other interface takes it, and a format
/// change is a new version, never a new number. A program declares the pair of this id and
/// [`VERSION`].
pub const INTERFACE_ID: u64 = 11;

/// This interface's version, 1.0: the breaking part in bits 31 to 16, the additions part in bits
/// 15 to 0, held at zero, so any change a peer can see raises the breaking part, an addition
/// included. It covers the page's offsets and limits, the operations, the statuses, the network
/// steps, the refusal numbers and the endowment words. `VERSION` rides on no message, only in the
/// pair a program declares.
pub const VERSION: u32 = 1 << 16;

/// The longest host name a client may write, in dotted text without a trailing dot. `RFC 1035`'s
/// 255-byte wire limit is 253 characters of dotted text.
pub const MAXIMUM_NAME_TEXT_BYTES: usize = 253;

/// The most bytes the name field holds: a host name of [`MAXIMUM_NAME_TEXT_BYTES`] and the
/// trailing dot a fully qualified name may end with. The one bound on a resolve's name length and
/// on a grant's zone text, so the client, the resolver and the grant table read the same number.
pub const MAXIMUM_NAME_FIELD_BYTES: usize = MAXIMUM_NAME_TEXT_BYTES + 1;

/// How many IPv4 addresses one answer carries back. The bound is this protocol's own, what the
/// client's page has room for by agreement: a reply may hold more, and the resolver sends the first
/// this many.
pub const MAXIMUM_IPV4_ADDRESSES: usize = 8;

/// Where the client writes the host name in its page.
pub const NAME_OFFSET_BYTES: usize = 0x000;
/// Where the resolver writes the addresses in the client's page, four bytes each, in the order the
/// name server gave them. The `<FIELD>_OFFSET_BYTES` shape is the family-wide one, and the field is
/// spelled `IPV4_ADDRESSES` as `MAXIMUM_IPV4_ADDRESSES` is.
pub const IPV4_ADDRESSES_OFFSET_BYTES: usize = 0x100;

/// The size of the page a client attaches, the smallest page every supported architecture maps.
const PAGE_BYTES: usize = 4096;

// The name field ends before the addresses begin, and the addresses end inside the page.
const _: () = assert!(NAME_OFFSET_BYTES + MAXIMUM_NAME_FIELD_BYTES <= IPV4_ADDRESSES_OFFSET_BYTES);
const _: () = assert!(IPV4_ADDRESSES_OFFSET_BYTES + 4 * MAXIMUM_IPV4_ADDRESSES <= PAGE_BYTES);

// =================================================================================================
// The words.
// =================================================================================================

/// **Which versions of this contract does the resolver serve?** A `CALL` whose first word is 0,
/// every bit below the operation zero, from any caller, the spawner included. The reply is an
/// [`Outcome`] of `status::OK` and, in the second word,
/// `moho_abi::served_versions::ServedVersions::word` of the versions the resolver serves. The
/// first word cannot carry that word: version 1's would read as `status::DENIED`. A resolver that
/// predates the query refuses it as `BAD_REQUEST`, so a client tells the two apart by the status.
/// The query is part of version 1.0; under ruling 03a any change a peer can see raises the
/// breaking part.
pub const OPERATION_VERSION_QUERY: u64 = 0;
/// **A client delegates its page.** A `SEND_CAPABILITY` of a writable page frame with this request
/// word. The resolver maps it in the window its badge's grant names; a page from a badge with no
/// grant is deleted unmapped.
pub const OPERATION_ATTACH_SHARED_PAGE: u64 = 1;
/// **A client resolves the name in its page.** A `CALL` whose second word is the name's length in
/// bytes. The reply is an [`Outcome`] word and the answer's time to live in seconds.
pub const OPERATION_RESOLVE: u64 = 2;
/// A client's request word.
pub const fn request(operation: u64) -> u64 {
    operation << 56
}

/// The operation in any first word, client or control.
pub const fn operation(first_word: u64) -> u64 {
    first_word >> 56
}

// =================================================================================================
// The reply.
// =================================================================================================

/// What a [`OPERATION_RESOLVE`] reply's first word says. Each is a distinct reason, because "no
/// address" is a different fact from "you may not ask", and a client that collapses them cannot
/// tell its own misconfiguration from the network's.
pub mod status {
    /// Resolved. The count is how many addresses are in the page.
    pub const OK: u8 = 0;
    /// **This client may not ask about this name**: no grant for its badge, or the name is outside
    /// the zone it was granted. Nothing was sent to the network.
    pub const DENIED: u8 = 1;
    /// The name server says the name does not exist (`NXDOMAIN`).
    pub const NO_SUCH_NAME: u8 = 2;
    /// A reply came back and `domain_name_stub_resolver::Query::accept` refused it. The detail byte
    /// is the protocol crate's `reject_code` of the reason.
    pub const REFUSED: u8 = 3;
    /// No reply the resolver could believe arrived before it gave up.
    pub const NO_ANSWER: u8 = 4;
    /// The name server answered with a failure other than `NXDOMAIN`. The detail byte is its
    /// response code.
    pub const SERVER_ERROR: u8 = 5;
    /// The page did not hold a host name `domain_name_stub_resolver::Name::from_dotted` accepts.
    pub const BAD_NAME: u8 = 6;
    /// The client has a grant and has not attached its page yet.
    pub const NOT_ATTACHED: u8 = 7;
    /// The resolver has no source of unguessable transaction ids, so it asks nothing.
    pub const NO_ENTROPY: u8 = 8;
    /// The socket contract refused the resolver. The detail byte names the step.
    pub const NETWORK: u8 = 9;
    /// **The request was refused as malformed**: an operation this protocol does not have, a
    /// resolve from the spawner's own badge, or a control message the grant table refused. For a
    /// control message the detail byte is the reason, one of this module's `refusal` numbers.
    pub const BAD_REQUEST: u8 = 10;
}

/// Which step of the socket contract refused the resolver: [`status::NETWORK`]'s detail byte. In
/// the client half, so a standard library can say which step failed instead of one error for all
/// four.
pub mod network_step {
    /// The resolver has no socket page to attach.
    pub const NO_SOCKET_PAGE: u8 = 1;
    /// The stack refused to open a socket.
    pub const OPEN: u8 = 2;
    /// The stack refused a send.
    pub const SEND: u8 = 3;
    /// The TCP connection to the name server was not established.
    pub const CONNECT: u8 = 4;
    /// The spawner started the resolver with a transport word that is neither `TRANSPORT_UDP` nor
    /// `TRANSPORT_TCP`. The resolver refuses it at start and answers every resolve with this step.
    pub const UNKNOWN_TRANSPORT: u8 = 5;
}

/// A resolve reply's first word, decoded: `status | detail << 8 | count << 16`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    /// One of [`status`].
    pub status: u8,
    /// What else the status carries: a reject code, a response code, a network step, or 0.
    pub detail: u8,
    /// How many addresses the resolver wrote at [`IPV4_ADDRESSES_OFFSET_BYTES`]: 0 unless the status is [`status::OK`].
    pub count: u8,
}

impl Outcome {
    /// A status with no detail and no addresses.
    pub const fn of(status: u8) -> Outcome {
        Outcome {
            status,
            detail: 0,
            count: 0,
        }
    }

    /// The reply word.
    pub const fn word(self) -> u64 {
        self.status as u64 | (self.detail as u64) << 8 | (self.count as u64) << 16
    }

    /// A reply word back to its fields. The resolver never sets the high 40 bits, so a word with any
    /// of them set is not its reply: it is the kernel's error from a `CALL` that failed (a negative
    /// number, read as an enormous one), and decodes to `None`. So does a word the resolver cannot
    /// send: a status the [`status`] module does not define, or a count above
    /// [`MAXIMUM_IPV4_ADDRESSES`]. The bound belongs here, where every client gets it.
    pub const fn from_word(word: u64) -> Option<Outcome> {
        if word >> 24 != 0 {
            return None;
        }
        let status = word as u8;
        let count = (word >> 16) as u8;
        if status > status::BAD_REQUEST || count as usize > MAXIMUM_IPV4_ADDRESSES {
            return None;
        }
        Some(Outcome {
            status,
            detail: (word >> 8) as u8,
            count,
        })
    }
}

// =================================================================================================
// The spawner's half: the grant table, its words and the reply to a control message.
// =================================================================================================

#[cfg(feature = "domain_name_resolution")]
use domain_name_stub_resolver::Name;

/// How many clients one resolver can hold grants for (see this module's BUGS).
#[cfg(feature = "domain_name_resolution")]
pub const MAXIMUM_GRANTS: usize = 8;

/// **The root zone as the wire spells it**: the empty text, which grants every name. A
/// configuration may spell it `.` for a reader (the installed-programs table does), and converts
/// before it grants; [`is_canonical_zone`] accepts this spelling and refuses `.`.
#[cfg(feature = "domain_name_resolution")]
pub const ROOT_ZONE: &str = "";

/// **Whether `zone` is spelled the one way a zone may be asked for or granted**: empty (the root
/// zone, any name), or labels of one to 63 bytes of `a`-`z`, `0`-`9` and `-`, joined by single
/// dots, with no dot at either end, at most [`MAXIMUM_NAME_TEXT_BYTES`] bytes in all. Lowercase
/// only, so `Example.net` and `example.net` cannot be two spellings of one ask. A program's
/// declared zones and a configuration's grants both hold to it, so what a program asks for and
/// what it is granted compare byte for byte.
#[cfg(feature = "domain_name_resolution")]
pub const fn is_canonical_zone(zone: &[u8]) -> bool {
    if zone.len() > MAXIMUM_NAME_TEXT_BYTES {
        return false;
    }
    let mut label = 0;
    let mut i = 0;
    while i < zone.len() {
        match zone[i] {
            b'.' => {
                if label == 0 {
                    return false;
                }
                label = 0;
            }
            b'a'..=b'z' | b'0'..=b'9' | b'-' => {
                label += 1;
                if label > 63 {
                    return false;
                }
            }
            _ => return false,
        }
        i += 1;
    }
    zone.is_empty() || label > 0
}

/// **The spawner grants a badge a zone.** A `SEND` or a `CALL` through the unbadged capability,
/// whose first word is a [`control_word`] and whose second carries up to eight bytes of the zone's
/// dotted text, little-endian. Offset 0 starts the zone afresh, so a re-grant replaces rather than
/// appends. The spawner `CALL`s the last piece of each grant, and the reply's first word says
/// whether the grant is in force ([`Outcome`], as described at [`refusal`]). Starting at 0x10 so
/// that no client opcode is ever also a control opcode.
#[cfg(feature = "domain_name_resolution")]
pub const OPERATION_GRANT: u64 = 0x10;
/// **The spawner withdraws a badge's grant.** A plain `SEND` or a `CALL` through the unbadged
/// capability, whose first word is a [`control_word`] naming the badge, with offset and total 0;
/// the second word is unused. A `CALL` is answered as a grant's last piece is ([`refusal`]). From
/// then on the badge is denied every name, the resolver gives up the page that badge attached, and
/// the window is free for the next grant. A spawner that outlives its clients sends one when each
/// client ends, which is what lets a resolver serve more than [`MAXIMUM_GRANTS`] clients in its
/// life.
#[cfg(feature = "domain_name_resolution")]
pub const OPERATION_FORGET: u64 = 0x11;

// A control opcode is never also a client's, so the resolver cannot read one as the other.
#[cfg(feature = "domain_name_resolution")]
const _: () =
    assert!(OPERATION_ATTACH_SHARED_PAGE < OPERATION_GRANT && OPERATION_RESOLVE < OPERATION_GRANT);

/// A control word: `operation << 56 | offset << 48 | total << 40 | badge`, the badge in the low 32
/// bits. `offset` and `total` are bytes of the zone's text.
#[cfg(feature = "domain_name_resolution")]
pub const fn control_word(operation: u64, offset: u8, total: u8, badge: u32) -> u64 {
    (operation << 56) | ((offset as u64) << 48) | ((total as u64) << 40) | badge as u64
}

/// A control word's `(operation, offset, total, badge)`.
#[cfg(feature = "domain_name_resolution")]
pub const fn control_fields(first_word: u64) -> (u64, u8, u8, u32) {
    (
        first_word >> 56,
        (first_word >> 48) as u8,
        (first_word >> 40) as u8,
        (first_word & 0xffff_ffff) as u32,
    )
}

/// **Why a control message was refused**: the detail byte of the reply to a control `CALL` whose
/// status is [`status::BAD_REQUEST`]. The reply to a control `CALL` is an [`Outcome`] word, packed
/// exactly as a resolve reply's first word, with a count of 0 and a second word of 0. Its status is
/// [`status::OK`] when the message was accepted (a piece taken, a grant in force, a grant
/// withdrawn), or [`status::BAD_REQUEST`] with one of these in the detail byte when it was refused.
/// No other status answers a control message. The numbers are fixed: a new reason takes the next
/// one, and none is reused.
#[cfg(feature = "domain_name_resolution")]
pub mod refusal {
    /// The first word names an operation the spawner does not have.
    pub const UNKNOWN_OPERATION: u8 = 1;
    /// The message names badge 0, the spawner's own, which holds no grant.
    pub const BADGE_ZERO: u8 = 2;
    /// A piece arrived out of order, or a continuation for a grant nobody started.
    pub const OUT_OF_ORDER: u8 = 3;
    /// The zone is longer than a name can be.
    pub const TOO_LONG: u8 = 4;
    /// The zone's text is not a host name.
    pub const BAD_ZONE: u8 = 5;
    /// Every window already belongs to another badge.
    pub const FULL: u8 = 6;
    /// A forget for a badge that holds no window.
    pub const NO_SUCH_GRANT: u8 = 7;
}

/// Why [`Grants::check`] refused.
#[cfg(feature = "domain_name_resolution")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Denied {
    /// No grant was ever completed for this badge.
    NoGrant,
    /// The badge has a grant, and the name is not within its zone.
    OutsideZone,
}

/// What a control message did, for the resolver to ignore and a test to read.
#[cfg(feature = "domain_name_resolution")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// A piece of a grant was taken; more are due.
    Partial,
    /// The last piece arrived and the zone parsed: the badge's grant is in force in this window.
    Granted(usize),
    /// Refused, and the badge's grant (if this was a re-grant) is gone rather than half-written.
    Refused(Refusal),
    /// The badge's grant is withdrawn and this window is free: the resolver gives up whatever page
    /// is mapped there before another badge can be granted it.
    Forgotten(usize),
}

/// Why a control message was refused.
#[cfg(feature = "domain_name_resolution")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Not an operation the spawner has.
    UnknownOperation,
    /// Badge 0 is the spawner's own capability, so it cannot be granted anything.
    BadgeZero,
    /// A piece arrived out of order, or a continuation for a grant nobody started.
    OutOfOrder,
    /// The zone is longer than a name can be.
    TooLong,
    /// The zone's text is not a name `Name::from_dotted` accepts.
    BadZone,
    /// Every window already belongs to another badge.
    Full,
    /// A forget for a badge that holds no window.
    NoSuchGrant,
}

#[cfg(feature = "domain_name_resolution")]
impl Control {
    /// **The reply to a control `CALL`** that did this: [`status::OK`], or
    /// [`status::BAD_REQUEST`] with the [`Refusal`]'s code in the detail byte ([`refusal`]).
    pub const fn reply(self) -> Outcome {
        match self {
            Control::Refused(why) => Outcome {
                status: status::BAD_REQUEST,
                detail: why.code(),
                count: 0,
            },
            Control::Partial | Control::Granted(_) | Control::Forgotten(_) => {
                Outcome::of(status::OK)
            }
        }
    }
}

#[cfg(feature = "domain_name_resolution")]
impl Refusal {
    /// **This refusal's number on the wire**, one of [`refusal`].
    pub const fn code(self) -> u8 {
        match self {
            Refusal::UnknownOperation => refusal::UNKNOWN_OPERATION,
            Refusal::BadgeZero => refusal::BADGE_ZERO,
            Refusal::OutOfOrder => refusal::OUT_OF_ORDER,
            Refusal::TooLong => refusal::TOO_LONG,
            Refusal::BadZone => refusal::BAD_ZONE,
            Refusal::Full => refusal::FULL,
            Refusal::NoSuchGrant => refusal::NO_SUCH_GRANT,
        }
    }

    /// **The refusal a number on the wire names**, or `None` for a number [`refusal`] does not
    /// have.
    pub const fn from_code(code: u8) -> Option<Refusal> {
        Some(match code {
            refusal::UNKNOWN_OPERATION => Refusal::UnknownOperation,
            refusal::BADGE_ZERO => Refusal::BadgeZero,
            refusal::OUT_OF_ORDER => Refusal::OutOfOrder,
            refusal::TOO_LONG => Refusal::TooLong,
            refusal::BAD_ZONE => Refusal::BadZone,
            refusal::FULL => Refusal::Full,
            refusal::NO_SUCH_GRANT => Refusal::NoSuchGrant,
            _ => return None,
        })
    }
}

/// **What the resolver answered a control `CALL`**, from the reply's first word: `Ok` when the
/// message was accepted, `Err(Some(why))` when it was refused, and `Err(None)` for a word that is
/// no control reply (a `CALL` the kernel failed, or a status or detail the contract does not
/// have). A spawner treats both errors alike: the badge holds no grant.
#[cfg(feature = "domain_name_resolution")]
pub const fn control_answer(word: u64) -> Result<(), Option<Refusal>> {
    match Outcome::from_word(word) {
        Some(Outcome {
            status: status::OK,
            detail: 0,
            count: 0,
        }) => Ok(()),
        Some(Outcome {
            status: status::BAD_REQUEST,
            detail,
            count: 0,
        }) => Err(Refusal::from_code(detail)),
        _ => Err(None),
    }
}

#[cfg(feature = "domain_name_resolution")]
#[derive(Clone, Copy)]
struct Entry {
    /// 0 for a free entry: no client's badge is 0.
    badge: u32,
    /// In force only when `complete`.
    zone: Name,
    complete: bool,
    /// The zone's text so far, while the spawner's messages arrive.
    text: [u8; MAXIMUM_NAME_FIELD_BYTES],
    text_bytes_received: u8,
    text_bytes_total: u8,
}

#[cfg(feature = "domain_name_resolution")]
impl Entry {
    const FREE: Entry = Entry {
        badge: 0,
        zone: Name::root(),
        complete: false,
        text: [0; MAXIMUM_NAME_FIELD_BYTES],
        text_bytes_received: 0,
        text_bytes_total: 0,
    };
}

/// The badge, the zone as dotted text (as `Name` prints it), whether it is in force, and how much
/// of a grant in progress has arrived. The text buffer itself is left out: its bytes past the
/// count are stale.
#[cfg(feature = "domain_name_resolution")]
impl core::fmt::Debug for Entry {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Entry")
            .field("badge", &self.badge)
            .field("zone", &self.zone)
            .field("complete", &self.complete)
            .field("text_bytes_received", &self.text_bytes_received)
            .field("text_bytes_total", &self.text_bytes_total)
            .finish()
    }
}

/// **Which badge may resolve which zone**, and which window its page lives in.
///
/// An entry's index is its client's window, fixed for the resolver's life (see this module's
/// BUGS), so the resolver maps a client's page at the same place every time and a re-grant does
/// not move it. Every `usize` the table hands back ([`Control::Granted`],
/// [`Control::Forgotten`], [`Grants::check`], [`Grants::granted`]) is that window, below
/// [`MAXIMUM_GRANTS`].
///
/// # Examples
///
/// A spawner grants badge 7 the zone `example.test`:
///
/// ```
/// use domain_name_stub_resolver::Name;
/// use moho_abi::domain_name_resolution::{Denied, Grants, grant_messages};
///
/// let mut grants = Grants::new();
/// for (first_word, second_word) in grant_messages(7, b"example.test").unwrap() {
///     grants.control(first_word, second_word);
/// }
/// let asked = Name::from_dotted("packages.example.test").unwrap();
/// assert!(grants.check(7, &asked).is_ok());
/// let elsewhere = Name::from_dotted("evilexample.test").unwrap();
/// assert_eq!(grants.check(7, &elsewhere), Err(Denied::OutsideZone));
/// assert_eq!(grants.check(8, &asked), Err(Denied::NoGrant));
/// ```
#[cfg(feature = "domain_name_resolution")]
#[derive(Debug)]
pub struct Grants {
    entries: [Entry; MAXIMUM_GRANTS],
}

#[cfg(feature = "domain_name_resolution")]
impl Default for Grants {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "domain_name_resolution")]
impl Grants {
    /// No grants: every badge is denied.
    pub const fn new() -> Grants {
        Grants {
            entries: [Entry::FREE; MAXIMUM_GRANTS],
        }
    }

    /// **Take one control message from the spawner.** The caller has already established that it
    /// arrived with badge 0; this reads only the words.
    pub fn control(&mut self, first_word: u64, second_word: u64) -> Control {
        let (operation, offset, total, badge) = control_fields(first_word);
        if operation == OPERATION_FORGET {
            return self.forget(badge);
        }
        if operation != OPERATION_GRANT {
            return Control::Refused(Refusal::UnknownOperation);
        }
        if badge == 0 {
            return Control::Refused(Refusal::BadgeZero);
        }
        if total as usize > MAXIMUM_NAME_FIELD_BYTES {
            return self.refuse(badge, Refusal::TooLong);
        }
        let at = match self.position(badge) {
            Some(at) => at,
            None if offset == 0 => match self.entries.iter().position(|e| e.badge == 0) {
                Some(free) => free,
                None => return Control::Refused(Refusal::Full),
            },
            None => return Control::Refused(Refusal::OutOfOrder),
        };
        let e = &mut self.entries[at];
        if offset == 0 {
            // A fresh grant, or a re-grant: the old zone stops applying now, not when the new one
            // completes, so there is never a moment where a half-sent zone is in force.
            e.badge = badge;
            e.complete = false;
            e.text_bytes_received = 0;
            e.text_bytes_total = total;
        } else if e.complete || offset != e.text_bytes_received || total != e.text_bytes_total {
            return self.refuse(badge, Refusal::OutOfOrder);
        }
        // An entry's bytes received never pass its total: a fresh grant starts at 0, a later piece
        // is taken only at exactly the count received so far, and a piece adds at most what is
        // still due. So the subtraction never wraps, and `start + n` is at most the total, which
        // the length check above holds to the buffer's size. The Kani harness in `verification`
        // checks it.
        let bytes = second_word.to_le_bytes();
        let n = (e.text_bytes_total - e.text_bytes_received).min(8) as usize;
        let start = e.text_bytes_received as usize;
        // A byte at a time rather than `copy_from_slice`: Kani models a copy of a length it does
        // not know as one copy into the whole table, and that ran past the proof's memory fence
        // even for a single message, where this loop proves in under a minute.
        for (i, &byte) in bytes[..n].iter().enumerate() {
            e.text[start + i] = byte;
        }
        e.text_bytes_received += n as u8;
        if e.text_bytes_received < e.text_bytes_total {
            return Control::Partial;
        }
        let zone = core::str::from_utf8(&e.text[..e.text_bytes_received as usize])
            .ok()
            .and_then(|text| Name::from_dotted(text).ok());
        match zone {
            Some(zone) => {
                e.zone = zone;
                e.complete = true;
                Control::Granted(at)
            }
            None => self.refuse(badge, Refusal::BadZone),
        }
    }

    /// **May `badge` ask about `name`?** The window its page is in, or why not.
    pub fn check(&self, badge: u32, name: &Name) -> Result<usize, Denied> {
        let at = self.granted(badge).ok_or(Denied::NoGrant)?;
        if name.is_within(&self.entries[at].zone) {
            Ok(at)
        } else {
            Err(Denied::OutsideZone)
        }
    }

    /// The window of `badge`'s grant, if one is in force. Where its page goes when it attaches one.
    pub fn granted(&self, badge: u32) -> Option<usize> {
        self.position(badge).filter(|&at| self.entries[at].complete)
    }

    fn position(&self, badge: u32) -> Option<usize> {
        if badge == 0 {
            return None;
        }
        self.entries.iter().position(|e| e.badge == badge)
    }

    /// Withdraw `badge`'s grant, complete or half-sent, and free its window.
    fn forget(&mut self, badge: u32) -> Control {
        if badge == 0 {
            return Control::Refused(Refusal::BadgeZero);
        }
        match self.position(badge) {
            Some(at) => {
                self.entries[at] = Entry::FREE;
                Control::Forgotten(at)
            }
            None => Control::Refused(Refusal::NoSuchGrant),
        }
    }

    /// A refused grant leaves nothing behind: the badge keeps its window (it is still the badge's,
    /// see this module's BUGS), and has no zone.
    fn refuse(&mut self, badge: u32, why: Refusal) -> Control {
        if let Some(at) = self.position(badge) {
            let e = &mut self.entries[at];
            e.complete = false;
            e.text_bytes_received = 0;
            e.text_bytes_total = 0;
        }
        Control::Refused(why)
    }
}

// =================================================================================================
// The resolver's endowment.
// =================================================================================================

/// **What the resolver is told at spawn**, in its three start words. Which name server to ask is
/// the spawner's decision, made from the DHCP lease (`moho_abi::socket::lease`) or from a
/// configuration, never the resolver's, the way the network time client is told its server.
#[cfg(feature = "domain_name_resolution")]
pub mod endowment {
    /// Ask over UDP, and again over TCP when the reply comes back truncated (`RFC 1035` and
    /// `RFC 7766`'s ordinary behavior).
    pub const TRANSPORT_UDP: u64 = 0;
    /// Ask over TCP only (`RFC 7766` lets a stub resolver do this). For a name server that does not
    /// answer UDP at all, which is the QEMU runners' peer: slirp forwards only TCP to a host
    /// process.
    pub const TRANSPORT_TCP: u64 = 1;

    /// The first start word: the name server's IPv4 address, big-endian in the low 32 bits, the
    /// format `moho_abi::socket::lease::ipv4_to_word` reports a lease's name server in.
    pub const fn server(octets: [u8; 4]) -> u64 {
        u32::from_be_bytes(octets) as u64
    }

    /// The first start word back to an address.
    pub const fn server_octets(word: u64) -> [u8; 4] {
        (word as u32).to_be_bytes()
    }

    /// The second start word: the name server's port and the transport.
    pub const fn port_and_transport(port: u16, transport: u64) -> u64 {
        port as u64 | transport << 16
    }

    /// Whether a transport word is one this contract defines, `TRANSPORT_UDP` or `TRANSPORT_TCP`.
    /// The resolver refuses any other word at start.
    pub const fn is_known_transport(transport: u64) -> bool {
        transport == TRANSPORT_UDP || transport == TRANSPORT_TCP
    }

    /// The second start word's `(port, transport)`.
    pub const fn port_and_transport_fields(word: u64) -> (u16, u64) {
        (word as u16, word >> 16)
    }

    /// **Slot 4: the resolver's own address space, `WRITE`**, so a forget can `UNMAP` the page the
    /// forgotten badge attached, as a network stack gives up a closed socket's page through
    /// `moho_abi::socket::stack_slots::OWN_ADDRESS_SPACE_SLOT`. Slots 0 to 3 are the resolver's own
    /// business, set by the resolver program; this one is here because the program that spawns the
    /// resolver and the test harness that spawns it both place it. Provisional.
    pub const OWN_SPACE_SLOT: u64 = 4;
}

// =================================================================================================
// The messages a holder of the resolver sends.
// =================================================================================================

/// The [`OPERATION_GRANT`] messages that grant `badge` the zone `zone` (dotted text, a trailing dot
/// allowed; empty for the root, which is every name). `None` when the badge is 0, which is the
/// spawner's own, or the text is longer than [`MAXIMUM_NAME_FIELD_BYTES`].
#[cfg(feature = "domain_name_resolution")]
pub fn grant_messages(badge: u32, zone: &[u8]) -> Option<impl Iterator<Item = (u64, u64)> + '_> {
    if badge == 0 || zone.len() > MAXIMUM_NAME_FIELD_BYTES {
        return None;
    }
    let total = zone.len() as u8;
    // `max(1)` so the root (no bytes) is still one message: a zero-length grant is a grant.
    let messages = zone.len().div_ceil(8).max(1);
    Some((0..messages).map(move |i| {
        let start = i * 8;
        // `start` is below the length, or 0 for the root, so the slice is always in range.
        let part = &zone[start..];
        let n = part.len().min(8);
        let mut bytes = [0u8; 8];
        bytes[..n].copy_from_slice(&part[..n]);
        (
            control_word(OPERATION_GRANT, start as u8, total, badge),
            u64::from_le_bytes(bytes),
        )
    }))
}

/// The [`OPERATION_FORGET`] message that withdraws `badge`'s grant: the control word, and an unused
/// second word. `None` for badge 0, the spawner's own, which holds no grant to withdraw.
#[cfg(feature = "domain_name_resolution")]
pub const fn forget_message(badge: u32) -> Option<(u64, u64)> {
    if badge == 0 {
        return None;
    }
    Some((control_word(OPERATION_FORGET, 0, 0, badge), 0))
}

/// A stable small number for each `domain_name_stub_resolver::ReplyError`, the detail of a
/// [`status::REFUSED`]: which check refused the reply, so that a forged answer and a broken server
/// are not one word.
#[cfg(feature = "domain_name_resolution")]
pub const fn reject_code(reject: domain_name_stub_resolver::ReplyError) -> u8 {
    use domain_name_stub_resolver::ReplyError;
    match reject {
        ReplyError::Malformed(_) => 1,
        ReplyError::NotAResponse => 2,
        ReplyError::IdMismatch => 3,
        ReplyError::Truncated => 4,
        ReplyError::QuestionMismatch => 5,
        ReplyError::NoSuchName => 6,
        ReplyError::ServerError { .. } => 7,
        ReplyError::ChainTooLong => 8,
        ReplyError::NoRecord => 9,
    }
}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(kani)]
mod verification;
