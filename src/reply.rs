// Generated from method-table.toml by tests/method_table: edit the table, then run
// `MOHO_ABI_REGENERATE=1 cargo test --test method_table`.
/// `invoke(capability, REPLY, reply_0, reply_1, _)` -> 0. Deliver `{reply_0, reply_1}` to the caller, wake it, and
/// consume this capability (a second use is [`crate::Error::NoSuchSlot`]).
pub const REPLY: u64 = 0x0900;

/// `invoke(capability, REPLY_CAPABILITY, reply_0, reply_1, capability_slot)` -> 0, or 1 when the caller was no
/// longer waiting: [`REPLY`], carrying one capability (each socket is its own capability; number provisional); its `CALL` returns the copy's slot in `x2`.
///
/// - **The carried capability needs `GRANT`** and keeps its rights; there is no rights mask, so a
///   server narrows first. A refused source (`NoSuchSlot`, `NotPermitted`) consumes nothing.
/// - **A full caller table refuses the reply**: the caller's table has no room for the copy, so this
///   call answers `TableFull` and consumes nothing: the server still holds the Reply and the
///   capability, and may retry once the caller has made room. A return of 1 means only that the
///   caller was no longer waiting.
/// - Every `CALL` returns `x2`, `NO_CAPABILITY` after a plain [`REPLY`].
pub const REPLY_CAPABILITY: u64 = 0x0901;
// End of the part generated from method-table.toml.
