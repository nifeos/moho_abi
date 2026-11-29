// Generated from method-table.toml by tests/method_table: edit the table, then run
// `MOHO_ABI_REGENERATE=1 cargo test --test method_table`.
/// **Reserved, retired.** `invoke(capability, WRITE, ptr, len, _)` was the write method of the
/// kernel's `Console` object. That object is gone, so no object type in [`crate::object_type`]
/// names a console, no capability reaches one and no kernel dispatches this number. It is never
/// reused for another method of a console.
///
/// No live method has number 0, because kind 0 names no object. A method number that no object
/// defines faults the caller, as an undefined argument word does.
pub const WRITE: u64 = 0;
// End of the part generated from method-table.toml.
