# What is proven

The pinned-values tests carry the compatibility claim for every number. The Kani harnesses below check
the code; the [README](../README.md#what-is-proven) says how to run them.

## `layout`

The address-space layout is machine-checked by Kani harnesses in `src/layout/verification.rs`:

- every address below 2 GiB lies in exactly one band, whole pages and in address order, and no
  address above it in any;
- `Band::try_window` and `Band::try_page` build exactly the windows a band holds and refuse every
  other with the reason their docs give, and `Band::window` stops on exactly those;
- `Window::overlaps` is true exactly when two windows share an address, and `assert_disjoint`
  stops exactly when two of its windows overlap;
- `check_image` places exactly the images the image band holds.

## `program_argument`

The argument page is machine-checked by Kani harnesses in `src/program_argument/verification.rs`:

- `ArgumentPage::parse` never panics, its iterator yields exactly `len()` arguments, and a page
  that parses holds exactly the records its header states, on a symbolic 48-byte page that
  carries the magic;
- what `PageBuilder` writes over a page of stale bytes, `ArgumentPage` reads back, and `finish`
  zeros every byte past the last record;
- once the builder refuses one argument, every later push and `finish` answer that refusal and
  the page carries no magic.

No proof covers the caller's promise that the pointer `ArgumentPage::from_pointer` takes names a
mapped page, because Kani cannot see a mapping.

## `block_roster`

The block roster is machine-checked by Kani harnesses in `src/block_roster/verification.rs`:

- `Roster::read` is total on any bytes, up to a 40-byte page with any contents and on a whole
  4,096-byte page with any header, and every entry it counts can be fetched;
- `read` tells a roster of another version from a foreign page;
- `entry_capacity` keeps every entry inside the page at every length;
- `write` is total on any page length up to 40 bytes, and what it writes, `read` returns, the
  same devices in order.

## `environment`

The environment page's reader is machine-checked by Kani harnesses in
`src/environment/verification.rs`:

- `field_bytes`, which every accessor reads through, never panics for any length byte, and a
  length past its field reads as absent;
- for any page at all, `ConfigurationView::read` accepts it only when it carries the magic, and an
  accessor then answers `None` or a member of its list, and a member only when the field holds
  exactly that member;
- for any first eight bytes, `read` answers `ForeignMagic` exactly when the first seven differ
  from the magic's, `OtherVersion` exactly when only the eighth does, and accepts the page
  otherwise.

The host test `every_member_round_trips_through_the_safe_reader` checks that a built page reads back
as the members its writer gave, and writes and reads every member of every
list. No proof covers the caller's promise that the pointer `ConfigurationPage::new` takes names a
mapped page.

## `byte_sink`

The byte-sink framing is machine-checked by Kani harnesses in `src/byte_sink/verification.rs`:

- any prefix of up to sixteen bytes survives `pack` then `decode`, with a count equal to its
  length;
- for any three words, `decode` is total and never reports more bytes than a message holds;
- `decode` answers end of stream exactly for the one end-of-stream message, both reserved words
  zero, and the end-of-stream first word equals no bytes message of any length;
- `decode` refuses a bytes message with a bit set in 55:48, gives the severity refusal exactly
  when the field is past debug, and takes a text message only with no byte set past its count;
- a severity written to a first word reads back as the same level and leaves the other fields;
- `classify` answers `Gone` for the destroyed-sink return only, and `Ok` for any non-negative one.

That a particular sink acts on end of stream, or that a writer sends zero in the reserved words, is
not proven: the decoder refuses a non-zero reserved word, and the writer's side is a convention.

## `clock`

The wall clock is machine-checked by Kani harnesses in `src/clock/verification.rs`:

- `policy::decide` accepts a proposal only inside the plausibility window and the step bounds,
  and accepts every plausible proposal when the time is unknown;
- the request word and the offset round trip, and `Operation::decode` refuses an unknown
  opcode first, then a reserved bit;
- `decode` refuses a `STATE` request exactly when its second word is not zero;
- `Reading::wall_nanoseconds` answers `None` for exactly the unknown state.

The loom models in `src/clock/interleavings.rs` check that a reader never returns a torn pair or
waits on a stopped writer, and that two writers never interleave. Making any acquire or release
relaxed, or reducing any fence to a compiler fence, fails a model, except the compare-exchange in
`initialize`, which needs no ordering. loom checks the C11 model, not the Arm or RISC-V one. Run
them with `RUSTFLAGS="--cfg loom" cargo test --release clock`.

## `entropy`

The entropy words are machine-checked by Kani harnesses in `src/entropy/verification.rs`:

- `request` builds a word exactly for a count from one to `MAXIMUM_BYTES`, and it reads back;
- `Request::decode` accepts exactly the well-formed words and refuses in the order it states;
- `reply` reads back as built for up to 12 bytes, and a copy writes only the delivered bytes;
- `fill_with` succeeds, on a slice of up to 17 bytes, exactly when every reply is full, and
  otherwise refuses the first reply that was not, with its cause;
- a step sits in the low byte of its report word, and `reported_readiness` reads a word back exactly
  when it is a report;
- `readiness` answers the step for an empty or all-zero draw, checked up to 4 bytes, and the
  repeated-value step exactly for a draw of at least eight equal nonzero bytes, checked up to 9;
  it answers `READY` for every other draw up to those lengths.

## `counter_frequency`

The counter frequency page is machine-checked by Kani harnesses in
`src/counter_frequency/verification.rs`:

- over every 16-byte frame, `read` answers `Unknown` when the first seven bytes differ from the
  magic's, `OtherVersion` when only the eighth does, and otherwise the little-endian rate when it is
  plausible or `OutsideBand` when it is not;
- a page built for any plausible rate reads back that rate;
- `build_page` refuses exactly the rates outside the band.

No proof covers the caller's promise that the kernel maps the page at its address, or that the
address lies above every program.

## `current_cpu`

The current-CPU page is machine-checked by Kani harnesses in `src/current_cpu/verification.rs`:

- over every 32-byte frame, each reader answers `Ok` exactly when the magic matches and its word is
  a real answer: the CPU when it is neither `UNSCHEDULED` nor at or past `CPU_ID_BOUND`, the
  allowance and the tick when they are nonzero;
- a page built for any allowance and any tick, each present or absent, reads them back, and reads
  the CPU as unknown until a `publish`.

No proof covers the caller's promise that the pointer names a mapped page, which Kani cannot see.

## `socket`

The socket protocol is machine-checked by Kani harnesses in `src/socket/verification.rs`:

- for any bounds and any port, a listen grant admits the port exactly when the low bound is a port
  and the port lies between the bounds, and grants no User Datagram Protocol (UDP) port;
- a UDP bind grant does the same for its own range and grants no listen port;
- the word two grants make with `|` answers each question exactly as its own half alone does;
- for any four octets and any port, `Peer::decode` of `peer_word` gives them back, and refuses a
  word with a bit above 47 set;
- for any milliseconds, `RECEIVE`, `CONNECT` and `ACCEPT` accept `wait_bound` of it and
  `wait_bound_milliseconds` reads it back, `None` only for 0, and `Operation::decode` refuses any
  argument word with a bit above 31.

## `grant`

The grant declarations are machine-checked by Kani harnesses in `src/grant/verification.rs`:

- an option set holds exactly the letters it receives, at most sixteen ASCII letters or digits
  with none twice. `ShortOptions::try_new` refuses any other input, with the rule its first bad
  letter breaks when the length is in bounds;
- `Manifest::check` refuses a manifest exactly when the option that widens its directory grant is
  one it does not declare, or its memory grant's minimum exceeds its maximum, and names the first;
- `Verb::try_new` accepts exactly one or two words of at most sixteen bytes in all, one space
  between, and an accepted verb spells its input;
- `Manifest::check` refuses a verb table exactly when an entry repeats a verb, writes the index
  store without reading it, or names an authority the manifest does not declare, and names the
  first entry and rule;
- narrowing a manifest by its verb never widens it. An authority survives only when the manifest
  declares it and the verb's entry grants it, and an empty table keeps none. The index store
  never rises, and nothing a verb cannot choose changes;
- `verb_key` refuses exactly an empty verb, a verb longer than sixteen bytes and a verb holding a
  space. Any key it answers is at most sixteen bytes, spells the verb and the option it was
  given, and leaves the rest of its array as it was.

## `block`

The block protocol is machine-checked by Kani harnesses in `src/block/verification.rs`:

- a block request word reads back its operation and its count for every count from one to
  `TRANSFER_BLOCKS`;
- `request` refuses exactly a count outside that range, for every operation;
- `Request::decode` refuses exactly the bits an operation leaves undefined, for every pair of
  words with a known operation: bits 55:8, and the count field and second word of an operation
  that moves no blocks. `Request::decode` refuses a request with none of those set only for its count.

## `file_system`

The file protocol is machine-checked by Kani harnesses in `src/file_system/verification.rs`, and
the rights ladder by three in `src/file_system/directory/verification.rs`:

- a file request word reads back its operation, handle and length for every in-range value, and no
  field bleeds into another. A rename destination reads back the same way;
- `request` and `rename_destination` refuse exactly a handle or a length their fields cannot hold;
- `Request::decode` refuses exactly the bits a verb leaves undefined, for every pair of words: bits
  23:17 of every first word and of a rename destination, the length of a verb that carries none,
  the second word of a verb that carries none, the top byte of a rename destination, and the
  handle and length the badge verbs omit;
- an attribute reply is non-negative for every kind and length, and reads back;
- `verb::of` answers `None` outside the table's bounds and the row filed under the opcode inside
  them, for every opcode;
- a resolved request never widens, the parent-rights sentinel included, and `Rights::attenuate`
  never widens at any depth. A root carries nothing undefined;
- the walks over a directory listing, an attribute listing and an attribute store end and yield
  only whole records, and a directory record's kind byte reads back exactly when a kind defines it.

No proof covers what a server does with a decoded request, or that a caretaker forwards what the
verb table says.

## `interfaces_note`

The interfaces note's codec is machine-checked by Kani harnesses in
`src/interfaces_note/verification.rs`:

- a list of two round-trips through `encode_interfaces` and `Interfaces::decode`;
- whatever `Interfaces::decode` accepts, `encode_interfaces_format` spells back byte for byte, so
  one list has one encoding;
- a host serves a version exactly when the breaking parts match and the program's additions part does
  not exceed the host's, for any two words;
- `Interfaces::decode` never panics, whatever bytes it reads.

No proof covers `carry_interfaces!`, which expands in the program that calls it, or the link script
that must keep the note's section.

Two things the note leaves open. A program names its interfaces by hand in `carry_interfaces!`,
although each version comes from the interface module's constant, and deriving the list from the
dependency graph at package build is not built. And `check_served` passes a program whose note
leaves an interface out, so a host that requires an entry refuses its absence itself.

## `terminal`

The terminal's words are machine-checked by Kani harnesses in `src/terminal/verification.rs`:

- `Request::decode` answers every first word without panicking, and a word it accepts is the word
  `request` builds from the operation and count it answers;
- `Request::decode` names a reserved bit exactly when the operation is one the contract defines and
  the word has one of bits 55 to 32 on;
- `request` builds a word for exactly the operations and counts the documentation states;
- `admits` follows the documented badge table for every badge and operation;
- `unpack_bytes` reads back what `pack_bytes` packed, and refuses a count past eight.

No proof covers what a terminal does with a request in its state, such as answering `BadState`
for the wrong mode or `Busy` for a second parked read: the server that holds the state does that.

## `universal_serial_bus_transfer`

Every value a class driver controls is machine-checked by Kani harnesses in
`src/universal_serial_bus_transfer/verification.rs`, each against a rule written from the
documentation rather than from the crate's code:

- `outstanding` refuses exactly a producer more than 64 entries ahead of its consumer, across the
  wrap, and every ring entry's offset lies inside its ring;
- `TransferRequest::decode` and `Completion::decode` accept exactly the entries with their reserved
  bytes zero, a slot below 64 and, for a completion, a status of 1 to 8, and an accepted entry
  encodes back to its bytes;
- `SlotDeclaration::decode` accepts exactly a declaration of an endpoint the caller holds, with a
  length of at least 1 and a range inside the data pages, for any holding;
- `Request::decode` accepts exactly the words the operations define, and the builders rebuild an
  accepted call to the same two words;
- `ControlTransfer::admit` admits exactly the allow-list, with the data stage inside the data
  pages, for any setup packet, offset and holding;
- `ControlReply::decode` reads exactly the defined reply words, and a word with bit 63 set is
  always a refusal.

No proof covers the host server's state: that a slot takes a request only when idle, that a stall
cancels the endpoint's queue, or that the indices are read once. The host server that holds the
state proves those.

## `jh7110_clock_and_reset`

Every word a client or a server controls is machine-checked by Kani harnesses in
`src/jh7110_clock_and_reset/verification.rs`, each against a rule written from the documentation
rather than from the crate's code:

- `Request::decode` accepts exactly the words the operations define, an accepted request rebuilds
  through `request` to the same two words, and the refusal it reports is `UNKNOWN_OPERATION` for an
  unknown operation and `MALFORMED_REQUEST` for every other;
- `request` builds exactly for an operation from 0 to 4 with a zero index or a read's index, and
  the word it builds carries nothing between the operation and the index;
- `Summary::decode` accepts exactly a word with nothing outside the layout set, and an accepted
  word and every summary read back.

No proof covers what a server does with a request against its silicon, such as which clocks a
device's plan names or how long it polls a reset: the server that holds the plan does that.

## `audio_output`

Every word a client or a driver controls is machine-checked by Kani harnesses in
`src/audio_output/verification.rs`, each against a rule written from the documentation rather than
from the crate's code:

- `Request::decode` accepts exactly the words the operations define, an accepted request rebuilds
  to the same two words, and only an unknown operation is answered `UnknownOperation`;
- `Format::from_bits` accepts exactly encoding 1, one or two channels and a rate from 4,000 to
  192,000, and an accepted format reads back from its bits;
- `Opened::new` accepts exactly a block of at least a millisecond, a ring of at least two whole
  blocks and at most 65,536 bytes, for every format, and an accepted reply reads back;
- `acknowledged`, `Position::decode` and `Opened::decode` take a negative `r0` beside a zero `r1`
  as a refusal and nothing else as one, and what they read rebuilds to the same words.

No proof covers what a driver does with a request in its state, such as answering `Busy` to a
second holder or `BadState` to a write a stopped ring cannot hold: the driver that holds the state
does that.

## `graphics`

Every word a client or a driver controls is machine-checked by Kani harnesses in
`src/graphics/verification.rs`, each against a rule written from the documentation rather than from
the crate's code:

- `Request::decode` accepts exactly the words the operations define, an accepted request rebuilds
  to the same two words, and only an unknown operation is answered `UnknownOperation`;
- `Dimensions::contains` is true exactly when a rectangle's right and bottom edges are inside the
  size, in 64-bit arithmetic, for every size and rectangle. When both sides of the size are at most
  255, the offsets of a contained rectangle's first and last pixels are below
  `surface_size_bytes`. The solver does not finish that offset claim for every size, so it is
  bounded; the tests check the last pixel's offset at 16,383 by 16,383;
- `Dimensions::decode` and `acknowledged` take a negative `r0` beside a zero `r1` as a refusal and
  nothing else as one, and what they read rebuilds to the same words.

No proof covers what a driver shows: which pixels reach the screen, and when, is the driver's and
its device's.

## `compositor`

Every word another program controls is machine-checked by Kani harnesses in
`src/compositor/verification.rs`, each against a rule written from the documentation rather than
from the crate's code:

- `Request::decode` accepts exactly the words the operations define, an accepted request rebuilds
  to the same two words, and it answers `UnknownOperation` only to an unknown operation;
- `acknowledged` takes a negative `r0` beside a zero `r1` as a refusal and nothing else as one, and
  takes only two zeros as success;
- `input_ring::unread` gives at most 256 bytes for any pair of counts, they end at the produced
  count in wrapping arithmetic, and they are every byte when 256 or fewer wait. Each offset
  `byte_offset_bytes` gives is from 8 to 263.

No proof covers what a compositor shows, nor the order of stores and fences on a shared page: this
crate reads and writes no page, so both are the programs' own.

## `machine_statistics`

The machine statistics page is machine-checked by Kani harnesses in
`src/machine_statistics/verification.rs`:

- over every page of 72 words, `Snapshot::from_words` refuses exactly when the magic word differs,
  as `OtherVersion` exactly when only its version digit does, and otherwise copies every header
  field and every cpu field from its word;
- every accessor of an admitted page returns without panicking, and the byte totals saturate;
- a header from `build_header` followed by zeroes reads back as an empty page.

No proof covers the caller's promise that the pointer names a mapped page, or that the page at
`PAGE_VIRTUAL_ADDRESS` is mapped, which Kani cannot see.

## `domain_name_resolution`

Kani harnesses in `src/domain_name_resolution/verification.rs` check the name resolution
contract's grant table:

- `the_grant_table_grants_only_what_it_said` takes the table from empty through any run of two
  control messages of free words, with the text validation and the zone parse stubbed, and proves
  that no run panics, that a badge holds a grant only after a message said `Granted`, that a
  re-grant withdraws the old zone at its first piece, that a badge's window never moves while it
  holds a grant, and that a message leaves every other badge the run has named as it was;
- `the_one_message_zone_parses_or_is_refused` takes one message that carries a whole zone of up to
  eight bytes, its parse stubbed the same way, and proves that a grant puts the message's badge in
  force, and that after any other answer `check` answers `NoGrant` for that badge.

No proof covers the network or what the resolver does with an answer: the harnesses stop at the
grant table. `domain_name_stub_resolver` proves the real name parse
(`the_dotted_parse_accepts_exactly_names`): on any text of up to five bytes it accepts exactly the
names and spells them as written. Each harness has a falsification patch in `falsifications/`: the
first removes the withdrawal, the second leaves a granted zone incomplete, and each must make its
harness fail.

## `capability_manifest_note`

Kani harnesses in `src/capability_manifest_note/verification.rs` check the manifest note's
encoders and decoders:

- `a_decoded_manifest_encodes_back_to_its_bytes` takes any 56-byte descriptor and proves that, when
  `decode` accepts it, `encode` of the manifest gives those bytes back. Its 57-step unwind covers
  the byte-by-byte comparison.
- `an_encoded_manifest_decodes_to_itself` builds any manifest a version 1 descriptor can spell (with
  the owner-granted fields unset), field by field, and proves that `decode` of its encoding returns
  the same manifest. The owner-granted fields travel in the separate `OWNER_GRANTS` note.
- `an_inverted_memory_grant_does_not_encode` proves that `encode` panics on a required memory grant
  whose minimum exceeds its maximum, so a program cannot build a note its reader refuses.
- `decode_never_panics` proves that `decode` returns for every input of up to 57 bytes, one past
  version 1's 56.
- `decode_never_panics_through_a_serviced_descriptor` proves that `decode`, `zones` and
  `asks_service` return for six zone layouts, at every length from 56 to 62 bytes. The layouts reach
  a length byte that fits, one that runs past the end, a service byte and an end where the service
  byte should be.
- `decode_subtree_grants_never_panics` proves that `decode_subtree_grants` returns for every input
  of up to 9 bytes.
- `a_decoded_verb_table_finds_each_verb` proves that `grants_for` finds every verb `decode_verbs`
  accepts in a table of one or two verbs of one or two bytes, with the grants the table gives it.

No proof covers the owner-grants note: `encode_owner_grants` and `decode_owner_grants` rest on their
unit tests. No proof covers a version 2 or 3 descriptor longer than 62 bytes, so the longest zone,
eight zones and the service ask past those six layouts rest on unit tests and on the fuzz target.
No proof covers the build and link step that places a note in a `PT_NOTE`. Each harness has a
falsification patch in `falsifications/`: the first removes the final zero check, the second forgets
the writes-while-reading byte, the third removes the memory-grant assertion, the fourth trusts the
version-1 length, the fifth takes a zone by indexing instead of `get`, the sixth trusts the
subtree-grants length, and the seventh removes the verb order check. Each must make its harness fail.
