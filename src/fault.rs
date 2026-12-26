/// **The spawn-slot convention**: a supervised child is spawned with its
/// supervision rendezvous in this reserved slot, by [`crate::thread_control_block::CAPABILITY_INSERT`] with
/// an explicit target, or by [`crate::process::CAPABILITY_INSERT`] for a thread that has joined a
/// process. At `START` the kernel reads
/// it: a `Rendezvous` capability makes the thread supervised, is recorded as its fault target and
/// is cleared, so the child does not keep it. The child can then send words shaped like a death
/// there only if it is given `WRITE` on that rendezvous another way. An empty slot means
/// unsupervised: the thread dies and is reaped at once. It is the last slot, away from the low
/// slots a child's grants fill, so an unsupervised child never lands a working rendezvous here by
/// accident.
pub const FAULT_RENDEZVOUS_SLOT: u64 = super::CAPABILITY_TABLE_SLOTS - 1;

// "The last slot" is the whole claim above; a wrong operator in the line before would still
// compile, so this makes it one that does not (a mutation-survivor triage).
const _: () = assert!(FAULT_RENDEZVOUS_SLOT + 1 == super::CAPABILITY_TABLE_SLOTS);

/// `w0`: the thread faulted. **The message format** of the fault rendezvous: a plain `RECEIVE`
/// of a death gets five words, and `r5` the label (resolved by asking the kernel).
/// ```text
///   w0  event            FAULT, EXIT or ARGUMENT
///   w1  thread id        the dead thread's id, when the kernel sent the message (see below)
///   w2  program counter  the faulting instruction (0 for a clean exit)
///   w3  address          the faulting address (0 for a clean exit, or a fault with no address);
///                        for ARGUMENT, what was wrong (see EVENT_ARGUMENT)
///   w4  0                reserved; a fault-reply protocol arrives here additively
///   r5  label            x5, a5 or r9: the BADGE on the child's supervision capability, 0 if none
/// ```
///
/// A [`RECEIVE_CAPABILITY`](crate::rendezvous::RECEIVE_CAPABILITY) of a death returns the same
/// words in other registers and no label: `x0` the event, `x1`
/// [`NO_CAPABILITY`](crate::rendezvous::NO_CAPABILITY), `x2` the thread id, `x3` the address, `x4`
/// 0, and `x5` the program counter.
///
/// **These words do not prove that the kernel sent them.** Any holder of
/// [`WRITE`](crate::rights::WRITE) on the rendezvous can [`SEND`](crate::rendezvous::SEND) a `w0`,
/// `w1` and `w2` of its choice; `w3` is then the badge on its capability and `w4` is 0. No send
/// writes `r5` for a plain `RECEIVE`, so an `r5` other than 0 there means the kernel sent the
/// message; an `r5` of 0 does not tell. After a `RECEIVE_CAPABILITY`, `x5` is the sender's word 2
/// and proves nothing. [`REAP`](crate::rendezvous::REAP) answers 0, or
/// [`WrongState`](crate::Error::WrongState), only for a dead thread this rendezvous supervises.
/// That proves the thread is dead, and not the event, program counter or address in the message.
pub const EVENT_FAULT: u64 = 1;
/// `w0`: the thread called `exit` (or was reaped), rather than faulting.
pub const EVENT_EXIT: u64 = 2;
/// `w0`: the thread made a call the interface does not define: an undefined system call number
/// or method number, a bit outside a word's defined bits, or a value outside an enumerated word's
/// list ([`crate::system_call`] holds both). `w1` and `w2` are the thread id and the program
/// counter, as for [`EVENT_FAULT`], and `w3` packs what was wrong:
/// ```text
///   bits 15-0   method number   the low 16 bits of word 1 on invoke, 0 for another system call
///   bits 23-16  system call     the low 8 bits of the system call number
///   bits 29-24  wrong words     bit n set when word n was wrong; 0 when the number itself was
///                               undefined (the system call number, or invoke's method number)
/// ```
/// *(Provisional: the event number, the field names and widths, and the word positions, which
/// follow the fault message's final shape.)*
pub const EVENT_ARGUMENT: u64 = 3;

/// Where the method number sits in an [`EVENT_ARGUMENT`] message's `w3`: bits 15 to 0.
/// *(Name and width provisional.)*
pub const ARGUMENT_METHOD_MASK: u64 = 0xFFFF;
/// The shift of the system call number in an [`EVENT_ARGUMENT`] message's `w3`.
/// *(Name provisional.)*
pub const ARGUMENT_SYSTEM_CALL_SHIFT: u64 = 16;
/// The system call number's field after [`ARGUMENT_SYSTEM_CALL_SHIFT`]: 8 bits.
/// *(Name and width provisional.)*
pub const ARGUMENT_SYSTEM_CALL_MASK: u64 = 0xFF;
/// The shift of the wrong-words mask in an [`EVENT_ARGUMENT`] message's `w3`.
/// *(Name provisional.)*
pub const ARGUMENT_WORDS_SHIFT: u64 = 24;
/// The wrong-words field after [`ARGUMENT_WORDS_SHIFT`]: one bit for each of the six words.
/// *(Name and width provisional.)*
pub const ARGUMENT_WORDS_MASK: u64 = 0x3F;
