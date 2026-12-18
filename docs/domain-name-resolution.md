# The name resolution contract

`moho_abi::domain_name_resolution` holds what a confined name resolver, the program that spawns it
and the clients that ask it agree on. The resolver is a program of its own: it holds the one
capability that can reach a name server, and it answers a client only for names inside the zone its
spawner granted that client. [The module](../src/domain_name_resolution.rs) holds the words each
party sends, the page a name and its addresses cross in, and the grant table the resolver judges
each name against. All three parties link one definition, so they cannot drift.

The acronyms, once: the Domain Name System (DNS) maps names to Internet Protocol version 4 (IPv4)
addresses, and the Internet standard `RFC 1035` sets its format. A name server answers over the
User Datagram Protocol (UDP) or the Transmission Control Protocol (TCP). An answer carries its time
to live, the number of seconds a client may keep it, and `NXDOMAIN` is a server's answer that a
name does not exist. A spawner learns which name server to use from a Dynamic Host Configuration
Protocol (DHCP) lease.

## The three parties

```text
  spawner ──unbadged capability──┐     (GRANT: badge B may resolve names in zone Z)
                                 ▼
  client ──capability, badge B──► resolver ──socket──► network stack ──► a name server
  (ATTACH a page, then RESOLVE)
```

The spawner holds the one unbadged capability to the resolver's endpoint. It gives each client a
copy carrying that client's badge. The resolver reads only badge 0's messages as grants, so a
client cannot widen its own grant.

## The sequence

1. The spawner grants badge B a zone with `grant_messages(B, zone)`. A zone's text travels eight
   bytes per message, after a `control_word` that names the operation, the offset, the total length
   and the badge. The spawner `CALL`s the last piece, and the reply says whether the grant is in
   force (below).
2. The client delegates one writable page with `OPERATION_ATTACH_SHARED_PAGE`. The resolver maps it
   in the window the badge's grant names, or deletes it when the badge holds no grant.
3. The client writes a host name at `NAME_OFFSET_BYTES` and `CALL`s `request(OPERATION_RESOLVE)`
   with the name's length as the second word.
4. The resolver checks the name against the badge's zone (`Grants::check`). Only then does it ask
   the name server. It writes the addresses into the page and replies.
5. When a client ends, the spawner sends `forget_message(B)`. The badge then gets a denial for every
   name, the resolver gives up its page, and the window serves the next grant.

## The page

| bytes | field | written by |
|---|---|---|
| `NAME_OFFSET_BYTES` (0) | the host name, dotted ASCII, at most `MAXIMUM_NAME_FIELD_BYTES` (254) bytes, a trailing dot included | the client |
| `IPV4_ADDRESSES_OFFSET_BYTES` (0x100) | up to `MAXIMUM_IPV4_ADDRESSES` (8) IPv4 addresses, four bytes each, in the name server's order | the resolver |

## The reply

A resolve's reply is two words. The first is an `Outcome`: `status | detail << 8 | count << 16`.
The second is the answer's time to live in seconds. Each `status` is a distinct reason, because "no
such name" is a different fact from "you may not ask":

- `OK`: `count` addresses are in the page.
- `DENIED`: the badge holds no grant, or the name is outside its zone. Nothing went to the network.
- `NO_SUCH_NAME`, `REFUSED`, `NO_ANSWER`, `SERVER_ERROR`: what the name server said, or did not.
- `BAD_NAME`, `NOT_ATTACHED`, `NO_ENTROPY`, `NETWORK`, `BAD_REQUEST`: what stopped the resolver
  before it could ask. `NETWORK`'s detail byte is a `network_step`, among them `UNKNOWN_TRANSPORT`,
  which answers every resolve when the spawner started the resolver with a transport other than
  `TRANSPORT_UDP` or `TRANSPORT_TCP`.

`Outcome::from_word` refuses a word the resolver never sends, such as a failed `CALL`'s negative
error. A control `CALL` also gets an `Outcome` reply: `OK` when the resolver accepts the message, or
`BAD_REQUEST` with a `refusal` number in the detail byte. `control_answer` decodes it.

## Zone spelling: two tiers

The resolver compares a zone label by label (`Name::is_within`). Granted `example.test`, a client
may ask about `packages.example.test` and not about `evilexample.test`. One host name is an exact
grant. The root zone, `ROOT_ZONE`, is the empty text and grants every name.

The strict tier, `is_canonical_zone`, states what a configuration or a program's declaration may
write: lowercase letters, digits and hyphens in labels of 1 to 63 bytes, joined by single dots,
with no dot at either end, and the root as the empty text. So two declarations of one zone are the
same bytes. A configuration that wants a visible root may write `.` and convert it to `ROOT_ZONE`
before it grants.

The grant table accepts the loose tier on the wire: any text `Name::from_dotted` accepts,
uppercase, `_` and a trailing dot included, compared without regard to case. So the table grants
some zones a declaration may not spell. That is deliberate: the table judges names, and the strict
tier compares what the program asked with what the spawner granted.

## EXAMPLES

```rust
use domain_name_stub_resolver::Name;
use moho_abi::domain_name_resolution::{Denied, Grants, grant_messages};

// A spawner grants badge 7 the zone `example.test`.
let mut grants = Grants::new();
for (first_word, second_word) in grant_messages(7, b"example.test").unwrap() {
    grants.control(first_word, second_word);
}
let asked = Name::from_dotted("packages.example.test").unwrap();
assert!(grants.check(7, &asked).is_ok());
let elsewhere = Name::from_dotted("evilexample.test").unwrap();
assert_eq!(grants.check(7, &elsewhere), Err(Denied::OutsideZone));
assert_eq!(grants.check(8, &asked), Err(Denied::NoGrant));
```

## Names

The module name `domain_name_resolution` and its Cargo feature are provisional. Names the crate's
review package marked provisional stay provisional until a names round: `MAXIMUM_NAME_TEXT_BYTES`,
`MAXIMUM_NAME_FIELD_BYTES`, `MAXIMUM_IPV4_ADDRESSES`, `IPV4_ADDRESSES_OFFSET_BYTES`,
`OPERATION_VERSION_QUERY`, `MAXIMUM_GRANTS`, `ROOT_ZONE`, `is_canonical_zone`, `OPERATION_GRANT`,
`OPERATION_FORGET`, `control_word`, `control_fields`, `control_answer`, `Control::reply`,
`Refusal::code`, `Refusal::from_code`, the `refusal` numbers, `network_step`, `is_known_transport`
and `OWN_SPACE_SLOT`.

The architect's 2026-11-14, 19 and 20 rulings ratified the name of the folded crate
`domain_name_resolution_contract`, `INTERFACE_ID`, `VERSION`, `NAME_OFFSET_BYTES`,
`OPERATION_ATTACH_SHARED_PAGE` and `network_step::UNKNOWN_TRANSPORT`, and the parameter and field
renames.

## What the proofs cover

Two Kani harnesses check the grant table, and [proofs.md](proofs.md) states what each one proves:
that no run of two control messages panics and that a badge holds a grant only after a `Granted`,
and that one message that carries a whole zone is a grant or a refusal. The real name parse has its
own proof in `domain_name_stub_resolver`.
