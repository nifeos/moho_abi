// Generated from method-table.toml by tests/method_table: edit the table, then run
// `MOHO_ABI_REGENERATE=1 cargo test --test method_table`.
/// `invoke(capability, REPLY, reply_0, reply_1, _)` -> 0. Deliver `{reply_0, reply_1}` to the caller, wake it, and
/// consume this capability (a second use is [`crate::Error::NoSuchSlot`]).
pub const REPLY: u64 = 0x0900;

/// `invoke(capability, REPLY_CAPABILITY, reply_0, reply_1, capability_slot)` -> 0, or 1 when the copy did not
/// reach the caller: [`REPLY`], carrying one capability (each socket is its own capability; number provisional); its `CALL` returns the copy's slot in `x2`.
///
/// - **The carried capability needs `GRANT`** and keeps its rights; there is no rights mask, so a
///   server narrows first. A refused source (`NoSuchSlot`, `NotPermitted`) consumes nothing.
/// - **A full table drops the copy, not the answer**: the caller gets [`super::rendezvous::NO_CAPABILITY`]
///   in `x2` and this call returns 1, as it does for a caller no longer waiting.
/// - Every `CALL` returns `x2`, `NO_CAPABILITY` after a plain [`REPLY`].
pub const REPLY_CAPABILITY: u64 = 0x0901;
// End of the part generated from method-table.toml.
