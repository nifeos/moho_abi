# Fuzz seeds

Inputs the fuzz targets start from, committed on purpose. Pass a directory here as a read-only
corpus after the target's own scratch corpus:

```sh
cargo +nightly fuzz run block_roster_read fuzz/corpus/block_roster_read fuzz/seeds/block_roster_read
cargo +nightly fuzz run block_roster_write fuzz/corpus/block_roster_write fuzz/seeds/block_roster_write
cargo +nightly fuzz run interfaces_decode fuzz/corpus/interfaces_decode fuzz/seeds/interfaces_decode
cargo +nightly fuzz run universal_serial_bus_transfer_decode fuzz/corpus/universal_serial_bus_transfer_decode fuzz/seeds/universal_serial_bus_transfer_decode
cargo +nightly fuzz run audio_output_decode fuzz/corpus/audio_output_decode fuzz/seeds/audio_output_decode
cargo +nightly fuzz run graphics_decode fuzz/corpus/graphics_decode fuzz/seeds/graphics_decode
cargo +nightly fuzz run compositor_decode fuzz/corpus/compositor_decode fuzz/seeds/compositor_decode
cargo +nightly fuzz run capability_manifest_note_decode fuzz/corpus/capability_manifest_note_decode fuzz/seeds/capability_manifest_note_decode
```

| Target | Seeds | What they are |
|---|---|---|
| `block_roster_read` | `block_roster_read/` | a 48-byte page with three devices (one per transport), and an empty 16-byte page |
| `block_roster_write` | `block_roster_write/` | a 48-byte page length followed by three devices that fit, and a 24-byte page length followed by two devices that do not |
| `interfaces_decode` | `interfaces_decode/` | an empty 8-byte list, a 44-byte list of three interfaces, and a 32-byte list whose two ids descend, which the decoder refuses; each format 2 form of the empty list and of the three-interface list, with pair versions; and a descriptor format 3 list, which the decoder refuses |
| `directory_entry_walk` | `directory_entry_walk/` | a reply with one file and one directory, one with a symbolic link and an entry of another kind, and a reply whose first record has an empty name |
| `attribute_list_walk` | `attribute_list_walk/` | a listing of two attribute names |
| `attribute_store_walk` | `attribute_store_walk/` | a blob of two records, and the same blob cut three bytes short |
| `universal_serial_bus_transfer_decode` | `universal_serial_bus_transfer_decode/` | a mass-storage driver's holding, entries, bulk IN slot and `GET_MAX_LUN` call; a keyboard driver's interrupt IN slot, a stalled completion and a setup call; and an input with a reserved byte or bit set in every field |
| `audio_output_decode` | `audio_output_decode/` | an open of 16-bit stereo at 48 kHz with the reply that sets it, a write with a position reply, a start acknowledged, an open refused as busy, and an input with a reserved bit set in each of its four words |
| `graphics_decode` | `graphics_decode/` | a size query with its reply, a flush with an acknowledgment, a flush refused, and an input with a reserved bit set in each of its four words |
| `compositor_decode` | `compositor_decode/` | a hello acknowledged, a commit refused with an input or output error, an input with a reserved bit set in each request word, and a ring overrun by one |
| `capability_manifest_note_decode` | `capability_manifest_note_decode/` | six version 1 and 2 manifest descriptors, four version 3 descriptors, a subtree-grants descriptor and three verb tables, each encoded by the module and each decoding; `tests/fuzz_seed.rs` holds them to the encoders |
| `attribute_store_edit` | `attribute_store_edit/` | a set of a new name, a set of a name already there, and a remove, each over the two-record blob |

The `attribute_store_edit` input is an operation byte (even sets, odd removes), a name length byte,
a kind (four bytes, little-endian), a value length (two bytes, little-endian), the name, the value
and then the blob.
