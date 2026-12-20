# Changelog

Dates are UTC. One line per release, what changed and why, so a reader of the diff has the
sentence beside it.

## Unreleased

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

- First version.
- Add the `layout` module, the user address-space layout, so every program checks its fixed
  addresses against one set of bands. No interface takes id 2 again.
- Add the `program_argument` module, the argument page, folded from its own crate so the page's
  writer and reader share this crate. It keeps its interface id 18 and its version 2.0, which the
  crate's `VERSION` does not cover.
- Add the `block_roster` module, the page that lists the attached block devices, folded from its
  own crate. It keeps its interface id 5 and its version 1.0, which the crate's `VERSION` does not
  cover.
- Add the `environment` module, the page that carries a process's time zone, locale and terminal
  type, folded from its own crate. It keeps its interface id 13 and its version 1.0, which the
  crate's `VERSION` does not cover.
- Add the `terminal` module, the terminal's request and reply words, badges and swap messages,
  folded from its own crate so the terminal and its clients share this crate. It keeps its
  interface id 25 and its version 1.0, which the crate's `VERSION` does not cover.
- Add the `universal_serial_bus_transfer` module, the Universal Serial Bus (USB) transfer interface between a class
  driver and the host server: the window's layout, slots declared once at setup, request and
  completion entries, the status byte and the control-transfer allow-list. Its interface id is 27
  and its version 1.0, which the crate's `VERSION` does not cover.
- Answer a refused terminal request with a `service_error` code, which `DecodeError::code` names
  for a refused first word, in place of the word `BAD_REQUEST`, which no longer exists. Make
  `Request::decode` refuse an unknown operation before a reserved bit.
- Add the `service_error` codes `BadState` (-276) and `Busy` (-277), the refusals of a valid
  request that the object's state or an outstanding operation forbids.
- Add the `byte_sink` module, the framing a writer sends bytes to a sink in, folded from its own
  crate. It keeps its interface id 6 and its version 1.0, which the crate's `VERSION` does not
  cover. A contract module's scan now reads each variant of a public enum with an integer
  representation as a number to pin.
- Add the `clock` module, the wall-clock page and its propose protocol, folded from its own crate
  so the clock service and its readers share this crate. It keeps its interface id 8, its version
  1.0 and its magic `CLOCKv01`. The crate's `VERSION` does not cover them. A contract module's
  scan now reads an array of numbers as a literal, and its loom models run only under
  `--cfg loom`.
- Add the `grant` module, the grant declarations and capability slot numbers, folded from its own
  crate so a program, its spawner and its planner share this crate. It keeps its interface id 17
  and its version 1.0, which the crate's `VERSION` does not cover.
- Add `grant::rm_options` and `grant::rm_report`, the numbers the `rm` program shares with the
  shell that plans its line, so the program can build outside the shell's tree. `grant` keeps its
  id 17 and version 1.0: the numbers are the ones both sides already used.
- Add the `blank_disk` module, the blank test disk's layout, so a partitioner and the host that
  checks its disk share this crate. It keeps its interface id 16 and its version 1, which the
  crate's `VERSION` does not cover. A contract module's scan now reads a tuple of numbers as a
  literal.
- Add the `partition_type` module, the partition type globally unique identifiers (GUIDs) of the
  data partition and the boot slot, with their values unchanged.
- Refuse a clock request the service cannot decode with a `service_error` code rather than the
  clock's own `Status` 4, so every service's refusals read alike. `Status::BAD_REQUEST` is gone,
  and `Status::from_reply` and `State::from_reply` read a reply's first word.
- Make the clock's `Operation::decode` refuse an unknown opcode first and a set reserved bit
  second, with a `DecodeError` shaped like the byte-sink framing's, so a service decodes every
  protocol in one order. A refusal's reply carries the code and then 0.
- Make `Operation::decode` take both request words and refuse a `STATE` request whose second
  word is not zero, since the contract reserves that word and a set bit there would otherwise pass
  unseen.
- Add the `entropy` module, the entropy service's request, reply and readiness words, folded from
  its own crate so the service and its clients share this crate. It keeps its interface id 12 and
  its version 1.0, which the crate's `VERSION` does not cover.
- Give the entropy `DecodeError` a `code`, the `service_error` code a service answers a refused
  request with, and make `Request::decode` refuse an unknown operation before a reserved bit, the
  order every service decodes in.
- Add the `counter_frequency` module, the page that says how many counter ticks make a second,
  folded from its own crate so the kernel and every reader share this crate. It keeps its interface
  id 9, its magic `TIMEBAS1` and its version 1.0, which the crate's `VERSION` does not cover.
- State that a writer of the counter frequency page zeroes the rest of the frame and a reader
  ignores it, and make `CounterFrequencyPage::new` take no argument, because the contract fixes
  the address.
- Define `OPERATION_SHIFT` once, at the crate root, where `byte_sink`, `clock` and `entropy` each
  defined their own. Each module's operation stays in bits 63:56, so no word changes, and
  `byte_sink::OPERATION_SHIFT`, `clock::OPERATION_SHIFT` and `entropy::OPERATION_SHIFT` are gone.
- Add the `block` and `file_system` modules, the block protocol and the file protocol of a
  filesystem stack, folded from their own crate so the block server, the filesystem server and
  their clients share this crate. They keep their interface ids 14 and 15 and their versions 1.0
  and 2.0, which the crate's `VERSION` does not cover. `file_system` holds the `directory`,
  `verb`, `directory_entry`, `volume_statistics` and `extended_attribute` modules. A contract
  module's scan now reads a submodule that lives in a file of its own.
- Refuse a block or file request the server cannot decode with a `service_error` code: a
  `DecodeError::code` answers `UnknownOperation` for an operation the protocol does not carry and
  `InvalidInput` for a reserved bit or a count out of range. The reply word's refusals are the
  `service_error` `Code`s, so the negated errno convention, `MAXIMUM_ERRNO`, `EPROTO` and every
  errno constant are gone, `directory::explain` takes a `Code`, and `EditError::Rejected` holds one.
- Leave one system's start conventions for caretakers (`start_conventions`) out of the folded
  module, because neither interface carries them.

- Add the `interfaces_note` module, the note that declares which interface versions a program was
  built against, folded from its own crate, and `carry_interfaces!` at the crate root. It keeps its
  interface id 21 and takes version 2.0 (`2 << 16`), which the crate's `VERSION` does not cover.
  The descriptor's format word is a constant of its own, `DESCRIPTOR_FORMAT` (2), and the free
  `decode_interfaces` becomes `Interfaces::decode`. New names, all provisional:
  `DESCRIPTOR_FORMAT`, `DESCRIPTOR_FORMAT_ONE`, `encode_interfaces_format`,
  `Interfaces::descriptor_format`, `Error::NoFormat` and `Error::UnknownFormat`.
- Add the `current_cpu` module, the page where a thread reads the core it runs on, its process's
  core allowance and the scheduler's tick rate, folded from its own crate so the kernel and every
  reader share this crate. It keeps its interface id 10, its magic `CURRCPU1` and its version 1.0,
  which the crate's `VERSION` does not cover. Like `clock`, it exists only where the target has
  64-bit atomics.
- Add the `socket` module, the socket protocol between a network stack and its clients, folded
  from its own crate. It keeps its interface id 19 and its version 1.0, which the crate's `VERSION`
  does not cover. Its operation sits at the crate root's `OPERATION_SHIFT`, so it has no
  `OPERATION_SHIFT` of its own.
- Add the `program_start` module (a provisional name), interface 20: the entry registers, the
  stack and the start words a new thread finds, moved out of the crate root's documentation, and
  the interface id and version a program declares for them. Its version stays 1.
- Take and answer `memory_address_kinds::VirtualCpuAddress`, not a bare `u64`, wherever the
  interface means a virtual address. That covers the typed system calls' address arguments and answers, the
  `layout` module's bands, windows, fixed addresses and refusals, and the fixed page addresses of
  `counter_frequency`, `current_cpu` and `grant`. A physical address or a device's address no
  longer compiles in their place. No number on the wire moves, so `VERSION` stays.
- Add the `served_versions` module (a provisional name). Every message contract with a reply
  reserves operation 0, `VERSION_QUERY`. A server answers it with the versions it serves: its
  current one and, for one release after a breaking change, the generation before. So a client and
  a server iterate apart: a client asks at connect time instead of matching one built-against
  version. `block` moves to 2.0, `file_system` to 3.0, and `terminal`, `entropy` and `socket` to
  2.0, since each module's rule counts a new operation as breaking; `universal_serial_bus_transfer`
  moves to 1.1, since its rule counts one as an addition. A zeroed request word now reads as the
  query in each of them, which is harmless, where before it was refused.
- An interfaces note records the minimum version a program needs for each interface, not the
  version it was built against. `DeclaredInterface::with_minimum` (a provisional name) lowers the
  minimum inside the build's generation; a struct literal still declares the build itself.

## BUGS

- The template's lag check guards the CI pin, not this file; a change that matters to a user of
  the crate belongs in a release line here.
