/// An IPC rendezvous, page-resident, owned by the caller's budget.
pub const RENDEZVOUS: u64 = 1;

/// An address space: the retyped page **is the L0 root table**, and the
/// memory region it came from becomes the space's backing region, paying for every intermediate
/// page table and revocation record the space ever needs, exactly as an exec-built space's
/// region does. One budget model, decided on challenge: the seL4
/// principle (the user pays, the kernel allocates nothing) in this kernel's idiom, rather
/// than seL4's per-call paging-structure objects, which belong to the explicitness this
/// project deliberately did not copy.
pub const ADDRESS_SPACE: u64 = 2;

/// A thread: the retyped page holds the thread control block, and the object is born an
/// **embryo**, in no queue and not runnable. It becomes a running thread only through
/// [`crate::thread_control_block::CONFIGURE`] (bind an address space or join a process, set entry and stack) and [`crate::thread_control_block::START`].
/// Before `START`, [`crate::thread_control_block::CAPABILITY_INSERT`] grants a thread that is its own process its initial
/// authority; a thread that joins a process holds what that process holds. A half-built thread control block can never
/// run: `START` refuses one with no bound space or no entry.
pub const THREAD_CONTROL_BLOCK: u64 = 3;

/// A notification: a data word and a wait queue, the
/// asynchronous half of IPC. See [`crate::notification`].
pub const NOTIFICATION: u64 = 4;

/// A timer: one deadline and the notification it signals when
/// the deadline passes. See [`crate::timer`].
pub const TIMER: u64 = 5;

/// **A process**: the capability table its threads share,
/// the address space they run in, its threads, and its supervision. The page is the creator's
/// region's, which is what pays for it. `RETYPE_OBJECT`'s second word names the address space the
/// process holds, by a `WRITE` capability that stays with the caller, which can give the process a
/// narrowed copy with [`crate::process::CAPABILITY_INSERT`]. See [`super::process`]. *(Number stable.)*
pub const PROCESS: u64 = 6;
