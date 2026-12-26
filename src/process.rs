// Generated from method-table.toml by tests/method_table: edit the table, then run
// `MOHO_ABI_REGENERATE=1 cargo test --test method_table`.
/// `invoke(capability, DESTROY, _, _, _)` -> 0. **End the process and every thread in it**: the
/// supervisor's kill. Needs `WRITE`. A caller that is itself a member ends with
/// it and does not return, as [`SYSTEM_CALL_EXIT`](super::SYSTEM_CALL_EXIT) would. The page stays the region's
/// until that region is destroyed; an ended process answers `Gone` to a join and to a
/// [`CAPABILITY_INSERT`]. *(Number stable.)*
pub const DESTROY: u64 = 0x0600;

/// `invoke(capability, CAPABILITY_INSERT, capability_slot, rights, target)` -> `slot`. **Put a capability into
/// the table the process's threads share**: a copy of the one in the caller's `capability_slot`, narrowed to
/// `rights`. Needs [`rights::BIND`](super::rights::BIND) on the process and `GRANT` on the capability given.
/// `WRITE` on the process does not admit it: a right to end a process is not a right to change what it holds.
///
/// A builder makes the process, joins its first thread, inserts what the process is to hold, and starts the
/// thread. The method also works once a member runs, and a member that holds `BIND` on its own process may call it.
///
/// `target` is 0 for the first free slot, or `n` for slot `n - 1`, as in
/// [`thread_control_block::CAPABILITY_INSERT`](super::thread_control_block::CAPABILITY_INSERT).
/// **`slot` is the key a member must present**, slot number and generation together. It equals the slot
/// number only while that slot has never been emptied, so a program may name a slot by a fixed number only if
/// nothing was ever removed from it.
///
/// Nothing changes on a refusal. In the order the kernel checks: `NoSuchSlot` if `capability_slot` is empty,
/// `NotPermitted` without `GRANT` on what it holds, `Gone` if the process has ended or no longer exists,
/// `WrongState` if no thread has joined it yet, `SlotOccupied` if the chosen slot is occupied,
/// `InvalidArgument` if it is past the table, and `TableFull` if `target` is 0 and no slot is free.
/// *(Name and number provisional.)*
pub const CAPABILITY_INSERT: u64 = 0x0601;
// End of the part generated from method-table.toml.
