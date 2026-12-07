# moho_abi

[![check](https://github.com/nifeos/moho_abi/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/nifeos/moho_abi/actions/workflows/ci.yml?query=branch%3Amain)
[![proofs](https://github.com/nifeos/moho_abi/actions/workflows/proofs.yml/badge.svg?branch=main)](https://github.com/nifeos/moho_abi/actions/workflows/proofs.yml?query=branch%3Amain)
[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](https://github.com/nifeos/moho_abi#license)
[![minimum Rust version](https://img.shields.io/badge/rust-1.88%2B-blue.svg)](https://github.com/nifeos/moho_abi/blob/main/Cargo.toml)

The application binary interface (ABI) between a program and a capability kernel. It holds the five
system call numbers, the method number of every operation on every kind of capability, the error
codes, the rights bits, the shapes of the replies and the user address-space layout. It also holds
the contracts between programs that ride beside that boundary, each a module with its own id and
version. They are the argument page, the block roster, the environment page, the byte-sink framing,
the wall-clock page, the entropy service, the counter frequency page, the grant declarations, the
blank test disk, the block protocol and the file protocol. The
crate is `no_std` with no runtime dependencies, and carries constants, a handful of `const fn`
helpers, the writer and reader of each page and message, and tests. A kernel and the programs that run on it share this one
definition, so a number cannot mean two things on the two sides of the system call boundary.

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
  a new fixed window inside a band raises the additions part. Interface id 2 named the layout
  before this crate held it, is retired and is never reused.
- `program_argument` is the argument page: one read-only 4 KiB page that carries a program's argv
  as length-prefixed bytes. Whoever spawns the program writes it with `PageBuilder`, and the
  program's runtime reads it with `ArgumentPage`. The builder refuses an argument that does not
  fit whole, and the reader refuses a page that does not parse with the check it failed, never
  reading it as a partial argv. It is a contract, not part of the system call surface: it keeps
  its own `INTERFACE_ID` (18) and `VERSION` (2.0), which the crate's `VERSION` does not cover. It
  pins its numbers, sizes and magic in its own tests and nowhere else. A test holds every
  interface id the crate carries distinct. `ArgumentPage::from_pointer` is the crate's one
  `unsafe` function: the caller promises that the pointer names a mapped page.
- `block_roster` is the page that lists the attached block devices: one party writes it once, at
  wiring time, with `write`, and other programs map it read-only and read it with `Roster::read`.
  It is a shared page, not a message protocol: there is no request and no reply, and holding the
  page tells a program that a device exists without letting it touch the device. The reader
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
  own `INTERFACE_ID` (13) and `VERSION` (1.0), which cover the 107-byte layout, the magic, the
  three field widths and the three lists, so a new list member raises the breaking part.
  `ConfigurationPage::new` is `unsafe`: the caller promises that the pointer names a mapped page.
- `byte_sink` is one framing for "write these bytes there", so a terminal, a file and a pipe can sit
  behind one capability slot. A sink is a rendezvous that grants the write right and nothing else.
  A writer sends up to sixteen bytes a message in the three message registers and gets no reply.
  The first word carries an opcode, a body kind, a severity and a count. A writer packs its bytes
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
  eight in a reply. A client builds a request with `request` and reads a reply with
  `delivered_bytes` and `copy_delivered_bytes`, or runs the whole loop with `fill_with`, which
  refuses a partial answer. A service reads the request with `Request::decode`, which refuses an
  unknown operation first, then a reserved bit, then a count out of range, and answers a refusal
  with the `service_error` code `DecodeError::code` names. A count of zero is `NO_ENTROPY`: the
  service never pads, repeats an answer or substitutes a pseudo-random stand-in. Before it serves,
  it reports on a readiness endpoint the word `readiness` builds, which is `READY` only after a
  first draw that is neither all zero nor, from eight bytes up, one value repeated. It keeps its
  own `INTERFACE_ID` (12) and `VERSION` (1.0), which the crate's `VERSION` does not cover, and pins
  them in its own tests.
- `counter_frequency` is the page that says how many counter ticks make a second, on the two
  architectures with no register that does. `build_page` makes its sixteen bytes and refuses a rate
  outside the band `is_plausible` accepts; a writer with no believable rate writes
  `UNKNOWN_RATE_PAGE`. `CounterFrequencyPage::read` decodes the bytes and refuses an unknown rate,
  a page of another version and a rate outside the band apart. `CounterFrequencyPage::new` is
  unsafe, names the page at the fixed address, and exists only on `x86_64` and `riscv64`. A writer zeroes the rest of the frame, a reader
  ignores it, and defining a field there raises the breaking part of the version. `TickScale` turns ticks into
  nanoseconds without a division. The module keeps its own `INTERFACE_ID` (9) and `VERSION` (1.0),
  which covers the layout, the band and both addresses and which the crate's `VERSION` does not
  cover, and pins them in its own tests.
- `grant` is what a program declares it can receive, as types: a `Manifest` names each grant, and
  the slot numbers say where the program finds each capability its spawner endows it with. A
  spawner endows from a manifest, a command-line planner checks a line against one, and the
  program reads its slots from the same numbers, so none of the three keeps a copy that could
  drift. `narrow_by_verb` narrows a manifest to what one verb needs, so `list` and `install` can
  be one program that holds different authority per line, and an empty verb table grants nothing a
  verb chooses. It keeps its own `INTERFACE_ID` (17) and
  `VERSION` (1.0), which the crate's `VERSION` does not cover, and pins its numbers in its own tests.
- `block` is the block protocol between a filesystem server and a block server: `READ`, `WRITE`,
  `GET_SIZE_BYTES`, `FLUSH` and `GET_LOGICAL_BLOCK_BYTES`, in blocks of 4096 bytes, up to sixteen a
  request. It keeps its own `INTERFACE_ID` (14) and `VERSION` (1.0).
- `file_system` is the file protocol between a client and the filesystem server. The endpoint a
  client holds is a directory capability, and every name resolves relative to a handle under it, so
  there is no global namespace and no absolute path. Its `request` builders refuse a value a field
  cannot hold. `Request::decode` refuses an unknown operation first, then a set reserved bit, then
  a length past the channel, and `DecodeError::code` names the `service_error` code a server
  answers: `UnknownOperation` for the first and `InvalidInput` for the others. `directory` is the
  rights ladder, whose `Rights::attenuate` is one bitwise AND, so no child carries more than its
  parent, and `explain`, a fact-only sentence for each code. `verb` declares each request's
  argument shape and the rights a server demands, once. `directory_entry`, `volume_statistics`
  and `extended_attribute` are the encodings, and every encoder takes the output buffer last.
  What one system's caretakers agree on at start is no part of either interface. The module keeps
  its own `INTERFACE_ID` (15) and `VERSION` (2.0).
- `blank_disk` keeps its own `INTERFACE_ID` (16) and `VERSION` (1). `partition_type` has no
  version, since its values never change.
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
| `blank_disk` | the blank test disk: its size, partitions and names, and the file made on it |
| `partition_type` | the data and boot slot partition type identifiers, each a `u128` read as printed |
| `block` | the block protocol: `Operation`, `request`, `Request::decode` and their errors, and the block and transfer sizes |
| `file_system` | the file protocol: `Operation`, `request`, `Request::decode` and their errors, the transfer limits, and the submodules `directory`, `verb`, `directory_entry`, `volume_statistics` and `extended_attribute` |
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
`layout`, `program_argument`, `block_roster`, `environment`, `byte_sink`, `clock`, `entropy`,
`counter_frequency`, `grant`, `block` and `file_system`, and loom models check the orderings of `clock`. [docs/proofs.md](docs/proofs.md) states what each module's
harnesses prove and what no proof covers. A harness lives in its module's `verification.rs`, and
the loom models run with `RUSTFLAGS="--cfg loom" cargo test --release clock`.

Install Kani once with `cargo install --locked kani-verifier` and `cargo kani setup`, then run
`cargo kani`. All seventy-one harnesses finish in about eighteen minutes on a shared 80-core host.
The environment page's accessor harness and the grant declarations' option-set harness take about
six minutes each, and the second sets the peak memory of about 6.3 gigabytes. One harness runs alone with
`cargo kani --harness layout::verification::check_image_places_exactly_what_the_image_band_holds --exact`.
A passing run prints `Complete - 71 successfully verified harnesses, 0 failures, 71 total.` as its last line.
Before it, an `unstable feature` warning, a line `Failed Checks: This is a placeholder message` under a
harness that expects a panic, and an `internal error: entered unreachable code` description are
all normal; only the final summary counts.

Each harness has a patch in `falsifications/` that plants the defect it catches. Apply one, run
its harness and see it fail, then revert it:

```sh
git apply falsifications/layout.verification.overlaps_is_true_exactly_when_two_windows_share_a_byte.patch
cargo kani --harness layout::verification::overlaps_is_true_exactly_when_two_windows_share_a_byte --exact
git apply -R falsifications/layout.verification.overlaps_is_true_exactly_when_two_windows_share_a_byte.patch
```

## Building and testing

```sh
cargo test
rustup target add x86_64-unknown-none aarch64-unknown-none-softfloat riscv64imac-unknown-none-elf
cargo build --lib --target x86_64-unknown-none   # and the other two targets
```

The block roster's reader and writer have fuzz targets in `fuzz/`, and so do the file protocol's
walkers over a directory listing, an attribute listing and an attribute store, and the store's
edits. It is a workspace of its own that `cargo test` never builds. They need nightly and `cargo-fuzz`, and `fuzz/seeds/` holds the inputs
they start from:

```sh
mkdir -p fuzz/corpus/block_roster_read
cargo +nightly fuzz run block_roster_read fuzz/corpus/block_roster_read fuzz/seeds/block_roster_read
```

No scheduled run fuzzes them in this repository. The weekly run is opt-in for a whole crate, and
only a crate with no `unsafe` code opts in, which this one is not.

## BUGS

- `layout`: the layout never moves, so there is no address-space layout randomization.
- `layout`: the compiler checks a pair page against its band, not against other pair pages; a
  program with several holds them apart with `assert_disjoint` itself.
- `program_argument`: a secret on a command line is plain bytes on the page.
- `program_argument`: damage to `count` and `total` together can read as a shorter argv, since the
  page carries no checksum.
- `file_system`: `GET_VOLUME_STATISTICS` answers about the whole image, never a subtree. Its free
  count is a forecast, not a reservation, because the store's `StorageFull` at write time decides.
  Two subtrees on one image can signal through it.
- `file_system`: `SYNC` syncs the whole device and does not fence. A write and a sync issued at once
  on two handles have no order.
- `file_system`: the verb table does not make the caretakers interchangeable. What each one
  attenuates to stays hand-written.
- `file_system`: `directory::explain` renders `Unsupported` as the attribute sentence, though the
  block protocol answers the same code when a device cannot flush.
- A contract module's pinned numbers are not tied to its own `VERSION`: a number changed
  together with its pinned line passes the tests although the module's `VERSION` stayed. Only
  review catches it, until each contract has a record of its own like `pinned-at-version-<N>.txt`.
- `program_argument`: the round-trip proof fixes the argument lengths at three and two bytes and
  leaves the bytes symbolic, since with symbolic lengths over the whole 4,096-byte page the solver
  ran out of memory. The tests cover other lengths, the empty argument included.
- `block_roster`: `write` is machine-checked on pages of up to three entries (40 bytes) only. Its
  indexing on a longer page rests on `entry_capacity`, which the proofs cover at every length, and
  on the tests.
- `block_roster`: the 4,096-byte `read` harness holds the entries at zero, since no entry's
  contents decide an index. The 40-byte harness covers arbitrary entry contents.
- `environment`: the lists are short on purpose, not the Internet Assigned Numbers Authority
  (IANA), glibc or terminfo databases, which would be a dependency decision. A zone, locale or
  terminal type missing from them enters through a pull request that names the real entry, and
  raises the breaking part of the module's `VERSION` and the magic's digit.
- `environment`: a lookup is exact, so a loose spelling such as `utc` or `en_US.utf8` is refused.
  `KNOWN_LOCALES` spells the codeset `UTF-8`, as glibc's `LANG` does, while `locale -a` prints
  `utf8`; nobody has verified whether `setlocale` treats the two alike.
- `byte_sink`: the contract has no operation that asks a sink for its version. A sink is one-way,
  so a program declares `INTERFACE_ID` and `VERSION` where its parent starts it, and whoever wires
  it compares them.
- `clock`: a writer stopped while it holds the claim blocks every later `publish` until something
  clears the claim; `try_publish` gives up instead. Readers keep reading the last publish. Nothing
  here clears a claim it did not take, except `initialize`, which a restarted sole writer calls.
- `entropy`: an all-zero first draw, or one of eight or more equal bytes, is read as a dead device.
  Both are wrong only with a negligible probability, and the safe way round. A shorter draw is not
  judged for repeats.
- `entropy`: no test of the source runs after bring-up; a continuous health test is undecided.
- `entropy`: no request carries `VERSION`, so a client of another version is not refused at bind.
- `counter_frequency`: the page carries one number for the life of a process, so it cannot express
  a counter whose rate changes, and a later, better number cannot reach a process that has read it.
- `counter_frequency`: a process with no mapping at the fixed address faults when it reads the page.
- `rendezvous::RECEIVE`: `x0` is the sender's own word, so a negative word equal to an `Error` code reads as that error.
- `rendezvous::RECEIVE_CAPABILITY`: a death read here loses the faulting `pc`.
- `rendezvous::RECEIVE_CAPABILITY`: a delegation passes the `NO_CAPABILITY` guard.
- `rendezvous::REAP`: `NotPermitted` has a second, unmeasured cause.
- `memory_region::USAGE`: a subtree record walks the whole region table under the region lock.
- `usage`: notification and timer objects have no record, so the object rows under-count.
- `grant`: the slot numbers are one layout, fixed in this module. A system that places
  capabilities elsewhere needs its own copy, and its programs cannot share a binary with this
  one's.
- `grant`: `WordGrant::rights` and `IndexStoreDeclaration::rights` spell the filesystem rights as
  numbers (enumerate 1, read 2, write 4, create 8, descend 32), because this crate holds no
  filesystem contract. A consumer that links both pins the two together in its own tests.
- `grant`: a `Manifest` has no default, so every declaration spells out every field. That is
  deliberate: a new field is a compile error at each program, never a silent grant.

## Minimum Rust version

Rust 1.88. With that toolchain installed (`rustup toolchain install 1.88`), `cargo +1.88 test`
checks it.

## License

Licensed under either of MIT (LICENSE-MIT) or Apache-2.0 (LICENSE-APACHE), at your option.
