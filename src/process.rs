// Generated from method-table.toml by tests/method_table: edit the table, then run
// `MOHO_ABI_REGENERATE=1 cargo test --test method_table`.
/// `invoke(capability, DESTROY, _, _, _)` -> 0. **End the process and every thread in it**: the
/// supervisor's kill. Needs `WRITE`. A caller that is itself a member ends with
/// it and does not return, as [`SYSTEM_CALL_EXIT`](super::SYSTEM_CALL_EXIT) would. The page stays the region's
/// until that region is destroyed; an ended process answers `Gone` to a join. *(Number stable.)*
pub const DESTROY: u64 = 0x0600;
// End of the part generated from method-table.toml.
