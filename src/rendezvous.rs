// Generated from method-table.toml by tests/method_table: edit the table, then run
// `MOHO_ABI_REGENERATE=1 cargo test --test method_table`.
/// `invoke(capability, SEND, word_0, word_1, word_2)` -> 0. **Blocks until a receiver takes the message.**
///
/// The three words travel in registers and never touch memory. That is the whole of the
/// fastpath, and it is the rule made real: *IPC carries control.* Bulk data will
/// move later by handing over a frame capability, not by copying bytes into a message.
///
/// Two refusals a sender must tell apart, and the ABI does:
/// [`crate::Error::NoSuchSlot`] means the slot is empty, and [`crate::Error::Gone`] means the
/// rendezvous this capability names has been destroyed, including while this thread was blocked
/// inside the send. A byte-sink contract can build on the difference.
pub const SEND: u64 = 0x0100;

/// `invoke(capability, RECEIVE, _, _, _)` -> w0, with w1 in x1 and w2 in x2. **Blocks until a message
/// arrives.** Only the kernel writes `x3` and `x4`: `x3` is the [`BADGE`] on the sender's capability
/// (`0` unbadged), or a death's fault address from the fault rendezvous, and `x4` is `0` or
/// [`notification::BOUND`](crate::notification::BOUND). **It never takes a capability** (a
/// plain `RECEIVE` never does): a [`SEND_CAPABILITY`]'s is dropped and a [`CALL`] gets
/// [`Gone`](crate::Error::Gone); use [`RECEIVE_CAPABILITY`] for both.
///
/// # BUGS
/// - **`x0` is the sender's own `w0`**, so a negative `w0` equal to an [`Error`](crate::Error) code
///   reads as that error to a wrapper that checks the sign.
pub const RECEIVE: u64 = 0x0101;

/// `invoke(capability, SEND_CAPABILITY, capability_slot, rights, word_0)` -> 0. **Delegate a capability.** Passes the
/// capability in the sender's `capability_slot`, narrowed to `rights` (see [`crate::rights`]), plus one
/// data word, over this rendezvous; blocks until a receiver takes it. The rendezvous capability needs
/// `WRITE` (you may send here), and the *delegated* capability needs `GRANT` (you were trusted to
/// pass it on). `rights` may only narrow what the sender holds, never widen it. This is the
/// operation that makes a capability system one a process can actually compose in: authority moves
/// between processes at runtime instead of being wired by the kernel at spawn. Only a
/// [`RECEIVE_CAPABILITY`] takes the capability: a plain [`RECEIVE`] gets the data word and the copy is
/// dropped, on either arrival order.
pub const SEND_CAPABILITY: u64 = 0x0102;

/// `invoke(capability, RECEIVE_CAPABILITY, _, _, _)` -> w0, with the received capability's slot in x1 (or
/// [`NO_CAPABILITY`]), a second data word in x2 and the sender's [`BADGE`] in x3 (0 unbadged). **Blocks
/// until a message arrives.** The kernel chooses a free slot; for a [`CALL`] it holds a one-shot
/// [`crate::reply`] naming the caller. Only the kernel writes `x4`: [`REPLY_DELIVERED`] for a
/// `CALL`'s Reply, `notification::BOUND` when a bound notification ended the receive, else `0`.
/// `x1` is `NO_CAPABILITY` unless a capability was installed for this delivery, or the notification's
/// word when `x4` is `notification::BOUND`. `x5` is the sender's word 2 when the message carried no
/// capability and `x4` is `0`: word 2 of a [`SEND`], or the program counter of a death message (see
/// [`crate::fault`]). It is `0` when a capability was installed, when `x4` is `notification::BOUND`,
/// after an interrupt signal, and on a refusal. A sender chooses it, so it proves nothing about who
/// sent the message. Needs `READ`.
/// When this table is full, a sender whose delivery needs a slot (a [`CALL`]'s Reply, or a
/// delegated capability) stays queued and untouched, and sends that need no slot overtake it: this
/// receive takes the next of them. It answers `TableFull` only when every waiting sender needs a
/// slot. The remedy is to free a slot, after which the next receive collects the first of them, or
/// to answer the caller another way. Order between different senders is not promised; each sender
/// blocks until it is delivered, so one thread's own sends keep their order.
///
/// # BUGS
/// - A delegation passes the `NO_CAPABILITY` guard.
pub const RECEIVE_CAPABILITY: u64 = 0x0103;

/// `invoke(capability, CALL, word_0, word_1, _)` -> `reply_0`, with `reply_1` in x1 and in x2 the slot of a capability the
/// server's [`crate::reply::REPLY_CAPABILITY`] carried, or [`NO_CAPABILITY`]. **Send two words and block
/// until replied.** The atomic send-and-wait a server can answer safely: at the rendezvous the
/// kernel mints a one-shot [`crate::reply`] capability naming *this* caller and hands it to the
/// server (through [`RECEIVE_CAPABILITY`]), so the server can answer a caller it was never wired to,
/// exactly once, and only that caller. Needs `WRITE`. A `CALL` that reaches a plain [`RECEIVE`] returns
/// [`Gone`](crate::Error::Gone): the receiver gets the two words, and there is nowhere to put the
/// Reply.
pub const CALL: u64 = 0x0104;

/// `invoke(capability, REAP, thread_id, _, _)` -> 0. **Collect a corpse this rendezvous supervises**: reclaim the thread control block, space and region of the thread `thread_id` names.
/// Needs `READ`, and the thread's recorded fault rendezvous must *be* this rendezvous.
///
/// - [`crate::Error::StillAlive`]: not dead yet. Killing stays with `memory_region::DESTROY`.
/// - [`crate::Error::NotSupervised`]: one error for not yours, already collected, or a stale thread id.
/// - [`crate::Error::WrongState`]: the corpse's region cannot be reclaimed yet (live children).
///
/// # BUGS
/// - `NotPermitted` has a second, unmeasured cause.
pub const REAP: u64 = 0x0105;

/// `invoke(capability, SURVEY, cursor, record, 0)` -> `(next_cursor, thread_id, word)`: **read one entry of the
/// domain this rendezvous supervises**, the threads whose fault
/// rendezvous is this one. `record` picks the word ([`survey::record`](super::survey::record)); an
/// unknown one faults the caller before the walk.
///
/// Needs [`rights::ENUMERATE`](super::rights::ENUMERATE), not `READ`: a domain names its members and
/// does not act on them. Without it: `NotPermitted`, never an empty domain.
/// Start at cursor 0 and feed each `next_cursor` back until [`survey::DONE`](super::survey::DONE).
/// Each call is its own snapshot, never a lock held across the walk.
pub const SURVEY: u64 = 0x0106;

/// `invoke(capability, BADGE, badge, _, _)` -> the slot of a badged copy of this rendezvous capability, in
/// x0 as `memory_region::RETYPE_OBJECT` answers, or a negative [`crate::Error`]. The copy names the same
/// rendezvous with the same rights plus `badge`, which the kernel delivers to the server when its
/// holder sends here, so a server serving many clients on one rendezvous tells them apart.
///
/// Needs `GRANT`, a delegation-class power. A `badge` of 0 (the unbadged value) is
/// [`crate::Error::InvalidArgument`], and a source already badged is [`crate::Error::WrongState`]:
/// a badge is set once (seL4's rule), so a holder can trust the one it was given. A full capability
/// table is [`crate::Error::TableFull`]. The badge rides through a later [`SEND_CAPABILITY`], because
/// that copies the object.
pub const BADGE: u64 = 0x0107;

/// The x1 value from [`RECEIVE_CAPABILITY`] when the message carried no capability.
pub const NO_CAPABILITY: u64 = u64::MAX;

/// **The tag on a receive that delivered a `CALL`'s Reply**, so a `CALL` server can tell a Reply
/// from a delegation. [`RECEIVE_CAPABILITY`] returns it in `x4` exactly when the kernel installed the one-shot
/// [`crate::reply`] it minted for a [`CALL`], with `x1` its slot. Only the kernel writes `x4`: a
/// delegation, a plain [`SEND`], an interrupt signal and a death leave it `0`. **Test this, never
/// `x1 != NO_CAPABILITY`**: a runtime wrapper tests `x4`, never `x1`, and returns a typed Reply.
pub const REPLY_DELIVERED: u64 = 1;
// End of the part generated from method-table.toml.

// `x4` carries both tags, so they must differ from each other and from the untagged `0`.
const _: () = assert!(
    REPLY_DELIVERED != 0
        && REPLY_DELIVERED != super::notification::BOUND
        && super::notification::BOUND != 0
);
