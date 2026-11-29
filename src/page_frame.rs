// Generated from method-table.toml by tests/method_table: edit the table, then run
// `MOHO_ABI_REGENERATE=1 cargo test --test method_table`.
/// `invoke(capability, MAP, virtual_address, mode, memory_region_slot)` -> 0. Map this frame at `virtual_address` in the
/// caller's own address space. `mode` is [`MAP_READ_WRITE`](super::address_space::MAP_READ_WRITE)
/// to map it read/write (needs `WRITE` on the frame) or [`MAP_READ_ONLY`](super::address_space::MAP_READ_ONLY)
/// to map it read-only (needs `READ`); [`MAP_CODE`](super::address_space::MAP_CODE) and any other
/// value fault the caller. Page tables to reach `virtual_address` come from the memory region named by
/// `memory_region_slot`, so the kernel allocates nothing. `BadPointer` for a misaligned or high
/// `virtual_address`, `OutOfMemory` when that memory region is exhausted, and `NotPermitted` for a writable mapping of
/// a page this space already maps as code (W^X: no page is writable through one mapping and
/// executable through another in one address space).
///
/// The tables belong to that memory region, so its `DESTROY` cuts them out of this address space,
/// and every page mapped beneath them stops translating, this frame's included. A mapping
/// meant to outlive the memory region needs its tables from a region that lives as long.
pub const MAP: u64 = 0x0800;

/// `invoke(capability, REVOKE, _, _, _)` -> 0. **Un-share this page**: unmap it from every address space
/// and delete every capability to it, the caller's own included. Needs `GRANT`: a holder trusted to lend the frame may
/// take it back. It does **not** reclaim the page; a region's `DESTROY` does.
///
/// **On a device capability it means take-back** (a device is revoked by taking it back): every other
/// holder's `DeviceFrame` capability that overlaps the run is deleted, and every page of the run is
/// unmapped from every address space **except the caller's own**, so only the asker still reaches the
/// registers. A device capability is minted once, at boot, so a symmetric revoke would strand the
/// device.
pub const REVOKE: u64 = 0x0801;

/// `invoke(capability, SLICE, first, count, _)` -> the slot of a new capability in x0, or a negative
/// [`crate::Error`]. **Derive a capability naming a sub-run of this one**: `count` pages starting `first` pages in, with this capability's rights, so a
/// pool's holder hands a client exactly its window, as a run-naming Frame foresaw.
///
/// - Needs `GRANT`: a revoke is scoped to the exact run (what `page_frame::REVOKE` owes an
///   overlapping run), so a slice escapes its source's revoke, a delegation-class power.
/// - [`crate::Error::InvalidArgument`] for `count` of 0 or a range past the run's end.
/// - [`crate::Error::TableFull`] when the caller's capability table is full.
pub const SLICE: u64 = 0x0802;
// End of the part generated from method-table.toml.
