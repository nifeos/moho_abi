# The manifest note

`moho_abi::capability_manifest_note` holds the Executable and Linkable Format (ELF) note a program
carries to ask for authority, the compile-time encoder that writes it and the strict decoder that
reads it. The module allocates nothing and holds no `unsafe` code of its own. [The module
source](../src/capability_manifest_note.rs) carries the layouts and the one-encoding rule.

In a capability system a program starts with nothing, and something has to decide what to hand it:
a memory grant, a file, a directory, the clock, the network. A manifest note is the program's own
statement of what it needs, kept inside the executable behind a `PT_NOTE` program header. It sits in
the bytes a loader hashes, so the request cannot change without the digest changing. The program
states its needs as a constant `moho_abi::grant::Manifest`. The `moho_abi::carry!` macro has the
compiler encode that constant into the note, and a loader or a shell decodes the note before it
grants anything. Nothing in a note grants authority: it is a request, and the reader decides.

The module makes one claim, within one descriptor version: **one manifest has one encoding.** What
the encoder of that version accepts into a program's bytes, the reader accepts, and what the reader
refuses, the compiler refuses. A version 3 descriptor with a service byte of 0 also spells an
unserviced manifest that version 1 or 2 spells, so uniqueness does not hold across versions; BUGS
records that. Two readers cannot disagree about what a note of one version meant, and a program
cannot ship a note its own readers will refuse.

## What it does

A manifest note is an ordinary ELF note. Its header is the three 4-byte words `namesz`, `descsz` and
`type`, then the owner string `OWNER` and its terminating null (NUL) byte, padded to 8 bytes, then
the descriptor. The owner string is the name of the operating system that defines these notes, as
`FreeBSD`, `GNU` and `FDO` name the owners of theirs. The owner numbers note types, so the four
types below collide with no one else's. The `moho_abi::interfaces_note` module's note, which lists
the binary interfaces a program links (type 4), has the same owner and header, and this module's
tests hold the two to the same bytes.

| type | constant | carried by | descriptor |
|---|---|---|---|
| 1 | `MANIFEST` | every program that asks for authority | a manifest, in one of three versions |
| 2 | `SUBTREE_GRANTS` | a file server that enforces subtree grants itself | a version word, then the scope crate it enforces them through |
| 3 | `VERBS` | a program whose words after its name each get their own grants | a sorted table of verbs and the grants each one is given |
| 5 | `OWNER_GRANTS` | a program that asks for an owner-granted field | a version word, a flag byte and the index store's rights |

Every descriptor opens with a little-endian version word. A reader refuses a version it does not
know (`Error::UnknownVersion`) and never skips past one, because a later version may mean a request
the reader would grant wrongly.

### The manifest descriptor, three versions

Version 1 (`BARE_VERSION`) is exactly `DESCRIPTOR_BYTES` (56) bytes: the version word, then one
byte or one 8-byte word per field of `moho_abi::grant::Manifest`, at fixed offsets. The module
documentation (`cargo doc --open`) gives every offset and value.

Version 2 (`ZONED_VERSION`) is version 1's 56 bytes with `2` in the version word, then the resolver
zones the program asks for: a count from 1 to `MAXIMUM_ZONES` (8), then each zone as a length byte
and that many bytes of dotted lowercase American Standard Code for Information Interchange (ASCII)
text, at most `MAXIMUM_ZONE_BYTES` (253). A length of 0 is the root zone. The caller passes the
zones sorted, each once; the encoder asserts that order and refuses any other. Within version 2,
one request has one spelling: a manifest that asks for no zone is refused, because version 1 (and
version 3 with service byte 0) spells it.

Version 3 (`SERVICED_VERSION`) is version 2's layout with the count allowed to be 0 and one more
byte after the zones: `1` when the program asks to run as a service, else `0`. It exists beside
version 2, not in place of it, so the notes of programs already built keep their bytes: a manifest
that asks for zones and no service is still version 2, and its digest does not change. The service
ask is the one thing only version 3 can say. A version 3 descriptor with a service byte of 0 is
accepted too, a second spelling of an unserviced manifest; BUGS records it.

### The owner-grants note

Seven authorities have no byte in the manifest descriptor: `reboot`, `sync`, `installer`, `catalog`,
`index_store`, `activation_directory` and `console_input`. They travel in the `OWNER_GRANTS` note of
their own, version 1's six-byte descriptor: a version word, a flag byte with bit 0 `reboot`, bit 1
`sync`, bit 2 `installer`, bit 3 `catalog`, bit 4 `activation_directory` and bit 5 `console_input`,
and an index-store rights byte (`0` forbidden, `1` read only, `2` read and write). Descriptor
versions 1 to 3 of `MANIFEST` stay as they were, and a program that asks for none of these carries no
`OWNER_GRANTS` note. The decoder refuses a descriptor whose flags and rights are all zero, so one set of asks
has one encoding.

### The verb table

A `VERBS` descriptor is a version word, a count word and `count` records of `VERB_RECORD_BYTES` (20)
bytes each. A record holds the verb, zero-padded, then the bits of the grants the table gives that verb,
then two zero bytes. The caller passes the records sorted by the verb's bytes, each verb once;
`encode_verbs` asserts that order and refuses any other, which is what makes one table one encoding
and what lets `Verbs::grants_for` search it. A table holds at most
`MAXIMUM_VERBS` (256) verbs: room for a program the size of git, which has 175 subcommands in
2.56.0, and a bound on how much a malformed count can make a reader walk.

## Examples

Encode a manifest at compile time and read it back:

```rust
use moho_abi::capability_manifest_note::{
    DESCRIPTOR_BYTES, Error, asks_service, decode, encode, encode_zoned, zones,
    zoned_descriptor_size_bytes,
};
use moho_abi::grant::{
    DirectoryGrantDeclaration, FileGrantDeclaration, IndexStoreDeclaration, InputDeclaration,
    Manifest, MemoryGrantDeclaration, NO_SHORT_OPTIONS, OutputDeclaration,
    ProgramArgumentDeclaration, StartupContract,
};

// What the program asks for: bytes out, between 4 and 64 pages of memory, and the clock. Every
// field is stated, and the ones it does not ask for are forbidden or false.
const ASKS: Manifest = Manifest {
    program_argument: ProgramArgumentDeclaration::Forbidden,
    memory_grant: MemoryGrantDeclaration::Required { minimum_pages: 4, maximum_pages: 64 },
    file: FileGrantDeclaration::Forbidden,
    directory: DirectoryGrantDeclaration::Forbidden,
    short_options: NO_SHORT_OPTIONS,
    output: OutputDeclaration::Bytes,
    input: InputDeclaration::Forbidden,
    reports: true,
    interruptible: false,
    clock: true,
    domain: false,
    configuration: false,
    entropy: false,
    network: false,
    machine_statistics: false,
    reboot: false,
    sync: false,
    installer: false,
    catalog: false,
    index_store: IndexStoreDeclaration::Forbidden,
    activation_directory: false,
    console_input: false,
    startup: StartupContract::Native,
};

// The compiler builds the descriptor. A manifest with no spelling fails the build here.
const DESCRIPTOR: [u8; DESCRIPTOR_BYTES] = encode(&ASKS);
assert_eq!(decode(&DESCRIPTOR), Ok(ASKS));

// A later version is refused, not skipped.
let mut later = DESCRIPTOR;
later[0] = 4;
assert_eq!(decode(&later), Err(Error::UnknownVersion));

// The same ask with two resolver zones: the root and one domain, sorted.
const ZONES: &[&str] = &["", "example.net"];
const ZONED: [u8; zoned_descriptor_size_bytes(ZONES)] = encode_zoned(&ASKS, ZONES);
assert_eq!(decode(&ZONED), Ok(ASKS));
let asked: Vec<&[u8]> = zones(&ZONED).unwrap().iter().collect();
assert_eq!(asked, [b"".as_slice(), b"example.net"]);
assert_eq!(asks_service(&ZONED), Ok(false));
```

Carry the note in a program, with one line at module scope:

```rust,ignore
moho_abi::carry!(ASKS);
moho_abi::carry!(ASKS, zones = &["", "example.net"]);
moho_abi::carry!(ASKS, service = true);
moho_abi::carry!(ASKS, zones = &["example.net"], service = true);
```

Use one form. Two calls in one module fail to compile because the static item name repeats; two
calls in separate modules are not yet refused, and BUGS records that. The macro places a `Note`,
`ZonedNote` or `ServicedNote` in a named section of the program's data. A program that asks for an
owner-granted field adds `moho_abi::carry_owner_grants!(ASKS)` beside it, which places an
`OwnerGrantsNote`. Rust emits them as ordinary data sections, so the program's linker script must
put those sections in a `PT_NOTE` segment; the macro's source names the section. A build that cannot
use the macro can write `Note::of(&ASKS)` or `OwnerGrantsNote::of(&ASKS)` into an object file of its
own and link that.

To read a note, use any ELF reader to find the `PT_NOTE` entry whose owner is `OWNER` and whose type
is `MANIFEST`, then pass its descriptor to `decode`, `zones` and `asks_service`. A note of type
`VERBS` goes to `decode_verbs`, one of type `SUBTREE_GRANTS` to `decode_subtree_grants`, and one of
type `OWNER_GRANTS` to `decode_owner_grants`, whose fields merge into the manifest with
`OwnerGrants::merge`.

## What is proven

Kani, a model checker for Rust, proves these over every input in its bound:

- Whatever `decode` accepts as a version 1 descriptor, `encode` spells back byte for byte.
- Whatever `encode` builds from any manifest a version 1 descriptor can spell (with the
  owner-granted fields unset), `decode` reads back as the same manifest. The owner-granted fields
  travel in the separate `OWNER_GRANTS` note.
- `encode` refuses a memory grant whose minimum is above its maximum.
- `decode` never panics on any input up to one byte past version 1's length, nor `decode`, `zones`
  and `asks_service` through a version 2 or 3 descriptor of six zone layouts, at every length up to
  62 bytes.
- `grants_for` finds every verb `decode_verbs` accepts in a table of one or two verbs of one or two
  bytes, with the grants the table gives it.
- `decode_subtree_grants` never panics on any input up to one byte past its 8 bytes.

The seven harnesses live in `src/capability_manifest_note/verification.rs`, and
[docs/proofs.md](proofs.md) states their bounds and what no proof covers. Every harness carries a
falsification patch in `falsifications/`, a small defect that turns the harness red. Unit tests and
doctests cover the rest: the decoder refuses each way to respell a zoned descriptor, a cut descriptor of
every version is `Error::WrongLength`, and the encoders fail the build on a zone the resolver would
not spell and on an inverted memory grant.

## Running the proofs

Install Kani first: run `cargo install --locked kani-verifier --version 0.69.0`, then `cargo kani
setup`. Setup downloads a model checker and the Rust toolchain that Kani pins, so it needs
network access. Then run every harness:

```sh
cargo kani
```

To run one harness, give its full path, because `--exact` refuses a bare name:

```sh
cargo kani --harness capability_manifest_note::verification::decode_never_panics --exact
```

A passing run prints warnings that mean nothing, among them `Found the following unsupported
constructs` and many `aborting path on assume(false)` lines, which are paths Kani discards on
purpose. The answer is the last line, `Complete - N successfully verified harnesses, 0 failures, N
total.`, and `cargo kani` exits 0.

## Running one falsification patch

Each file in `falsifications/` applies a small defect that turns its harness red. Apply one,
confirm the proof fails, then undo it with the same patch reversed:

```sh
patch -p1 --no-backup-if-mismatch < falsifications/capability_manifest_note.verification.decode_never_panics.patch
cargo kani --harness capability_manifest_note::verification::decode_never_panics --exact
patch -R -p1 --no-backup-if-mismatch < falsifications/capability_manifest_note.verification.decode_never_panics.patch
```

The failing run reports the failed check and ends with `Complete - 0 successfully verified
harnesses, 1 failures, 1 total.`, and `cargo kani` exits 1. Each patch's opening lines name the
defect and the check it expects to fail.

## BUGS

- `llvm-objcopy --add-section` makes no program header, so a note added to a finished binary that
  way is not in a `PT_NOTE` and no reader finds it. A build that cannot use `moho_abi::carry!` must
  link an object that holds the note.
- Changing a manifest means relinking the program, and the program's digest changes with it. That is
  the cost of keeping the request inside the hashed bytes.
- Kani's bound stops short of the longest zoned descriptor. Unit tests and fuzzing cover the zone
  walk past one zone, not a proof.
- Version 3 with a service byte of 0 is a second accepted spelling of an unserviced manifest that
  version 1 or 2 also spells. One encoding holds within a descriptor version, not across versions.
- Two calls of a carry macro in one module fail to compile because the static item name repeats.
  Two calls in separate modules both compile and emit two notes, which no reader here refuses.
- Ruling 03a (the version becomes `1 << 16`, with every other contract) and ruling 03e (fallible
  readers as associated functions or `TryFrom`, which take up the `OwnerGrants` fields under the
  decoded-input accessor rule and move them behind accessors) are follow-up work here.
  The architect waived ruling 03b's wait for 03a and 03e with nifeos/nife#5018 on 2026-12-18.
  [docs/bugs.md](bugs.md) records them with the module's other known bugs.
