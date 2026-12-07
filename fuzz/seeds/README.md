# Fuzz seeds

Inputs the fuzz targets start from, committed on purpose. Pass a directory here as a read-only
corpus after the target's own scratch corpus:

```sh
cargo +nightly fuzz run block_roster_read fuzz/corpus/block_roster_read fuzz/seeds/block_roster_read
cargo +nightly fuzz run block_roster_write fuzz/corpus/block_roster_write fuzz/seeds/block_roster_write
cargo +nightly fuzz run interfaces_decode fuzz/corpus/interfaces_decode fuzz/seeds/interfaces_decode
```

| Target | Seeds | What they are |
|---|---|---|
| `block_roster_read` | `block_roster_read/` | a 48-byte page with three devices (one per transport), and an empty 16-byte page |
| `block_roster_write` | `block_roster_write/` | a 48-byte page length followed by three devices that fit, and a 24-byte page length followed by two devices that do not |
| `interfaces_decode` | `interfaces_decode/` | an empty 8-byte list, a 44-byte list of three interfaces, and a 32-byte list whose two ids descend, which the decoder refuses; each format 2 form of the empty list and of the three-interface list, with pair versions; and a descriptor format 3 list, which the decoder refuses |
