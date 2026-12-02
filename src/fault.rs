/// **The spawn-slot convention**: a supervised child is spawned with its
/// supervision rendezvous in this reserved slot, by [`crate::thread_control_block::CAPABILITY_INSERT`] with
/// an explicit target. At `START` the kernel reads
/// it: a `Rendezvous` capability makes the thread supervised, is recorded as its fault target and
/// is cleared, so the child cannot forge fault messages on it. An empty slot means unsupervised:
/// the thread dies and is reaped at once. It is the last slot, away from the low slots a child's
/// grants fill, so an unsupervised child never lands a working rendezvous here by accident.
pub const FAULT_RENDEZVOUS_SLOT: u64 = super::CAPABILITY_TABLE_SLOTS - 1;

// "The last slot" is the whole claim above; a wrong operator in the line before would still
// compile, so this makes it one that does not (a mutation-survivor triage).
const _: () = assert!(FAULT_RENDEZVOUS_SLOT + 1 == super::CAPABILITY_TABLE_SLOTS);

/// `w0`: the thread faulted. **The message format** of the fault rendezvous: a plain `RECEIVE`
/// of a death gets five words, and `r5` the label (resolved by asking the kernel).
/// ```text
///   w0  event            FAULT, EXIT or ARGUMENT
///   w1  thread id        the dead thread's id. A holder of WRITE on the rendezvous can send these
///                        same words, so a thread id here is proved by REAP taking it
///   w2  program counter  the faulting instruction (0 for a clean exit)
///   w3  address          the faulting address (0 for a clean exit, or a fault with no address);
///                        for ARGUMENT, what was wrong (see EVENT_ARGUMENT)
///   w4  0                reserved; a fault-reply protocol arrives here additively
///   r5  label            x5, a5 or r9: the BADGE on the child's supervision capability, 0 if none
/// ```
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
