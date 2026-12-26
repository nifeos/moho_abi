// Generated from method-table.toml by tests/method_table: edit the table, then run
// `MOHO_ABI_REGENERATE=1 cargo test --test method_table`.
/// `invoke(capability, CONFIGURE, entry, user_stack_pointer, address_space_slot)` -> the thread's current-CPU page
/// address, never negative (zero if none could be given). Bind the space in `address_space_slot`
/// and set the EL0 entry and user stack of an embryo thread control block. Needs `WRITE` on both capabilities.
/// Semantics follow the thread system calls as built.
///
/// - **The capability is consumed; the space's name is not**. A space that already has a holder is refused with `WrongState`.
/// - **A process capability with [`rights::BIND`](super::rights::BIND)** instead joins that process,
///   unconsumed; `TableFull` when it already has as many threads as a current-CPU page admits. The thread
///   joins with an empty table: one that holds a capability is refused with `WrongState`, and nothing moves.
///   [`process::CAPABILITY_INSERT`](super::process::CAPABILITY_INSERT) is how the process gets its capabilities.
/// - Word 5 (the sixth) is the first thread pointer: zero or a user address, else `BadPointer`.
pub const CONFIGURE: u64 = 0x0300;

/// `invoke(capability, CAPABILITY_INSERT, capability_slot, rights, target)` -> `child_slot`. Copy the capability in
/// the caller's `capability_slot`, narrowed to `rights`, into the child's capability table, returning the slot
/// it landed in. A thread that is its own process gets its whole initial authority this way, one grant at a
/// time, before it runs. Needs `WRITE` on the thread control block capability and `GRANT` on the inserted capability.
///
/// `WrongState` once the thread has started, and for a thread that has joined a process: that process gets its
/// capabilities through [`process::CAPABILITY_INSERT`](super::process::CAPABILITY_INSERT).
///
/// `target` chooses where the capability lands: **0 places it in the first free slot** (the
/// original behavior, so every existing caller is unchanged), and `n` places it in slot
/// `n - 1`. The explicit target exists for the supervision rendezvous, which a supervisor puts
/// in the reserved [`fault::FAULT_RENDEZVOUS_SLOT`](super::fault::FAULT_RENDEZVOUS_SLOT) rather than wherever
/// first-free happened to fall. `SlotOccupied` if the chosen slot is occupied, `InvalidArgument` if it is
/// past the table, and `TableFull` if `target` is 0 and the child's table has no free slot.
pub const CAPABILITY_INSERT: u64 = 0x0301;

/// `invoke(capability, START, argument_0, argument_1, argument_2)` -> 0. Make the thread runnable: it gets a kernel stack and
/// an entry context and joins the run queue. **The four arguments are the child's four start
/// words**, `x0` to `x3` on aarch64, `a0` to `a3` on RISC-V, and `rdi`, `rsi`, `rdx` and `rcx` on
/// `x86_64`, passed through unconditionally, which is how a builder hands a worker its input. Word 5
/// (the sixth) is the fourth argument, start word 3. A caller with nothing to pass sends zeros.
/// **Refuses a half-built thread** (no bound address space, or no entry) and a started one with
/// `WrongState`: a thread control block must be whole before it runs, and runs once.
/// `SystemTableFull` when the kernel has no kernel stack to give it. Needs `WRITE`.
pub const START: u64 = 0x0302;

/// `invoke(capability, SET_THREAD_POINTER, value, _, _)` -> 0 (seL4's `SetTLSBase`). **Change the thread pointer of the thread this thread control block
/// names**: `TPIDR_EL0` on aarch64, `tp` on riscv64, the `FS` base on `x86_64`. Needs `WRITE`.
///
/// - The target is an embryo, which takes the value when it first runs, or the caller, which takes
///   it before this returns; any other started thread is `WrongState`.
/// - `value` is zero or a user address, else `BadPointer` and nothing changes. The kernel keeps it
///   per thread; a program writing its own register is outside this contract.
///
/// *(Name provisional; number stable.)*
pub const SET_THREAD_POINTER: u64 = 0x0303;

/// `invoke(capability, SUSPEND, _, _, _)` -> 0 (seL4's `TCB_Suspend`). **Stop the thread this thread control block names until a [`RESUME`]**, keeping its
/// registers. Needs `WRITE`: the thread control block capability is the whole authority.
///
/// - **Silent**: nothing reaches the supervision rendezvous that reports deaths.
/// - **Stopped when it returns**, even when the thread was running on another core.
/// - A thread blocked in IPC stays in it, and stops before its next user instruction once it ends.
/// - A thread may suspend itself; the call returns 0 once somebody resumes it. Suspending a
///   suspended thread is 0; an embryo is `WrongState`. A thread that has exited, died or been doomed
///   by a `DESTROY`, and is not yet reaped, is `Gone`; once it is reaped, the capability is `NoSuchSlot`.
pub const SUSPEND: u64 = 0x0304;

/// `invoke(capability, RESUME, _, _, _)` -> 0 (seL4's `TCB_Resume`). **Let a suspended
/// thread run on from where it stopped**: the saved program counter, every register as it was. Not a re-run.
/// Needs `WRITE`.
///
/// Resuming a thread that is not suspended is 0 and changes nothing. An embryo is `WrongState`; a thread that
/// has exited, died or been doomed by a `DESTROY`, and is not yet reaped, is `Gone`; once it is reaped, the
/// capability is `NoSuchSlot`.
pub const RESUME: u64 = 0x0305;
// End of the part generated from method-table.toml.
