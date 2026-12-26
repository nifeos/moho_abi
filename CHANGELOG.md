# Changelog

Dates are UTC. One line per release, what changed and why, so a reader of the diff has the
sentence beside it.

## Unreleased

- Build `machine_statistics` only on a target with a 64-bit pointer as well as 64-bit atomics.
  The page's fixed address is a `u64` that must fit a pointer, so a 32-bit target with 64-bit
  atomics refused to compile `mapped_page` (nifeos/moho_abi#114).
- Fix `audio_output::Format::write_bytes` to return `None` when a frame count's byte size does not
  fit `usize` or exceeds `TRANSFER_BYTES`, so a 32-bit caller never sees a panic or a wrapped count
  (nifeos/moho_abi#117).

## 0.1.0-pre.4

- Breaking: add `process::CAPABILITY_INSERT` (`0x0601`), which puts a capability into the table a
  process's threads share, for a holder of `BIND` on the process, and answers its key.
  `thread_control_block::CONFIGURE` refuses with `WrongState` to join a thread whose own table is
  not empty, `thread_control_block::CAPABILITY_INSERT` refuses with `WrongState` a thread that has
  joined a process, and `memory_region::RETYPE_OBJECT` of a `PROCESS` leaves the address space
  capability with the caller.
- Pin `memory_address_kinds` at its release tag `v0.1.0-pre.1` and `domain_name_stub_resolver` at
  `v0.1.0-pre.4` in place of commits. Cargo reads a `tag` and a `rev` as two sources, so a caller
  that pins either by `rev` must name the same tag.

## 0.1.0-pre.3

- Add the `compositor` module, the interface between a program with a window and the compositor. Its
  doorbell takes `HELLO` and `COMMIT`, and it lays out the control page, the window list page and
  the input ring page. Its interface id is 31 and its version 1.0, which the crate's `VERSION` does
  not cover.
- Add the `graphics` module, the graphics interface between a program that draws and the driver of a
  display. `DIMENSIONS` asks the surface's size and `FLUSH` shows one rectangle of it; no width or
  height is a constant of the interface. Its interface id is 30 and its version 1.0, which the
  crate's `VERSION` does not cover.
- Breaking: give every virtual address the crate passes the type
  `memory_address_kinds::VirtualCpuAddress` in place of `u64`, so that a physical address or a
  device's address cannot take its place. It covers the typed calls (`map`, `map_into`, `unmap`,
  `address_wait`, `address_wake`, `configure`, `set_thread_pointer`, and `address_space::list`'s
  cursor and answers), the bands, windows and addresses of `layout`, and the fixed page addresses of
  `counter_frequency`, `current_cpu`, `grant` and `machine_statistics`. A caller wraps with
  `VirtualCpuAddress::new` and unwraps with `get`. The crate now depends on `memory_address_kinds`.
  No number on the wire changes, so no `VERSION` does (nifeos/nife#5110).
- Add the `capability_manifest_note` module, the manifest note a program carries to ask for
  authority, folded from its own crate. Interface id 7, `NOTE_SET_VERSION` 1 and the four note types
  stay; rulings 03a and 03e follow (nifeos/nife#5018).
- Add the `domain_name_resolution` module, the contract between a confined name resolver, the
  program that spawns it and the clients that ask it for Internet Protocol version 4 (IPv4)
  addresses, folded in from `domain_name_resolution_contract`. It keeps interface id 11 and version
  1.0 with `VERSION` as `1 << 16`, per ruling 03a, which the crate's `VERSION` does not cover. The grant table holds a zone as a
  `domain_name_stub_resolver::Name`, so the module sits behind the default
  `domain_name_resolution` feature; the standard library's copy of the wire half takes no
  dependency. Rulings 03c, 03d and 03e are follow-up work on this module (nifeos/nife#5017).
- Add the `machine_statistics` module, the read-only page in which a kernel keeps its machine-wide
  counters, folded from its own crate so the kernel and every reader share this crate. It keeps its
  interface id 4, its magic `MACHSTA1` and its version 1.0, which the crate's `VERSION` does not
  cover. Like `clock` and `current_cpu`, it exists only where the target has 64-bit atomics.
- `rendezvous::RECEIVE_CAPABILITY` answers a sixth word: `x5` is the sender's word 2 when the
  message carried no capability and `x4` is 0, and 0 in every other case. A plain `SEND` received
  this way kept only two of its three data words, and a death message lost its program counter; both
  now arrive whole (nifeos/nife#4889, ruled 2026-12-14 UTC). `x5` was never written for this method
  before, and a caller passes 0 there, so `x0` to `x4` read as they did. The typed call answers
  `[u64; 6]`. The version stays 2.0 because 2.0 has not shipped.
- Remove `grant::Manifest::job_budget`, `grant::SHARE_SLOT` and `grant::ManifestAuthorities::SHARE`,
  so the grant interface's `VERSION` is 2.0 (`2 << 16`). A program saw what its session had spent
  through an `ENUMERATE` view of the shell's job budget at slot 12. Since nifeos/nife#4838 the
  `free` and `slabtop` programs read a session ledger page instead, and nothing else used the view
  (nifeos/nife#4784, fork 7, ruled 2026-12-12 UTC). Bit 6 of `ManifestAuthorities` names no
  authority: `from_bits` and `TryFrom<u16>` refuse it as any undefined bit, `ALL` is `0x0fbf`, and
  no authority takes it. No constant names slot 12.
- Add a per-call wait bound to the socket protocol (2.1): `RECEIVE`, `CONNECT` and `ACCEPT` read
  bits 31:0 of their argument word as milliseconds, and the stack waits until the smaller of that
  and its own bound. 0 keeps the stack's own bound, so a client that passes 0 is unchanged. Bits
  63:32 stay reserved. `wait_bound` and `wait_bound_milliseconds` pack and read the word. A wait
  the bound ends answers as one the stack's own bound ends. A client can then ask for a short wait
  where it expects silence, such as a probe of an address nobody answers, without waiting the
  stack's full bound (nifeos/nife#4820, ruled 2026-12-13 UTC).
- Say what a full capability table does at the rendezvous. A sender whose delivery needs a slot
  stays queued and untouched. Sends that need no slot overtake it. `RECEIVE_CAPABILITY` answers
  `TableFull` only when every waiting sender needs a slot. The 2026-12-12 ruling exists because a
  refused sender at the head of the queue had blocked a plain request behind it, such as a close
  that would free a slot. `REPLY_CAPABILITY` answers `TableFull` and consumes nothing, so the server
  still holds the Reply and the capability and can answer another way. A `CALL`'s Reply is never
  dropped. `REPLY_CAPABILITY`'s 1 now means only that the caller was no longer waiting, and a
  runtime wrapper still reads `x4`, never `x1`. The meaning of that answer changes and both methods
  gain refusals, which `VERSION_BREAKING` counts. The version stays 2.0 because 2.0 has not shipped.
- Add `memory_region::DESTROY_SUBTREE` (0x0706): reclaim a region and every region split from it
  at any depth, with their objects and mappings, in one call. A holder whose program split regions
  and lost its capabilities to them can then take the whole run back; `DESTROY` still refuses a
  region with children. Both mark the region closing before they tear anything down, so
  `RETYPE_OBJECT` and `SPLIT` in it answer `OutOfMemory` from then on.
- Make `address_space::LIST`'s cursor a user virtual address: a call answers the first page
  mapped at or above it, in rising address order, and the listing shows every page the space
  maps. One call examines a bounded number of page-table entries; when they run out first it
  answers the new kind `UNMAPPED_GAP` (3) with the address to resume at. A misaligned cursor or
  one past the user half is `InvalidArgument`. A cursor no longer names a slot in the kernel's mapping log.
- Give the file protocol's request word a 32-bit opaque handle (bits 55:24), seven reserved bits
  that must be zero (23:17) and a 17-bit length (16:0) of at most 64 KiB. A server can then carry
  a generation in a handle, so a closed handle reused never names a newer file. `Request::decode`
  refuses a set reserved bit. `MAXIMUM_HANDLE` is gone; `NEVER_MINTED_HANDLE` (`u32::MAX`) names
  the one value no server mints, and `MAXIMUM_LENGTH_BYTES` is 65,536. The file protocol's
  `VERSION` is 4.0, since the 0.1.0-pre.2 tag already gives 3.0 the old layout.
- Add the `jh7110_clock_and_reset` module, folded in from the standalone contract crate of the
  same interface: the words that bring a StarFive JH7110 device's clocks and resets up. Its
  interface id stays 24 and its version is 1.0, written `1 << 16` like every other contract
  module's, which the crate's `VERSION` does not cover. The opcode is now an `Operation` and a
  status a `Status`, each a transparent word. `request` refuses an unknown operation and an index
  on an operation that reads none. `Request::decode` refuses an unknown operation first, then any
  bit its operation leaves undefined. `Summary::decode` replaces `unpack`, and `Summary::word`
  replaces `pack`. No number on the wire changes.
- Add the `audio_output` module, the audio output interface between a client and a sound
  device's driver. `OPEN` proposes a `Format` and reads back what the driver set, and `WRITE`
  plays frames from a shared transfer region. `POSITION` reports frames played and frames of
  silence, and `START`, `STOP` and `CLOSE` carry nothing. Its interface id is 28 and its version
  1.0, which the crate's `VERSION` does not cover.
- Name `InputOutputError` in the audio output interface: a driver answers it when its device
  fails (an engine that never goes idle after a halt, a write stranded with nothing to wake the
  driver). The stream is over, and the holder may close and open it again. The interface's
  version stays 1.0, since no number a peer compiles in moves.
- Rename the `ReservedBitsSet` fields `first_word` and `second_word` to `word_0` and `word_1` in
  `audio_output::DecodeError`, `audio_output::ReplyError` and
  `jh7110_clock_and_reset::DecodeError`. No wire number changes.

## 0.1.0-pre.2

- Put a quantity word before `_bytes` in every accessor, field and parameter that holds a number of
  bytes: `layout::Band::size_bytes` (was `bytes`), `VolumeStatistics::block_size_bytes`,
  `interfaces_note::descriptor_size_bytes` and `note_size_bytes`, `program_argument::record_size_bytes`
  and `BuildPageError::TooLong::record_size_bytes`, and `entropy::delivered_length_bytes`. No
  number changes.

## 0.1.0-pre.1

See [the 0.1.0-pre.1 entries](docs/release-0.1.0-pre.1.md).

## BUGS

- The template's lag check guards the CI pin, not this file; a change that matters to a user of
  the crate belongs in a release line here.
