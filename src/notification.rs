// Generated from method-table.toml by tests/method_table: edit the table, then run
// `MOHO_ABI_REGENERATE=1 cargo test --test method_table`.
/// `invoke(capability, SIGNAL, bits, _, _)` -> 0. OR `bits` into the word, waking a waiter or the
/// bound receiver if there is one. **Never blocks and never loses a bit.** A signal of zero
/// bits does nothing and wakes nobody, because it has nothing to deliver. `Gone` if the
/// notification has been destroyed. Needs `WRITE`.
pub const SIGNAL: u64 = 0x0400;

/// `invoke(capability, WAIT, _, _, _)` -> word. If the word is non-zero, return it and clear it;
/// otherwise block until a signal arrives. **Never returns zero.** `Gone` if the notification
/// is destroyed, including while this thread waits on it. Needs `READ`.
///
/// The word travels in `x0`, where a negative value is an error, so a word whose top bit is set
/// and whose value lands on an error code reads as that error. Callers that need the full range must
/// not use a word that can land there.
pub const WAIT: u64 = 0x0401;

/// `invoke(capability, POLL, _, _, _)` -> word. `WAIT` without blocking: the word, cleared, and `0` if
/// nothing was pending. Needs `READ`.
pub const POLL: u64 = 0x0402;

/// `invoke(capability, BIND, thread_control_block_slot, _, _)` -> 0. Bind this notification to the thread named by the
/// `ThreadControlBlock` capability in `thread_control_block_slot`, embryo or running. Needs `WRITE` on both.
/// `WrongState` if either is bound to something that still exists and can still take a delivery;
/// `WrongObject` if the slot is not a thread; `Gone` if the notification has been destroyed or the
/// thread has ended. A thread that has ended (finished, or dead and not yet reaped by its supervisor)
/// holds no binding, so binding a replacement frees the old one. If the thread is already blocked receiving and
/// the word is non-zero, the bind delivers it at once rather than leaving it for later.
pub const BIND: u64 = 0x0403;

/// **The tag on a receive that the bound notification ended** rather than a message. A receive
/// (`RECEIVE`, `RECEIVE_CAPABILITY`, `interrupt::WAIT`) woken by the bound notification returns `(BOUND,
/// word,
/// 0, 0, BOUND)`: this value in `x0` as specified for notification objects, the word in `x1`,
/// **and this value again in `x4`, which is the one to test.** Any sender can put `BOUND` in `x0`;
/// `x4` is written only by the kernel, and is `0` on every other receive. The fault-reply protocol that the fault rendezvous reserves `w4` for must not put this
/// value there.
pub const BOUND: u64 = 2;
// End of the part generated from method-table.toml.
