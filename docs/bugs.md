# BUGS

The [README](../README.md#bugs) links to this list.

- `layout`: the layout never moves, so there is no address-space layout randomization.
- `layout`: the compiler checks a pair page against its band, not against other pair pages; a
  program with several holds them apart with `assert_disjoint` itself.
- `program_argument`: a secret on a command line is plain bytes on the page.
- `program_argument`: damage to `count` and `total` together can read as a shorter argv, since the
  page carries no checksum.
- `file_system`: `GET_VOLUME_STATISTICS` answers about the whole image, and its free count is a
  forecast. `SYNC` syncs the whole device and does not fence. `directory::explain` renders
  `Unsupported` as the attribute sentence, though the block protocol answers it when a device
  cannot flush.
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
- `environment`: a lookup is exact: it refuses a loose spelling such as `utc` or `en_US.utf8`.
  `KNOWN_LOCALES` spells the codeset `UTF-8`, as glibc's `LANG` does, while `locale -a` prints
  `utf8`; nobody has verified whether `setlocale` treats the two alike.
- `byte_sink`: a one-way contract is exempt from the version query (ruled 2026-12-09), so a
  program declares `INTERFACE_ID` and `VERSION` where its parent starts it, and whoever wires it
  compares them.
- `clock`: a writer stopped while it holds the claim blocks every later `publish` until something
  clears the claim; `try_publish` gives up instead. Readers keep reading the last publish. Nothing
  here clears a claim it did not take, except `initialize`, which a restarted sole writer calls.
- `entropy`: an all-zero first draw, or one of eight or more equal bytes, reads as a dead device.
  Both are wrong only with a negligible probability, and the safe way round. A shorter draw is not
  judged for repeats.
- `entropy`: no test of the source runs after bring-up; a continuous health test waits for a decision.
- `entropy`: the service refuses a client of another version only if it asks first.
- `jh7110_clock_and_reset`: a refusal is a `Status`, not a `service_error` code, until someone
  decides a mapping.
- `counter_frequency`: the page carries one number for the life of a process, so it cannot express
  a counter whose rate changes, and a later, better number cannot reach a process that has read it.
- `counter_frequency`: a process with no mapping at the fixed address faults when it reads the page.
- `machine_statistics`: the words are not consistent with each other, and no sequence counter lets
  a reader detect a torn read.
- `machine_statistics`: the page does not split busy time into user and system time.
- `machine_statistics`: the writer's tick bounds a sample's age, not the page: a counter the writer
  publishes once per tick is up to one tick old, and a parked cpu keeps its last sample.
- `machine_statistics`: a machine with more cpus than `PROCESSOR_LINES` does not fit.
- `machine_statistics`: there is no swap, page-cache or block I/O counter.
- `machine_statistics`: the reader forms an `&AtomicU64` over a read-only mapping, a shape the
  Rust memory model has not settled; the fallback is a raw atomic load that forms no reference.
- `capability_manifest_note`: a foreign build carries a note only by linking an object that holds
  one; `llvm-objcopy --add-section` makes no program header. `Note::of` gives the bytes that object
  holds, and writing the object is the build's own step.
- `capability_manifest_note`: changing a manifest means relinking the program, and its digest
  changes with it, the cost of keeping the request inside the hashed bytes.
- `capability_manifest_note`: Kani's bound stops short of the longest zoned descriptor; unit tests
  and fuzzing cover the zone walk past one zone.
- `capability_manifest_note`: version 3 with a service byte of 0 is a second accepted spelling of
  an unserviced manifest that version 1 or 2 also spells. One encoding holds within a descriptor
  version, not across versions.
- `capability_manifest_note`: two calls of a carry macro in one module fail to compile because the
  static item name repeats. Two calls in separate modules both compile and emit two notes, which
  no reader here refuses.
- `capability_manifest_note`: contract-layout rulings 03a (the version becomes `1 << 16`, with every
  other contract) and 03e (fallible readers as associated functions or `TryFrom`, which take up the
  `OwnerGrants` fields under the decoded-input accessor rule and move them behind accessors) are
  follow-up work here. `NOTE_SET_VERSION` stays 1 until 03a lands. The architect waived ruling
  03b's wait for 03a and 03e with nifeos/nife#5018 on 2026-12-18.
- `domain_name_resolution`: a grant lasts until the spawner sends `OPERATION_FORGET`, and at most
  `MAXIMUM_GRANTS` (8) are in force at once. Each badge keeps its window while it holds a grant.
- `domain_name_resolution`: one zone per badge. Two unrelated domains need two badges, or their
  common parent.
- `domain_name_resolution`: a grant message carries eight bytes of zone text, so a 253-byte zone
  crosses in 32 messages, once per client.
- `domain_name_resolution`: the grant applies to the name asked, not to the alias chain its answer
  follows.
- `domain_name_resolution`: contract-layout rulings 03c (typed operation words), 03d (a
  `service_error` `Code` in a refusal) and 03e (a fallible reader) are follow-up work here: the
  operations and statuses stay plain words, a refusal stays a status with a `refusal` detail, and
  no reader fails. The architect waived ruling 03b's wait for this fold with nifeos/nife#5017 on
  2026-12-18.
- `rendezvous::RECEIVE`: `x0` is the sender's own word, so a negative word equal to an `Error` code reads as that error.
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
- `process::CAPABILITY_INSERT`: on `x86_64`, a `PortRange` capability inserted into a process lands in
  the table and opens no port. Insert it into a thread that is its own process.
- `process::CAPABILITY_INSERT`: the fault slot belongs to the whole process. The next `START` of any
  member takes the rendezvous out of it, and a running member can delete it first, so a thread added
  to a running process can start unsupervised.
