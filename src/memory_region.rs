// Generated from method-table.toml by tests/method_table: edit the table, then run
// `MOHO_ABI_REGENERATE=1 cargo test --test method_table`.
/// `invoke(capability, MAP, virtual_address, mode, _)` -> 0. Retype one page out of the memory region and map it
/// at `virtual_address` in the caller's own address space. `mode` is
/// [`MAP_READ_WRITE`](super::address_space::MAP_READ_WRITE), the one mode a fresh page admits; any
/// other mode faults the caller, [`MAP_READ_ONLY`](super::address_space::MAP_READ_ONLY) (0) included. The page and any page tables it needs both come
/// from the memory region; the kernel allocates nothing. Returns `OutOfMemory` when the memory region is
/// exhausted (the *process* is out of budget, not the kernel).
pub const MAP: u64 = 0x0700;

/// `invoke(capability, RETYPE, pages, _, _)` -> slot. Retype `pages` contiguous pages out of the memory region
/// into one **`PageFrame` capability** naming the run,
/// and return the slot it landed in.
/// `pages == 0` means one page, which is what every caller passed before the count existed
/// Nothing is mapped: the caller decides where to map it, and
/// may delegate it first. This is the split that makes a page a first-class, delegatable object
/// rather than something mapped in one shot. `OutOfMemory` when the run does not fit, and then
/// the region's budget is untouched. `TableFull` when the caller's capability table is full, and then
/// the run is spent, exactly as a single page always was.
pub const RETYPE: u64 = 0x0701;

/// `invoke(capability, RETYPE_OBJECT, object_type, space, floor)` -> slot: retype one page of the memory region into a
/// **kernel object** living in it, with a full-rights
/// capability at the returned slot. One object per page.
///
/// `object_type` names what to make (see [`object_type`](super::object_type)). A region that has
/// produced a kernel object is **pinned**: [`DESTROY`] reclaims it once the objects are torn down.
/// `space` is read only for [`object_type::PROCESS`](super::object_type::PROCESS), the slot of the
/// space it will hold. `floor` is the lowest slot the new capability may land in, `0` for the first
/// free one; a `std` program passes the first slot past those the runtime reserves. An unknown
/// `object_type` faults the caller; `OutOfMemory` when the memory region is exhausted, `SystemTableFull` when the
/// kernel's object registry is, and `TableFull` when the caller's capability table is.
pub const RETYPE_OBJECT: u64 = 0x0702;

/// `invoke(capability, SPLIT, pages, _, _)` -> slot. Carve `pages` off this memory region's unspent budget into
/// a **new child memory region**, and return the slot holding a full-rights capability to it. seL4's
/// untyped-retype-into-untyped: a spawner splits a child its own region so it can be reclaimed
/// independently. This memory region is then marked as having children and can no longer be `DESTROY`ed
/// (its pages are committed; the child frees them at its own `DESTROY`). `OutOfMemory` when the
/// budget is exhausted, `SystemTableFull` when the kernel's region table is, and `TableFull` when the
/// caller's capability table is; `NotPermitted` without `WRITE`.
pub const SPLIT: u64 = 0x0703;

/// `invoke(capability, DESTROY, _, _, _)` -> 0. **Reclaim this region and every object retyped from
/// it** (object revocation, the region-owner's half). The objects are torn down and their pages
/// returned; every capability to them goes stale on next use (generational names, no derivation
/// tree to walk). `WrongState` while a live thread still occupies the region, or if it has
/// been `SPLIT` into children (destroy the children first); `NotPermitted` without `WRITE`.
pub const DESTROY: u64 = 0x0704;

/// `invoke(capability, USAGE, record, _, _)` -> pages: **how much of this region has been spent, and on
/// what**, for a `record` from [`usage`](super::usage) . Needs `ENUMERATE` alone, the right a lister of mappings needs. An unknown
/// record faults the caller, checked first; [`crate::Error::Gone`] for a region already reclaimed.
///
/// # BUGS
/// - **A subtree record walks the whole region table under the region lock, interrupts masked**:
///   up to 62 µs a call, repeatable by any `ENUMERATE` holder; accepted.
pub const USAGE: u64 = 0x0705;
// End of the part generated from method-table.toml.
