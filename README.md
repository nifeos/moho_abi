# moho_abi

[![check](https://github.com/nifeos/moho_abi/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/nifeos/moho_abi/actions/workflows/ci.yml?query=branch%3Amain)
[![proofs](https://github.com/nifeos/moho_abi/actions/workflows/proofs.yml/badge.svg?branch=main)](https://github.com/nifeos/moho_abi/actions/workflows/proofs.yml?query=branch%3Amain)
[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](https://github.com/nifeos/moho_abi#license)
[![minimum Rust version](https://img.shields.io/badge/rust-1.88%2B-blue.svg)](https://github.com/nifeos/moho_abi/blob/main/Cargo.toml)

The application binary interface (ABI) between a program and a capability kernel. It holds the five
system call numbers, the method number of every operation on every kind of capability, the error
codes, the rights bits, the shapes of the replies and the user address-space layout. It also holds
the contracts between programs that ride beside that boundary, each a module with its own id and
version. The table below lists them, including the Universal Serial Bus (USB) transfer interface.
The crate is `no_std`: its core has no runtime dependencies, and the default `domain_name_resolution`
module depends on `domain_name_stub_resolver`. It carries the constants, helpers, writers, readers
and tests that keep one definition across the system call boundary. It is unpublished
(`publish = false`), so it has no crates.io or docs.rs page; `cargo doc --open` builds the
documentation.

## The contract

- The five system calls are `SYSTEM_CALL_EXIT` (0), `SYSTEM_CALL_YIELD` (1), `SYSTEM_CALL_INVOKE` (2),
  `SYSTEM_CALL_CAPABILITY_DELETE` (3) and `SYSTEM_CALL_EXIT_THREAD` (4). Everything else is
  `invoke(capability, method, argument_0, argument_1, argument_2)`, which acts on a capability the caller holds in its own
  table. Adding an operation is a new method, never a new system call.
- The trap moves six words in each direction. The crate root's table names the register that
  holds each word on aarch64, riscv64 and `x86_64`: the system call number, then the slot, the method
  and the arguments. Word 0 returns a result or a negative `Error`.
- Every method constant says what it takes, what it returns, the right it needs and its refusals.
  The table below lists the modules.
- A method number is its object's kind in bits 15 to 8 and its index in bits 7 to 0, so no two
  methods share a number. A method of one kind invoked on another answers `WrongObject`. A method
  number no object defines, an undefined system call number, a bit a method's words do not define,
  or a value outside an enumerated word's list, faults the caller with `fault::EVENT_ARGUMENT`.
  `system_call` lists the defined bits and values of each word. On a refusal, the words after the
  error are zero.
- `Error` is `#[repr(i64)]`, from `NoSuchSlot` (-1) to `SlotOccupied` (-20). No kernel
  answers `BadMethod` (-5) or `BadSystemCall` (-6), and no code ever takes -12 to -15 again. Each variant says
  when the kernel answers it. `NoSuchSlot` (nothing there) and `Gone` (it was there and is gone) are
  different facts on purpose. `NotSupervised` deliberately does not tell "gone" from "not yours".
- Rights are five bits (`READ`, `WRITE`, `GRANT`, `ENUMERATE`, `BIND`) that only ever narrow on
  delegation. `ALL` and `SPEND_ONLY` are the two useful masks.
- A capability table has `CAPABILITY_TABLE_SLOTS` (64) slots, and `fault::FAULT_RENDEZVOUS_SLOT`
  derives from that number, so changing it is an ABI change.
- `VERSION` (2.0) is one word for the whole surface, and `INTERFACE_ID` (1) names this interface
  in a program's declaration of what it links. The word holds two parts: `VERSION_BREAKING` (2)
  in the high 16 bits and `VERSION_ADDITIONS` (0) in the low 16. A program runs on a kernel whose
  breaking part equals its own and whose additions part is at least as large, and the ABI never
  dual-serves. A change that alters or removes a public number moves the breaking part in the
  same pull request, and a new number moves only the additions part. A retired number stays in
  the crate as reserved and is never reused; the console's `WRITE` is one, and a test holds it.
- `layout` is the user address-space layout: eight bands that tile the low 2 GiB of every
  process, the same on all three architectures, and the fixed addresses inside them. Those are the
  image base, the stack top, the startup page, the initial ramdisk and the current-CPU page.
  A program writes its own fixed addresses as `Band::page` or `Band::window`, which stop the build
  on an address outside the band, and holds the windows one process maps apart with
  `assert_disjoint`. A band, `PAGE_BYTES` or a fixed address that moves raises the breaking part;
  a new fixed window inside a band raises the additions part. Retired interface id 2 is never
  reused.
- `program_argument` is the argument page: one read-only 4 KiB page that carries a program's argv
  as length-prefixed bytes. Whoever spawns the program writes it with `PageBuilder`, and the
  program's runtime reads it with `ArgumentPage`. The builder refuses an argument that does not
  fit whole, and the reader refuses a page that does not parse with the check it failed, never
  reading it as a partial argv. It keeps its own `INTERFACE_ID` (18) and `VERSION` (2.0), which
  the crate's `VERSION` does not cover, and pins its numbers in its own tests. A test holds every
  interface id the crate carries distinct. `ArgumentPage::from_pointer` is the crate's one
  `unsafe` function: the caller promises that the pointer names a mapped page.
- `block_roster` is the page that lists the attached block devices: one party writes it once, at
  wiring time, with `write`, and other programs map it read-only and read it with `Roster::read`.
  It is a shared page, not a message protocol: holding the page tells a program that a device
  exists without letting it touch the device. The reader
  refuses a page that does not parse, and tells a roster of another version from a foreign page.
  Like the argument page, it keeps its own `INTERFACE_ID` (5) and `VERSION` (1.0), which the
  crate's `VERSION` does not cover, and pins them in its own tests.
- `environment` is the read-only page that carries a process's time zone (`TZ`), locale (`LANG`)
  and terminal type (`TERM`): settings that change how a program shows text, and never what it may
  run or reach. The starter writes it with `PageBuilder`, and the process's start-up code reads it
  with `ConfigurationView::read`, or through `ConfigurationPage` when it holds only a pointer to
  the mapped page. A value reaches the page only as a member of a closed list in
  `environment::domain`: the writer refuses anything else, and the reader answers only a member,
  so a page another writer produced cannot hand a program an arbitrary string. The reader refuses
  a page without the magic, and tells a page of another version from a foreign one. It keeps its
  own `INTERFACE_ID` (13) and `VERSION` (1.0), which cover the 107-byte layout and the three
  lists, so a new list member raises the breaking part.
  `ConfigurationPage::new` is `unsafe`: the caller promises that the pointer names a mapped page.
- `byte_sink` is one framing for "write these bytes there", so a terminal, a file and a pipe can sit
  behind one capability slot. A sink is a rendezvous that grants the write right and nothing else.
  A writer sends up to sixteen bytes a message in the three message registers and gets no reply.
  A writer packs its bytes
  with `pack` or `pack_chunks` and ends the stream with one end-of-stream message, and a sink
  decodes each message with `Message::decode`, which refuses anything the framing does not define
  and names why. `classify` tells a delivered message from a missing sink and from a destroyed
  one by the return of the send. It keeps its own `INTERFACE_ID` (6) and `VERSION` (1.0), which the
  crate's `VERSION` does not cover, and pins them in its own tests.
- `clock` is the wall-clock page, the propose protocol, and the policy a proposal must meet.
  Wall-clock time is the monotonic counter plus an offset, so stepping the clock cannot disturb a
  monotonic instant. `ClockPage` reads without waiting on a writer, and `ClockWriter` publishes
  under a claim word. A request the service cannot decode is refused with a `service_error` code. It
  keeps its own `INTERFACE_ID` (8) and `VERSION` (1.0), which the crate's `VERSION` does not cover,
  and pins them in its own tests. It exists only where the target has 64-bit atomics.
- `entropy` is the words a client and an entropy service exchange to move random bytes, at most
  eight in a reply. A client builds a request with `request`, or runs the whole loop with
  `fill_with`, which refuses a partial answer. A service reads the request with `Request::decode`
  and answers a refusal with the `service_error` code `DecodeError::code` names. A count of zero
  is `NO_ENTROPY`: the service never pads or repeats an answer. Before it serves, it reports
  `READY` on a readiness endpoint, only after a first draw that is neither all zero nor, from
  eight bytes up, one value repeated. It keeps its own `INTERFACE_ID` (12) and `VERSION` (2.0),
  which the crate's `VERSION` does not cover.
- `terminal` is the words a terminal's clients, input driver and supervisor exchange. A request's
  first word carries an `Operation` and a count, each `Badge` allows the operations `admits`
  names, and the supervisor's swap messages are here too. `Request::decode` refuses an unknown
  operation first. A refusal is a `service_error` code in `r0`: `InvalidInput`, `PermissionDenied`,
  `BadState` for the wrong mode or `Busy` for a second parked read. It keeps its own
  `INTERFACE_ID` (25) and `VERSION` (2.0).
- `universal_serial_bus_transfer` lets a USB class driver move bytes through the
  controller's owner on declared slots.
- `counter_frequency` is the page that says how many counter ticks make a second, on the two
  architectures with no register that does. `build_page` makes its sixteen bytes and refuses a rate
  outside the band `is_plausible` accepts; a writer with no believable rate writes
  `UNKNOWN_RATE_PAGE`. `CounterFrequencyPage::read` decodes the bytes and refuses an unknown rate,
  a page of another version and a rate outside the band apart. `CounterFrequencyPage::new` is
  unsafe, names the page at the fixed address, and exists only on `x86_64` and `riscv64`.
  `TickScale` turns ticks into nanoseconds without a division. The module keeps its own
  `INTERFACE_ID` (9) and `VERSION` (1.0), which cover the layout, the band and both addresses.
- `machine_statistics` is the read-only page in which a kernel keeps its machine-wide counters:
  physical frames, and per cpu the ticks spent busy and idle, the context switches, the interrupts
  taken and the run queue. `build_header` makes the header a writer puts in a fresh frame, and
  `Snapshot::from_words` reads a page from its words, refusing a missing magic as `ReadError::Unknown`
  and another version digit as `ReadError::OtherVersion`. `Snapshot::read` and `atomic_word` take a
  pointer to the page's atomic words, and `Snapshot::read_mapped` reads the page at
  `PAGE_VIRTUAL_ADDRESS`. The words are read one at a time and are not consistent with each other.
  It keeps its own `INTERFACE_ID` (4) and `VERSION` (1.0), which cover the layout and the fixed
  address and which the crate's `VERSION` does not cover. It needs 64-bit atomics and a
  64-bit pointer.
- `domain_name_resolution` is the contract between a confined name resolver, the program that
  spawns it and the clients that ask it for Internet Protocol version 4 (IPv4) addresses. The
  spawner grants each client a zone, a client attaches one page and writes a host name into it, and
  the resolver answers only for names inside that zone. `Grants` holds the zones, `grant_messages`
  builds the grant words, `Outcome` decodes a reply, and `is_canonical_zone` checks the strict
  spelling a declaration may use. It keeps its own `INTERFACE_ID` (11) and `VERSION` (1.0), which
  the crate's `VERSION` does not cover. The module is on by default through the
  `domain_name_resolution` feature, and its one dependency is `domain_name_stub_resolver`, whose
  `Name` a zone is. [docs/domain-name-resolution.md](docs/domain-name-resolution.md) has the
  sequence, the page and the reply.
- `capability_manifest_note` is the ELF (Executable and Linkable Format) note a program carries to
  ask for authority: memory, a file, a directory, the clock, the network and resolver
  zones. `moho_abi::carry!`, `moho_abi::carry_subtree_grants!` and
  `moho_abi::carry_owner_grants!` place the note, and `decode` and its siblings read it strictly:
  within one version, one manifest has one encoding, and version 3 with service byte 0 repeats
  an earlier spelling. It keeps interface id 7 and `NOTE_SET_VERSION` 1, covers four note
  types `MANIFEST` 1, `SUBTREE_GRANTS` 2, `VERBS` 3 and `OWNER_GRANTS` 5 with `OWNER_GRANTS_VERSION`
  1, behind the
  `domain_name_resolution` feature.
  [docs/capability-manifest-note.md](docs/capability-manifest-note.md) has the layouts and the
  proofs.
- `grant` is what a program declares it can receive, as types: a `Manifest` names each grant, and
  the slot numbers say where the program finds each capability its spawner endows it with. A
  spawner endows from a manifest, a command-line planner checks a line against one, and the
  program reads its slots from the same numbers, so none of the three keeps a copy that could
  drift. `narrow_by_verb` narrows a manifest to what one verb needs. It keeps its own
  `INTERFACE_ID` (17) and `VERSION` (2.0).
- `current_cpu` (64-bit atomics only), `socket`, `program_start`, `blank_disk` and
  `jh7110_clock_and_reset` keep their own `INTERFACE_ID` (10, 19, 20, 16 and 24) and `VERSION`.
  `partition_type` has no version: its values never change.
- The crate's tests pin every number as a literal, and a test counts the public numbers to see that
  the pinned lists name each one. Changing a number fails the tests until its pinned line changes
  with it. `pinned-at-version-<N>.txt` records every pinned line of the system call surface and
  `layout` at breaking part `N`, so a changed pinned line fails until the breaking part moves and a
  new record joins it. The set that makes breaking part 2 is not whole yet, so its record is not
  written. No such record holds a contract module's pins.
- `version-table.txt` records the table a compiled program depends on, with its digest and the
  version pair it stood at. The table holds the error codes, the services' refusal codes, the
  layout's bands and windows, and each call's defined words, answer words and rights. It also holds
  every number the system call surface and `layout` pin, outside the modules built only with the
  `unstable` feature. A test rebuilds the table and fails when it differs from the record at the
  same pair, naming the part the difference owes: a change or removal owes the breaking part and an
  addition the additions part. A re-pin that moves no part states its reason in the record.

| module | what it holds |
|---|---|
| `rendezvous`, `reply` | send, receive, call, reap, survey and badge; the one-shot answer |
| `memory_region`, `usage`, `object_type` | retype, split, destroy and usage; which figure to ask for; what a page becomes |
| `page_frame`, `address_space`, `address_wait` | map, revoke and slice; map, list, unmap, wait and wake; the address wait flags |
| `thread_control_block`, `process`, `fault`, `survey` | threads and processes; the death message; the survey records |
| `notification`, `timer`, `interrupt`, `cycle_counter` | doorbells, deadlines, interrupts and what a cycle read counts |
| `virtual_io`, `uart`, `port_range`, `reboot`, `console` | device, console and machine methods, and the ring layout a virtio queue uses (`console` holds one reserved number; `reboot` is built only with the `unstable` feature) |
| `layout` | the bands of a process's address space, its fixed addresses, checked windows and `check_image` |
| `program_argument` | the argument page: its layout, `PageBuilder`, `ArgumentPage` and their errors |
| `block_roster` | the block device roster: its layout, `Device`, `Transport`, `write`, `Roster` and their errors |
| `environment` | the environment page: its layout, the closed lists in `domain`, `PageBuilder`, `ConfigurationView`, `ConfigurationPage` and their errors |
| `byte_sink` | the byte-sink framing: the first word's fields, `Operation`, `Kind`, `Severity`, `pack`, `pack_chunks`, `Message::decode`, `classify` and their errors |
| `clock` | on a target with 64-bit atomics only, the wall-clock page: its layout, `State`, `ClockPage`, `ClockWriter`, `Reading`, the propose words in `Operation` and `Status`, and `policy` |
| `entropy` | the entropy service: `request`, `Request`, `reply`, `fill_with`, the readiness words, `Readiness`, `Step` and their errors |
| `counter_frequency` | the counter frequency page: its layout and addresses, `is_plausible`, `build_page`, `CounterFrequencyPage`, `TickScale` and their errors |
| `grant` | the grant declarations: `Manifest` and the types of its fields, the slot numbers, `Verb`, `ManifestAuthorities`, `narrow_by_verb`, `page_verb` and their errors; `rm_options` and `rm_report` |
| `interfaces_note` | the interfaces note and its decoder |
| `served_versions` | each contract's answer to operation 0: the versions a server serves |
| `blank_disk` | the blank test disk: its size, partitions and names, and the file made on it |
| `terminal` | the terminal's words: `Operation`, `Request::decode`, `Badge`, `admits`, `ReplyFlags`, `Control`, `StartFlags`, `Note` and the byte packing |
| `universal_serial_bus_transfer` | slots, ring entries, calls and the control allow-list |
| `audio_output` | the audio output interface's words |
| `graphics` | the graphics interface's words: a surface's size, a rectangle to flush and the pixel's layout |
| `compositor` | the compositor interface: the doorbell's words, the control, window list and input ring pages |
| `jh7110_clock_and_reset` | the JH7110 clock and reset interface's words |
| `partition_type` | the data and boot slot partition type identifiers, each a `u128` read as printed |
| `block` | the block protocol: `Operation`, `request`, `Request::decode` and their errors |
| `file_system` | the file protocol, its limits, and the submodules `directory`, `verb`, `directory_entry`, `volume_statistics` and `extended_attribute` |
| `current_cpu` | with 64-bit atomics only, the current-CPU page, `build_page`, `publish` and `CurrentCpuPage` |
| `socket` | the socket protocol's words, port grants and shared frame |
| `program_start` | how a program starts |
| `machine_statistics` | with 64-bit atomics and a 64-bit pointer only, the machine statistics page: its layout and address, `build_header`, `Snapshot`, `Cpu`, `atomic_word`, `word` and their errors |
| `domain_name_resolution` | the name resolution contract: `Grants`, `grant_messages`, the resolve and control words, `Outcome`, the page layout and the resolver's start words |
| `capability_manifest_note` | the manifest note: `OWNER`, the four note types, `decode`, `zones`, `decode_verbs`, `decode_owner_grants`, the `moho_abi::carry!` macros and their errors |
| `service_error` | the codes a service refuses a request with, in `-256..=-4095` apart from the kernel's `Error`, and their decoder |

## EXAMPLES

```rust
use moho_abi::{Error, SYSTEM_CALL_EXIT, SYSTEM_CALL_INVOKE, SYSTEM_CALL_YIELD, rendezvous};

assert_eq!([SYSTEM_CALL_EXIT, SYSTEM_CALL_YIELD, SYSTEM_CALL_INVOKE], [0, 1, 2]);
// Sending on a rendezvous is a method number, not a system call number. Its high byte names the
// kind of object it acts on.
assert_eq!(rendezvous::SEND, 0x0100);
// Errors are negative, and "empty slot" is not "gone".
assert_eq!(Error::NoSuchSlot as i64, -1);
assert_ne!(Error::NoSuchSlot, Error::Gone);
```

## What is proven

The pinned-values tests carry the compatibility claim for every number. Kani harnesses check
every module with a `verification.rs`, and loom models check the orderings of `clock`.
[docs/proofs.md](docs/proofs.md) states what each module's harnesses prove and what no proof
covers. The loom models run with `RUSTFLAGS="--cfg loom" cargo test --release clock`.

Install Kani once with `cargo install --locked kani-verifier` and `cargo kani setup` (which
installs Kani's own nightly toolchain, so allow disk space for it), then run `cargo kani`. Plain
`cargo kani` runs the 121 harnesses one at a time, takes about an hour on a shared 80-core host, and
peaks at about 6.3 gigabytes of memory. The environment page's accessor harness and the grant declarations'
option-set harness take about six minutes each. CI splits the harnesses over three shards, keeping
the three named in `.github/kani-harness-apart` apart so at most one shares a proof job.
One harness runs alone with
`cargo kani --harness layout::verification::check_image_places_exactly_what_the_image_band_holds --exact`.
A passing run prints `Complete - 121 successfully verified harnesses, 0 failures, 121 total.` as its last line.
Before it, an `unstable feature` warning, a line `Failed Checks: This is a placeholder message` under a
harness that expects a panic, and an `internal error: entered unreachable code` description are
all normal. These lines repeat many times in the output, and only the final summary counts.

Each harness has a patch in `falsifications/` that plants the defect it catches. Apply one, run
its harness and see it fail, then revert it:

```sh
git apply falsifications/layout.verification.overlaps_is_true_exactly_when_two_windows_share_a_byte.patch
cargo kani --harness layout::verification::overlaps_is_true_exactly_when_two_windows_share_a_byte --exact
git apply -R falsifications/layout.verification.overlaps_is_true_exactly_when_two_windows_share_a_byte.patch
```

## Building and testing

Install Rust with rustup (the installer at https://sh.rustup.rs) and a C linker such as `cc`; on
Ubuntu, `apt-get install build-essential` installs one.

```sh
cargo test
rustup target add x86_64-unknown-none aarch64-unknown-none-softfloat riscv64imac-unknown-none-elf
cargo build --lib --target x86_64-unknown-none   # and the other two targets
```

The block roster's reader and writer have fuzz targets in `fuzz/`, and so do the file protocol's
walkers over a directory listing, an attribute listing and an attribute store, and the store's
edits. So do the interfaces note's decoder, the USB transfer words, the audio output words, the
graphics words, compositor words, the resolver's grant table over arbitrary control messages, and
the manifest note's manifest, verb-table and subtree-grants decoders. It is a workspace of its own
that `cargo test` never builds. They need the nightly toolchain (`rustup toolchain install nightly`)
and `cargo-fuzz` (`cargo install cargo-fuzz`), and `fuzz/seeds/` holds the inputs they start from:

```sh
mkdir -p fuzz/corpus/block_roster_read
cargo +nightly fuzz run block_roster_read fuzz/corpus/block_roster_read fuzz/seeds/block_roster_read
```

No scheduled run fuzzes them in this repository. The weekly run is opt-in for a whole crate, and
only a crate with no `unsafe` code opts in, which this one is not.

## BUGS

The known bugs are listed in [docs/bugs.md](docs/bugs.md).

## Minimum Rust version

Rust 1.88. With that toolchain installed (`rustup toolchain install 1.88`), `cargo +1.88 test`
checks it.

## License

Licensed under either of MIT (LICENSE-MIT) or Apache-2.0 (LICENSE-APACHE), at your option.
