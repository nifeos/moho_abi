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
/// space it will hold. That capability needs `WRITE` and stays with the caller, which deletes it before
/// [`START`](super::thread_control_block::START) unless it means to keep authority over the child's memory;
/// `WrongState` if the space already has a holder. `floor` is the lowest slot the new capability may land in, `0` for the first
/// free one; a `std` program passes the first slot past those the runtime reserves. An unknown
/// `object_type` faults the caller; `OutOfMemory` when the memory region is exhausted or it or a region above it is being reclaimed, `SystemTableFull` when the
/// kernel's object registry is, and `TableFull` when the caller's capability table is.
pub const RETYPE_OBJECT: u64 = 0x0702;

/// `invoke(capability, SPLIT, pages, _, _)` -> slot. Carve `pages` off this memory region's unspent budget into
/// a **new child memory region**, and return the slot holding a full-rights capability to it. seL4's
/// untyped-retype-into-untyped: a spawner splits a child its own region so it can be reclaimed
/// independently. This memory region is then marked as having children and can no longer be `DESTROY`ed
/// (its pages are committed; the child frees them at its own `DESTROY`, or the parent's
/// [`DESTROY_SUBTREE`] takes both). `OutOfMemory` when the
/// budget is exhausted or the region or one above it is being reclaimed, `SystemTableFull` when the kernel's region table is, and `TableFull` when the
/// caller's capability table is; `NotPermitted` without `WRITE`.
pub const SPLIT: u64 = 0x0703;

/// `invoke(capability, DESTROY, _, _, _)` -> 0. **Reclaim this region and every object retyped from
/// it** (object revocation, the region-owner's half). The objects are torn down and their pages
/// returned; every capability to them goes stale on next use (generational names, no derivation
/// tree to walk). `WrongState` while a live thread still occupies the region, or if it has
/// been `SPLIT` into children (destroy the children first, or call [`DESTROY_SUBTREE`]);
/// `NotPermitted` without `WRITE`.
///
/// Before it tears anything down, a reclaim marks the region **closing**: from then on no
/// `RETYPE_OBJECT` or `SPLIT` lands in it, and a refused reclaim leaves the mark, so a retry finds
/// nothing new built while it waited. A region refused for its children is not marked.
pub const DESTROY: u64 = 0x0704;

/// `invoke(capability, DESTROY_SUBTREE, _, _, _)` -> 0. **Reclaim this region and everything
/// below it**: every region split from it at any depth, every object retyped from any of them, and
/// every mapping of their pages. [`DESTROY`] with the children taken too, for a holder whose
/// program split regions and then lost or dropped its capabilities to them. The region's whole run
/// goes back as `DESTROY` returns it: a root's pages to the frame allocator, a split region's to its
/// parent.
///
/// It marks the region closing first, as `DESTROY` does, so no `RETYPE_OBJECT` or `SPLIT` lands
/// anywhere in the subtree while it runs. `WrongState` while a thread anywhere in the subtree can
/// still run (its kill is armed, so a retry finds it gone) or while a `RETYPE` of a region in it has
/// carved a run and not yet named it; the subtree stays closed, and the call is safe to retry.
/// `NotPermitted` without `WRITE`.
pub const DESTROY_SUBTREE: u64 = 0x0706;

/// `invoke(capability, USAGE, record, _, _)` -> pages: **how much of this region has been spent, and on
/// what**, for a `record` from [`usage`](super::usage) . Needs `ENUMERATE` alone, the right a lister of mappings needs. An unknown
/// record faults the caller, checked first; [`crate::Error::Gone`] for a region already reclaimed.
///
/// # BUGS
/// - **A subtree record walks the whole region table under the region lock, interrupts masked**:
///   up to 62 µs a call, repeatable by any `ENUMERATE` holder; accepted.
pub const USAGE: u64 = 0x0705;
// End of the part generated from method-table.toml.
