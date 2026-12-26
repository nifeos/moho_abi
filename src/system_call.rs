// Generated from method-table.toml by tests/method_table: edit the table, then run
// `MOHO_ABI_REGENERATE=1 cargo test --test method_table`.

/// One call, ready for the trap: the system call number, the six words the crate root's table
/// places in registers, and how to read the six words the kernel answers.
///
/// This crate makes no call itself. A program puts [`number`](Self::number) and
/// [`words`](Self::words) in the registers, traps, and passes the six words it gets back to
/// [`answer`](Self::answer).
#[derive(Debug, Clone, Copy)]
pub struct Call<A> {
    /// The system call number, one of the five at the crate root.
    pub number: u64,
    /// Words 0 to 5, in the registers the crate root's table names.
    pub words: [u64; 6],
    answer: fn([u64; 6]) -> A,
}

impl<A> Call<A> {
    /// Read the six words the kernel answered this call with.
    #[inline]
    pub fn answer(&self, words: [u64; 6]) -> A {
        (self.answer)(words)
    }
}

/// Words 0 to 5 of an answer when word 0 is not negative; otherwise word 0 as the negative
/// [`Error`](crate::Error) code it is, which `Error::try_from` decodes.
fn refusal(words: [u64; 6]) -> Result<[u64; 6], i64> {
    let first = words[0] as i64;
    if first < 0 { Err(first) } else { Ok(words) }
}

/// The bits [`SYSTEM_CALL_EXIT`](crate::SYSTEM_CALL_EXIT) defines in words 0 to 5. A bit outside them faults the caller, so a trap
/// that passes a stale register faults.
pub const EXIT_DEFINED_BITS: [u64; 6] = [u64::MAX, 0, 0, 0, 0, 0];

/// The call [`SYSTEM_CALL_EXIT`](crate::SYSTEM_CALL_EXIT) makes, and how its answer reads.
///
/// It never returns, so its answer has nothing to read.
#[inline]
pub fn exit(code: u64) -> Call<()> {
    Call {
        number: super::SYSTEM_CALL_EXIT,
        words: [code, 0, 0, 0, 0, 0],
        answer: |_| (),
    }
}

/// The bits [`SYSTEM_CALL_YIELD`](crate::SYSTEM_CALL_YIELD) defines in words 0 to 5. A bit outside them faults the caller, so a trap
/// that passes a stale register faults.
pub const YIELD_DEFINED_BITS: [u64; 6] = [0, 0, 0, 0, 0, 0];

/// The call [`SYSTEM_CALL_YIELD`](crate::SYSTEM_CALL_YIELD) makes, and how its answer reads.
///
/// A refusal is the negative word 0, an [`Error`](crate::Error) code.
#[inline]
pub fn yield_now() -> Call<Result<(), i64>> {
    Call {
        number: super::SYSTEM_CALL_YIELD,
        words: [0, 0, 0, 0, 0, 0],
        answer: |words| refusal(words).map(|_| ()),
    }
}

/// The bits [`SYSTEM_CALL_CAPABILITY_DELETE`](crate::SYSTEM_CALL_CAPABILITY_DELETE) defines in words 0 to 5. A bit outside them faults the caller, so a trap
/// that passes a stale register faults.
pub const CAPABILITY_DELETE_DEFINED_BITS: [u64; 6] = [u64::MAX, 0, 0, 0, 0, 0];

/// The call [`SYSTEM_CALL_CAPABILITY_DELETE`](crate::SYSTEM_CALL_CAPABILITY_DELETE) makes, and how its answer reads.
///
/// A refusal is the negative word 0, an [`Error`](crate::Error) code.
#[inline]
pub fn capability_delete(slot: u64) -> Call<Result<(), i64>> {
    Call {
        number: super::SYSTEM_CALL_CAPABILITY_DELETE,
        words: [slot, 0, 0, 0, 0, 0],
        answer: |words| refusal(words).map(|_| ()),
    }
}

/// The bits [`SYSTEM_CALL_EXIT_THREAD`](crate::SYSTEM_CALL_EXIT_THREAD) defines in words 0 to 5. A bit outside them faults the caller, so a trap
/// that passes a stale register faults.
pub const EXIT_THREAD_DEFINED_BITS: [u64; 6] = [u64::MAX, 0, 0, 0, 0, 0];

/// The call [`SYSTEM_CALL_EXIT_THREAD`](crate::SYSTEM_CALL_EXIT_THREAD) makes, and how its answer reads.
///
/// It never returns, so its answer has nothing to read.
#[inline]
pub fn exit_thread(word: u64) -> Call<()> {
    Call {
        number: super::SYSTEM_CALL_EXIT_THREAD,
        words: [word, 0, 0, 0, 0, 0],
        answer: |_| (),
    }
}

/// The typed calls and defined bits of the methods [`rendezvous`](crate::rendezvous) numbers.
pub mod rendezvous {
    /// The bits [`SEND`](crate::rendezvous::SEND) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const SEND_DEFINED_BITS: [u64; 4] = [u64::MAX, u64::MAX, u64::MAX, 0];

    /// The values [`SEND`](crate::rendezvous::SEND) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const SEND_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`SEND`](crate::rendezvous::SEND) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`Gone`](crate::Error::Gone), [`NotPermitted`](crate::Error::NotPermitted).
    #[inline]
    pub fn send(capability: u64, word_0: u64, word_1: u64, word_2: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::rendezvous::SEND, word_0, word_1, word_2, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }

    /// The bits [`RECEIVE`](crate::rendezvous::RECEIVE) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const RECEIVE_DEFINED_BITS: [u64; 4] = [0, 0, 0, 0];

    /// The values [`RECEIVE`](crate::rendezvous::RECEIVE) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const RECEIVE_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`RECEIVE`](crate::rendezvous::RECEIVE) makes, and how its answer reads.
    ///
    /// It answers `word_0` (word 0), `word_1` (word 1), `word_2` (word 2), `badge` (word 3), `tag` (word 4).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`READ`](crate::rights::READ).
    ///
    /// Its own refusals: [`Gone`](crate::Error::Gone).
    #[inline]
    pub fn receive(capability: u64) -> super::Call<Result<[u64; 5], i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::rendezvous::RECEIVE, 0, 0, 0, 0],
            answer: |words| super::refusal(words).map(|words| [words[0], words[1], words[2], words[3], words[4]]),
        }
    }

    /// The bits [`SEND_CAPABILITY`](crate::rendezvous::SEND_CAPABILITY) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const SEND_CAPABILITY_DEFINED_BITS: [u64; 4] = [u64::MAX, super::super::rights::ALL, u64::MAX, 0];

    /// The values [`SEND_CAPABILITY`](crate::rendezvous::SEND_CAPABILITY) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const SEND_CAPABILITY_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`SEND_CAPABILITY`](crate::rendezvous::SEND_CAPABILITY) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`NoSuchSlot`](crate::Error::NoSuchSlot), [`NotPermitted`](crate::Error::NotPermitted), [`Gone`](crate::Error::Gone).
    #[inline]
    pub fn send_capability(capability: u64, capability_slot: u64, rights: u64, word_0: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::rendezvous::SEND_CAPABILITY, capability_slot, rights, word_0, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }

    /// The bits [`RECEIVE_CAPABILITY`](crate::rendezvous::RECEIVE_CAPABILITY) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const RECEIVE_CAPABILITY_DEFINED_BITS: [u64; 4] = [0, 0, 0, 0];

    /// The values [`RECEIVE_CAPABILITY`](crate::rendezvous::RECEIVE_CAPABILITY) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const RECEIVE_CAPABILITY_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`RECEIVE_CAPABILITY`](crate::rendezvous::RECEIVE_CAPABILITY) makes, and how its answer reads.
    ///
    /// It answers `word_0` (word 0), `capability_slot` (word 1), `word_1` (word 2), `badge` (word 3), `tag` (word 4), `word_2` (word 5).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`READ`](crate::rights::READ).
    ///
    /// Its own refusals: [`Gone`](crate::Error::Gone), [`TableFull`](crate::Error::TableFull).
    #[inline]
    pub fn receive_capability(capability: u64) -> super::Call<Result<[u64; 6], i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::rendezvous::RECEIVE_CAPABILITY, 0, 0, 0, 0],
            answer: |words| super::refusal(words).map(|words| [words[0], words[1], words[2], words[3], words[4], words[5]]),
        }
    }

    /// The bits [`CALL`](crate::rendezvous::CALL) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const CALL_DEFINED_BITS: [u64; 4] = [u64::MAX, u64::MAX, 0, 0];

    /// The values [`CALL`](crate::rendezvous::CALL) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const CALL_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`CALL`](crate::rendezvous::CALL) makes, and how its answer reads.
    ///
    /// It answers `reply_0` (word 0), `reply_1` (word 1), `capability_slot` (word 2).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`Gone`](crate::Error::Gone), [`NotPermitted`](crate::Error::NotPermitted).
    #[inline]
    pub fn call(capability: u64, word_0: u64, word_1: u64) -> super::Call<Result<[u64; 3], i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::rendezvous::CALL, word_0, word_1, 0, 0],
            answer: |words| super::refusal(words).map(|words| [words[0], words[1], words[2]]),
        }
    }

    /// The bits [`REAP`](crate::rendezvous::REAP) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const REAP_DEFINED_BITS: [u64; 4] = [u64::MAX, 0, 0, 0];

    /// The values [`REAP`](crate::rendezvous::REAP) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const REAP_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`REAP`](crate::rendezvous::REAP) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`READ`](crate::rights::READ).
    ///
    /// Its own refusals: [`StillAlive`](crate::Error::StillAlive), [`NotSupervised`](crate::Error::NotSupervised), [`WrongState`](crate::Error::WrongState), [`NotPermitted`](crate::Error::NotPermitted).
    #[inline]
    pub fn reap(capability: u64, thread_id: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::rendezvous::REAP, thread_id, 0, 0, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }

    /// The bits [`SURVEY`](crate::rendezvous::SURVEY) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const SURVEY_DEFINED_BITS: [u64; 4] = [u64::MAX, super::super::survey::record::STATE | super::super::survey::record::PLACEMENT | super::super::survey::record::CPU_TIME | super::super::survey::record::PROCESS, 0, 0];

    /// The values [`SURVEY`](crate::rendezvous::SURVEY) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const SURVEY_DEFINED_VALUES: [&[u64]; 4] = [&[], &[super::super::survey::record::STATE, super::super::survey::record::PLACEMENT, super::super::survey::record::CPU_TIME, super::super::survey::record::PROCESS], &[], &[]];

    /// The call [`SURVEY`](crate::rendezvous::SURVEY) makes, and how its answer reads.
    ///
    /// It answers `next_cursor` (word 0), `thread_id` (word 1), `word` (word 2).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`ENUMERATE`](crate::rights::ENUMERATE).
    #[inline]
    pub fn survey(capability: u64, cursor: u64, record: u64) -> super::Call<Result<[u64; 3], i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::rendezvous::SURVEY, cursor, record, 0, 0],
            answer: |words| super::refusal(words).map(|words| [words[0], words[1], words[2]]),
        }
    }

    /// The bits [`BADGE`](crate::rendezvous::BADGE) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const BADGE_DEFINED_BITS: [u64; 4] = [u64::MAX, 0, 0, 0];

    /// The values [`BADGE`](crate::rendezvous::BADGE) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const BADGE_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`BADGE`](crate::rendezvous::BADGE) makes, and how its answer reads.
    ///
    /// It answers `slot` (word 0).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`GRANT`](crate::rights::GRANT).
    ///
    /// Its own refusals: [`InvalidArgument`](crate::Error::InvalidArgument), [`WrongState`](crate::Error::WrongState), [`TableFull`](crate::Error::TableFull).
    #[inline]
    pub fn badge(capability: u64, badge: u64) -> super::Call<Result<u64, i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::rendezvous::BADGE, badge, 0, 0, 0],
            answer: |words| super::refusal(words).map(|words| words[0]),
        }
    }
}

/// The typed calls and defined bits of the methods [`reply`](crate::reply) numbers.
pub mod reply {
    /// The bits [`REPLY`](crate::reply::REPLY) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const REPLY_DEFINED_BITS: [u64; 4] = [u64::MAX, u64::MAX, 0, 0];

    /// The values [`REPLY`](crate::reply::REPLY) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const REPLY_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`REPLY`](crate::reply::REPLY) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    #[inline]
    pub fn reply(capability: u64, reply_0: u64, reply_1: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::reply::REPLY, reply_0, reply_1, 0, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }

    /// The bits [`REPLY_CAPABILITY`](crate::reply::REPLY_CAPABILITY) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const REPLY_CAPABILITY_DEFINED_BITS: [u64; 4] = [u64::MAX, u64::MAX, u64::MAX, 0];

    /// The values [`REPLY_CAPABILITY`](crate::reply::REPLY_CAPABILITY) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const REPLY_CAPABILITY_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`REPLY_CAPABILITY`](crate::reply::REPLY_CAPABILITY) makes, and how its answer reads.
    ///
    /// It answers `caller_not_waiting` (word 0).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`NoSuchSlot`](crate::Error::NoSuchSlot), [`NotPermitted`](crate::Error::NotPermitted), [`TableFull`](crate::Error::TableFull).
    #[inline]
    pub fn reply_capability(capability: u64, reply_0: u64, reply_1: u64, capability_slot: u64) -> super::Call<Result<u64, i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::reply::REPLY_CAPABILITY, reply_0, reply_1, capability_slot, 0],
            answer: |words| super::refusal(words).map(|words| words[0]),
        }
    }
}

/// The typed calls and defined bits of the methods [`memory_region`](crate::memory_region) numbers.
pub mod memory_region {
    /// The bits [`MAP`](crate::memory_region::MAP) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const MAP_DEFINED_BITS: [u64; 4] = [u64::MAX, super::super::address_space::MAP_READ_WRITE, 0, 0];

    /// The values [`MAP`](crate::memory_region::MAP) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const MAP_DEFINED_VALUES: [&[u64]; 4] = [&[], &[super::super::address_space::MAP_READ_WRITE], &[], &[]];

    /// The call [`MAP`](crate::memory_region::MAP) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`OutOfMemory`](crate::Error::OutOfMemory), [`BadPointer`](crate::Error::BadPointer).
    #[inline]
    pub fn map(capability: u64, virtual_address: memory_address_kinds::VirtualCpuAddress, mode: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::memory_region::MAP, virtual_address.get(), mode, 0, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }

    /// The bits [`RETYPE`](crate::memory_region::RETYPE) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const RETYPE_DEFINED_BITS: [u64; 4] = [u64::MAX, 0, 0, 0];

    /// The values [`RETYPE`](crate::memory_region::RETYPE) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const RETYPE_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`RETYPE`](crate::memory_region::RETYPE) makes, and how its answer reads.
    ///
    /// It answers `slot` (word 0).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`OutOfMemory`](crate::Error::OutOfMemory), [`TableFull`](crate::Error::TableFull).
    #[inline]
    pub fn retype(capability: u64, pages: u64) -> super::Call<Result<u64, i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::memory_region::RETYPE, pages, 0, 0, 0],
            answer: |words| super::refusal(words).map(|words| words[0]),
        }
    }

    /// The bits [`RETYPE_OBJECT`](crate::memory_region::RETYPE_OBJECT) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const RETYPE_OBJECT_DEFINED_BITS: [u64; 4] = [super::super::object_type::RENDEZVOUS | super::super::object_type::ADDRESS_SPACE | super::super::object_type::THREAD_CONTROL_BLOCK | super::super::object_type::NOTIFICATION | super::super::object_type::TIMER | super::super::object_type::PROCESS, u64::MAX, u64::MAX, 0];

    /// The values [`RETYPE_OBJECT`](crate::memory_region::RETYPE_OBJECT) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const RETYPE_OBJECT_DEFINED_VALUES: [&[u64]; 4] = [&[super::super::object_type::RENDEZVOUS, super::super::object_type::ADDRESS_SPACE, super::super::object_type::THREAD_CONTROL_BLOCK, super::super::object_type::NOTIFICATION, super::super::object_type::TIMER, super::super::object_type::PROCESS], &[], &[], &[]];

    /// The call [`RETYPE_OBJECT`](crate::memory_region::RETYPE_OBJECT) makes, and how its answer reads.
    ///
    /// It answers `slot` (word 0).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`OutOfMemory`](crate::Error::OutOfMemory), [`SystemTableFull`](crate::Error::SystemTableFull), [`TableFull`](crate::Error::TableFull), [`NoSuchSlot`](crate::Error::NoSuchSlot), [`WrongObject`](crate::Error::WrongObject), [`NotPermitted`](crate::Error::NotPermitted), [`WrongState`](crate::Error::WrongState).
    #[inline]
    pub fn retype_object(capability: u64, object_type: u64, space: u64, floor: u64) -> super::Call<Result<u64, i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::memory_region::RETYPE_OBJECT, object_type, space, floor, 0],
            answer: |words| super::refusal(words).map(|words| words[0]),
        }
    }

    /// The bits [`SPLIT`](crate::memory_region::SPLIT) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const SPLIT_DEFINED_BITS: [u64; 4] = [u64::MAX, 0, 0, 0];

    /// The values [`SPLIT`](crate::memory_region::SPLIT) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const SPLIT_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`SPLIT`](crate::memory_region::SPLIT) makes, and how its answer reads.
    ///
    /// It answers `slot` (word 0).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`OutOfMemory`](crate::Error::OutOfMemory), [`SystemTableFull`](crate::Error::SystemTableFull), [`TableFull`](crate::Error::TableFull).
    #[inline]
    pub fn split(capability: u64, pages: u64) -> super::Call<Result<u64, i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::memory_region::SPLIT, pages, 0, 0, 0],
            answer: |words| super::refusal(words).map(|words| words[0]),
        }
    }

    /// The bits [`DESTROY`](crate::memory_region::DESTROY) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const DESTROY_DEFINED_BITS: [u64; 4] = [0, 0, 0, 0];

    /// The values [`DESTROY`](crate::memory_region::DESTROY) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const DESTROY_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`DESTROY`](crate::memory_region::DESTROY) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`WrongState`](crate::Error::WrongState).
    #[inline]
    pub fn destroy(capability: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::memory_region::DESTROY, 0, 0, 0, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }

    /// The bits [`DESTROY_SUBTREE`](crate::memory_region::DESTROY_SUBTREE) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const DESTROY_SUBTREE_DEFINED_BITS: [u64; 4] = [0, 0, 0, 0];

    /// The values [`DESTROY_SUBTREE`](crate::memory_region::DESTROY_SUBTREE) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const DESTROY_SUBTREE_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`DESTROY_SUBTREE`](crate::memory_region::DESTROY_SUBTREE) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`WrongState`](crate::Error::WrongState).
    #[inline]
    pub fn destroy_subtree(capability: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::memory_region::DESTROY_SUBTREE, 0, 0, 0, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }

    /// The bits [`USAGE`](crate::memory_region::USAGE) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const USAGE_DEFINED_BITS: [u64; 4] = [super::super::usage::SIZE_PAGES | super::super::usage::COMMITTED | super::super::usage::FRAMES | super::super::usage::RENDEZVOUS | super::super::usage::ADDRESS_SPACES | super::super::usage::THREADS | super::super::usage::CHILDREN, 0, 0, 0];

    /// The values [`USAGE`](crate::memory_region::USAGE) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const USAGE_DEFINED_VALUES: [&[u64]; 4] = [&[super::super::usage::SIZE_PAGES, super::super::usage::COMMITTED, super::super::usage::FRAMES, super::super::usage::RENDEZVOUS, super::super::usage::ADDRESS_SPACES, super::super::usage::THREADS, super::super::usage::CHILDREN], &[], &[], &[]];

    /// The call [`USAGE`](crate::memory_region::USAGE) makes, and how its answer reads.
    ///
    /// It answers `pages` (word 0).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`ENUMERATE`](crate::rights::ENUMERATE).
    ///
    /// Its own refusals: [`Gone`](crate::Error::Gone).
    #[inline]
    pub fn usage(capability: u64, record: u64) -> super::Call<Result<u64, i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::memory_region::USAGE, record, 0, 0, 0],
            answer: |words| super::refusal(words).map(|words| words[0]),
        }
    }
}

/// The typed calls and defined bits of the methods [`page_frame`](crate::page_frame) numbers.
pub mod page_frame {
    /// The bits [`MAP`](crate::page_frame::MAP) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const MAP_DEFINED_BITS: [u64; 4] = [u64::MAX, super::super::address_space::MAP_READ_ONLY | super::super::address_space::MAP_READ_WRITE, u64::MAX, 0];

    /// The values [`MAP`](crate::page_frame::MAP) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const MAP_DEFINED_VALUES: [&[u64]; 4] = [&[], &[super::super::address_space::MAP_READ_ONLY, super::super::address_space::MAP_READ_WRITE], &[], &[]];

    /// The call [`MAP`](crate::page_frame::MAP) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`READ`](crate::rights::READ), [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`BadPointer`](crate::Error::BadPointer), [`OutOfMemory`](crate::Error::OutOfMemory), [`NotPermitted`](crate::Error::NotPermitted), [`NoSuchSlot`](crate::Error::NoSuchSlot), [`WrongObject`](crate::Error::WrongObject).
    #[inline]
    pub fn map(capability: u64, virtual_address: memory_address_kinds::VirtualCpuAddress, mode: u64, memory_region_slot: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::page_frame::MAP, virtual_address.get(), mode, memory_region_slot, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }

    /// The bits [`REVOKE`](crate::page_frame::REVOKE) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const REVOKE_DEFINED_BITS: [u64; 4] = [0, 0, 0, 0];

    /// The values [`REVOKE`](crate::page_frame::REVOKE) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const REVOKE_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`REVOKE`](crate::page_frame::REVOKE) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`GRANT`](crate::rights::GRANT).
    #[inline]
    pub fn revoke(capability: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::page_frame::REVOKE, 0, 0, 0, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }

    /// The bits [`SLICE`](crate::page_frame::SLICE) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const SLICE_DEFINED_BITS: [u64; 4] = [u64::MAX, u64::MAX, 0, 0];

    /// The values [`SLICE`](crate::page_frame::SLICE) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const SLICE_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`SLICE`](crate::page_frame::SLICE) makes, and how its answer reads.
    ///
    /// It answers `slot` (word 0).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`GRANT`](crate::rights::GRANT).
    ///
    /// Its own refusals: [`InvalidArgument`](crate::Error::InvalidArgument), [`TableFull`](crate::Error::TableFull).
    #[inline]
    pub fn slice(capability: u64, first: u64, count: u64) -> super::Call<Result<u64, i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::page_frame::SLICE, first, count, 0, 0],
            answer: |words| super::refusal(words).map(|words| words[0]),
        }
    }
}

/// The typed calls and defined bits of the methods [`address_space`](crate::address_space) numbers.
pub mod address_space {
    /// The bits [`MAP_INTO`](crate::address_space::MAP_INTO) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const MAP_INTO_DEFINED_BITS: [u64; 4] = [u64::MAX, super::super::address_space::MAP_READ_ONLY | super::super::address_space::MAP_READ_WRITE | super::super::address_space::MAP_CODE, u64::MAX, 0];

    /// The values [`MAP_INTO`](crate::address_space::MAP_INTO) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const MAP_INTO_DEFINED_VALUES: [&[u64]; 4] = [&[], &[super::super::address_space::MAP_READ_ONLY, super::super::address_space::MAP_READ_WRITE, super::super::address_space::MAP_CODE], &[], &[]];

    /// The call [`MAP_INTO`](crate::address_space::MAP_INTO) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`OutOfMemory`](crate::Error::OutOfMemory), [`NotPermitted`](crate::Error::NotPermitted), [`NoSuchSlot`](crate::Error::NoSuchSlot), [`WrongObject`](crate::Error::WrongObject), [`BadPointer`](crate::Error::BadPointer).
    #[inline]
    pub fn map_into(capability: u64, virtual_address: memory_address_kinds::VirtualCpuAddress, mode: u64, frame_slot: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::address_space::MAP_INTO, virtual_address.get(), mode, frame_slot, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }

    /// The bits [`LIST`](crate::address_space::LIST) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const LIST_DEFINED_BITS: [u64; 4] = [u64::MAX, 0, 0, 0];

    /// The values [`LIST`](crate::address_space::LIST) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const LIST_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`LIST`](crate::address_space::LIST) makes, and how its answer reads.
    ///
    /// It answers `next_cursor` (word 0), `virtual_address` (word 1), `kind` (word 2).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`ENUMERATE`](crate::rights::ENUMERATE).
    ///
    /// Its own refusals: [`InvalidArgument`](crate::Error::InvalidArgument).
    #[inline]
    pub fn list(capability: u64, cursor: memory_address_kinds::VirtualCpuAddress) -> super::Call<Result<(memory_address_kinds::VirtualCpuAddress, memory_address_kinds::VirtualCpuAddress, u64), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::address_space::LIST, cursor.get(), 0, 0, 0],
            answer: |words| super::refusal(words).map(|words| (memory_address_kinds::VirtualCpuAddress::new(words[0]), memory_address_kinds::VirtualCpuAddress::new(words[1]), words[2])),
        }
    }

    /// The bits [`UNMAP`](crate::address_space::UNMAP) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const UNMAP_DEFINED_BITS: [u64; 4] = [u64::MAX, 0, 0, 0];

    /// The values [`UNMAP`](crate::address_space::UNMAP) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const UNMAP_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`UNMAP`](crate::address_space::UNMAP) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`BadPointer`](crate::Error::BadPointer), [`InvalidArgument`](crate::Error::InvalidArgument).
    #[inline]
    pub fn unmap(capability: u64, virtual_address: memory_address_kinds::VirtualCpuAddress) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::address_space::UNMAP, virtual_address.get(), 0, 0, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }

    /// The bits [`ADDRESS_WAIT`](crate::address_space::ADDRESS_WAIT) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const ADDRESS_WAIT_DEFINED_BITS: [u64; 4] = [u64::MAX, super::super::address_wait::PRIVATE | super::super::address_wait::WIDTH_32_BITS, 0xFFFF_FFFF, 0];

    /// The values [`ADDRESS_WAIT`](crate::address_space::ADDRESS_WAIT) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const ADDRESS_WAIT_DEFINED_VALUES: [&[u64]; 4] = [&[], &[super::super::address_wait::PRIVATE | super::super::address_wait::WIDTH_32_BITS], &[], &[]];

    /// The call [`ADDRESS_WAIT`](crate::address_space::ADDRESS_WAIT) makes, and how its answer reads.
    ///
    /// It answers `mismatched` (word 0).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`READ`](crate::rights::READ).
    ///
    /// Its own refusals: [`InvalidArgument`](crate::Error::InvalidArgument), [`BadPointer`](crate::Error::BadPointer), [`Gone`](crate::Error::Gone).
    #[inline]
    pub fn address_wait(capability: u64, virtual_address: memory_address_kinds::VirtualCpuAddress, flags: u64, expected: u64) -> super::Call<Result<u64, i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::address_space::ADDRESS_WAIT, virtual_address.get(), flags, expected, 0],
            answer: |words| super::refusal(words).map(|words| words[0]),
        }
    }

    /// The bits [`ADDRESS_WAKE`](crate::address_space::ADDRESS_WAKE) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const ADDRESS_WAKE_DEFINED_BITS: [u64; 4] = [u64::MAX, super::super::address_wait::PRIVATE | super::super::address_wait::WIDTH_32_BITS, u64::MAX, 0];

    /// The values [`ADDRESS_WAKE`](crate::address_space::ADDRESS_WAKE) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const ADDRESS_WAKE_DEFINED_VALUES: [&[u64]; 4] = [&[], &[super::super::address_wait::PRIVATE | super::super::address_wait::WIDTH_32_BITS], &[], &[]];

    /// The call [`ADDRESS_WAKE`](crate::address_space::ADDRESS_WAKE) makes, and how its answer reads.
    ///
    /// It answers `woken` (word 0).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`READ`](crate::rights::READ).
    ///
    /// Its own refusals: [`InvalidArgument`](crate::Error::InvalidArgument), [`BadPointer`](crate::Error::BadPointer).
    #[inline]
    pub fn address_wake(capability: u64, virtual_address: memory_address_kinds::VirtualCpuAddress, flags: u64, count: u64) -> super::Call<Result<u64, i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::address_space::ADDRESS_WAKE, virtual_address.get(), flags, count, 0],
            answer: |words| super::refusal(words).map(|words| words[0]),
        }
    }
}

/// The typed calls and defined bits of the methods [`thread_control_block`](crate::thread_control_block) numbers.
pub mod thread_control_block {
    /// The bits [`CONFIGURE`](crate::thread_control_block::CONFIGURE) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const CONFIGURE_DEFINED_BITS: [u64; 4] = [u64::MAX, u64::MAX, u64::MAX, u64::MAX];

    /// The values [`CONFIGURE`](crate::thread_control_block::CONFIGURE) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const CONFIGURE_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`CONFIGURE`](crate::thread_control_block::CONFIGURE) makes, and how its answer reads.
    ///
    /// It answers `current_cpu_page` (word 0).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`WrongObject`](crate::Error::WrongObject), [`WrongState`](crate::Error::WrongState), [`TableFull`](crate::Error::TableFull), [`BadPointer`](crate::Error::BadPointer), [`NoSuchSlot`](crate::Error::NoSuchSlot), [`NotPermitted`](crate::Error::NotPermitted), [`Gone`](crate::Error::Gone).
    #[inline]
    pub fn configure(capability: u64, entry: memory_address_kinds::VirtualCpuAddress, user_stack_pointer: memory_address_kinds::VirtualCpuAddress, address_space_slot: u64, thread_pointer: memory_address_kinds::VirtualCpuAddress) -> super::Call<Result<memory_address_kinds::VirtualCpuAddress, i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::thread_control_block::CONFIGURE, entry.get(), user_stack_pointer.get(), address_space_slot, thread_pointer.get()],
            answer: |words| super::refusal(words).map(|words| memory_address_kinds::VirtualCpuAddress::new(words[0])),
        }
    }

    /// The bits [`CAPABILITY_INSERT`](crate::thread_control_block::CAPABILITY_INSERT) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const CAPABILITY_INSERT_DEFINED_BITS: [u64; 4] = [u64::MAX, super::super::rights::ALL, u64::MAX, 0];

    /// The values [`CAPABILITY_INSERT`](crate::thread_control_block::CAPABILITY_INSERT) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const CAPABILITY_INSERT_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`CAPABILITY_INSERT`](crate::thread_control_block::CAPABILITY_INSERT) makes, and how its answer reads.
    ///
    /// It answers `child_slot` (word 0).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`WrongState`](crate::Error::WrongState), [`TableFull`](crate::Error::TableFull), [`SlotOccupied`](crate::Error::SlotOccupied), [`InvalidArgument`](crate::Error::InvalidArgument), [`NoSuchSlot`](crate::Error::NoSuchSlot), [`WrongObject`](crate::Error::WrongObject), [`NotPermitted`](crate::Error::NotPermitted).
    #[inline]
    pub fn capability_insert(capability: u64, capability_slot: u64, rights: u64, target: u64) -> super::Call<Result<u64, i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::thread_control_block::CAPABILITY_INSERT, capability_slot, rights, target, 0],
            answer: |words| super::refusal(words).map(|words| words[0]),
        }
    }

    /// The bits [`START`](crate::thread_control_block::START) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const START_DEFINED_BITS: [u64; 4] = [u64::MAX, u64::MAX, u64::MAX, u64::MAX];

    /// The values [`START`](crate::thread_control_block::START) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const START_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`START`](crate::thread_control_block::START) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`WrongState`](crate::Error::WrongState), [`SystemTableFull`](crate::Error::SystemTableFull), [`Gone`](crate::Error::Gone), [`NoSuchSlot`](crate::Error::NoSuchSlot).
    #[inline]
    pub fn start(capability: u64, argument_0: u64, argument_1: u64, argument_2: u64, argument_3: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::thread_control_block::START, argument_0, argument_1, argument_2, argument_3],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }

    /// The bits [`SET_THREAD_POINTER`](crate::thread_control_block::SET_THREAD_POINTER) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const SET_THREAD_POINTER_DEFINED_BITS: [u64; 4] = [u64::MAX, 0, 0, 0];

    /// The values [`SET_THREAD_POINTER`](crate::thread_control_block::SET_THREAD_POINTER) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const SET_THREAD_POINTER_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`SET_THREAD_POINTER`](crate::thread_control_block::SET_THREAD_POINTER) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`WrongState`](crate::Error::WrongState), [`BadPointer`](crate::Error::BadPointer), [`NoSuchSlot`](crate::Error::NoSuchSlot).
    #[inline]
    pub fn set_thread_pointer(capability: u64, value: memory_address_kinds::VirtualCpuAddress) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::thread_control_block::SET_THREAD_POINTER, value.get(), 0, 0, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }

    /// The bits [`SUSPEND`](crate::thread_control_block::SUSPEND) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const SUSPEND_DEFINED_BITS: [u64; 4] = [0, 0, 0, 0];

    /// The values [`SUSPEND`](crate::thread_control_block::SUSPEND) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const SUSPEND_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`SUSPEND`](crate::thread_control_block::SUSPEND) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`WrongState`](crate::Error::WrongState), [`Gone`](crate::Error::Gone), [`NoSuchSlot`](crate::Error::NoSuchSlot).
    #[inline]
    pub fn suspend(capability: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::thread_control_block::SUSPEND, 0, 0, 0, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }

    /// The bits [`RESUME`](crate::thread_control_block::RESUME) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const RESUME_DEFINED_BITS: [u64; 4] = [0, 0, 0, 0];

    /// The values [`RESUME`](crate::thread_control_block::RESUME) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const RESUME_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`RESUME`](crate::thread_control_block::RESUME) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`WrongState`](crate::Error::WrongState), [`Gone`](crate::Error::Gone), [`NoSuchSlot`](crate::Error::NoSuchSlot).
    #[inline]
    pub fn resume(capability: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::thread_control_block::RESUME, 0, 0, 0, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }
}

/// The typed calls and defined bits of the methods [`process`](crate::process) numbers.
pub mod process {
    /// The bits [`DESTROY`](crate::process::DESTROY) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const DESTROY_DEFINED_BITS: [u64; 4] = [0, 0, 0, 0];

    /// The values [`DESTROY`](crate::process::DESTROY) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const DESTROY_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`DESTROY`](crate::process::DESTROY) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`Gone`](crate::Error::Gone).
    #[inline]
    pub fn destroy(capability: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::process::DESTROY, 0, 0, 0, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }

    /// The bits [`CAPABILITY_INSERT`](crate::process::CAPABILITY_INSERT) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const CAPABILITY_INSERT_DEFINED_BITS: [u64; 4] = [u64::MAX, super::super::rights::ALL, u64::MAX, 0];

    /// The values [`CAPABILITY_INSERT`](crate::process::CAPABILITY_INSERT) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const CAPABILITY_INSERT_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`CAPABILITY_INSERT`](crate::process::CAPABILITY_INSERT) makes, and how its answer reads.
    ///
    /// It answers `slot` (word 0).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`BIND`](crate::rights::BIND).
    ///
    /// Its own refusals: [`NoSuchSlot`](crate::Error::NoSuchSlot), [`NotPermitted`](crate::Error::NotPermitted), [`Gone`](crate::Error::Gone), [`WrongState`](crate::Error::WrongState), [`SlotOccupied`](crate::Error::SlotOccupied), [`InvalidArgument`](crate::Error::InvalidArgument), [`TableFull`](crate::Error::TableFull).
    #[inline]
    pub fn capability_insert(capability: u64, capability_slot: u64, rights: u64, target: u64) -> super::Call<Result<u64, i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::process::CAPABILITY_INSERT, capability_slot, rights, target, 0],
            answer: |words| super::refusal(words).map(|words| words[0]),
        }
    }
}

/// The typed calls and defined bits of the methods [`notification`](crate::notification) numbers.
pub mod notification {
    /// The bits [`SIGNAL`](crate::notification::SIGNAL) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const SIGNAL_DEFINED_BITS: [u64; 4] = [u64::MAX, 0, 0, 0];

    /// The values [`SIGNAL`](crate::notification::SIGNAL) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const SIGNAL_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`SIGNAL`](crate::notification::SIGNAL) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`Gone`](crate::Error::Gone).
    #[inline]
    pub fn signal(capability: u64, bits: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::notification::SIGNAL, bits, 0, 0, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }

    /// The bits [`WAIT`](crate::notification::WAIT) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const WAIT_DEFINED_BITS: [u64; 4] = [0, 0, 0, 0];

    /// The values [`WAIT`](crate::notification::WAIT) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const WAIT_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`WAIT`](crate::notification::WAIT) makes, and how its answer reads.
    ///
    /// It answers `word` (word 0).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`READ`](crate::rights::READ).
    ///
    /// Its own refusals: [`Gone`](crate::Error::Gone).
    #[inline]
    pub fn wait(capability: u64) -> super::Call<Result<u64, i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::notification::WAIT, 0, 0, 0, 0],
            answer: |words| super::refusal(words).map(|words| words[0]),
        }
    }

    /// The bits [`POLL`](crate::notification::POLL) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const POLL_DEFINED_BITS: [u64; 4] = [0, 0, 0, 0];

    /// The values [`POLL`](crate::notification::POLL) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const POLL_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`POLL`](crate::notification::POLL) makes, and how its answer reads.
    ///
    /// It answers `word` (word 0).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`READ`](crate::rights::READ).
    ///
    /// Its own refusals: [`Gone`](crate::Error::Gone).
    #[inline]
    pub fn poll(capability: u64) -> super::Call<Result<u64, i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::notification::POLL, 0, 0, 0, 0],
            answer: |words| super::refusal(words).map(|words| words[0]),
        }
    }

    /// The bits [`BIND`](crate::notification::BIND) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const BIND_DEFINED_BITS: [u64; 4] = [u64::MAX, 0, 0, 0];

    /// The values [`BIND`](crate::notification::BIND) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const BIND_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`BIND`](crate::notification::BIND) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`WrongState`](crate::Error::WrongState), [`NotPermitted`](crate::Error::NotPermitted), [`WrongObject`](crate::Error::WrongObject), [`Gone`](crate::Error::Gone), [`NoSuchSlot`](crate::Error::NoSuchSlot).
    #[inline]
    pub fn bind(capability: u64, thread_control_block_slot: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::notification::BIND, thread_control_block_slot, 0, 0, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }
}

/// The typed calls and defined bits of the methods [`timer`](crate::timer) numbers.
pub mod timer {
    /// The bits [`ARM`](crate::timer::ARM) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const ARM_DEFINED_BITS: [u64; 4] = [u64::MAX, u64::MAX, u64::MAX, 0];

    /// The values [`ARM`](crate::timer::ARM) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const ARM_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`ARM`](crate::timer::ARM) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`WrongObject`](crate::Error::WrongObject), [`NotPermitted`](crate::Error::NotPermitted), [`NoSuchSlot`](crate::Error::NoSuchSlot), [`Gone`](crate::Error::Gone).
    #[inline]
    pub fn arm(capability: u64, deadline: u64, notification_slot: u64, bits: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::timer::ARM, deadline, notification_slot, bits, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }

    /// The bits [`CANCEL`](crate::timer::CANCEL) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const CANCEL_DEFINED_BITS: [u64; 4] = [0, 0, 0, 0];

    /// The values [`CANCEL`](crate::timer::CANCEL) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const CANCEL_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`CANCEL`](crate::timer::CANCEL) makes, and how its answer reads.
    ///
    /// It answers `was_armed` (word 0).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`Gone`](crate::Error::Gone).
    #[inline]
    pub fn cancel(capability: u64) -> super::Call<Result<u64, i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::timer::CANCEL, 0, 0, 0, 0],
            answer: |words| super::refusal(words).map(|words| words[0]),
        }
    }
}

/// The typed calls and defined bits of the methods [`interrupt`](crate::interrupt) numbers.
pub mod interrupt {
    /// The bits [`WAIT`](crate::interrupt::WAIT) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const WAIT_DEFINED_BITS: [u64; 4] = [0, 0, 0, 0];

    /// The values [`WAIT`](crate::interrupt::WAIT) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const WAIT_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`WAIT`](crate::interrupt::WAIT) makes, and how its answer reads.
    ///
    /// It answers `fired` (word 0).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`READ`](crate::rights::READ).
    ///
    /// Its own refusals: [`WrongState`](crate::Error::WrongState).
    #[inline]
    pub fn wait(capability: u64) -> super::Call<Result<u64, i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::interrupt::WAIT, 0, 0, 0, 0],
            answer: |words| super::refusal(words).map(|words| words[0]),
        }
    }

    /// The bits [`ACKNOWLEDGE`](crate::interrupt::ACKNOWLEDGE) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const ACKNOWLEDGE_DEFINED_BITS: [u64; 4] = [0, 0, 0, 0];

    /// The values [`ACKNOWLEDGE`](crate::interrupt::ACKNOWLEDGE) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const ACKNOWLEDGE_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`ACKNOWLEDGE`](crate::interrupt::ACKNOWLEDGE) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`READ`](crate::rights::READ).
    #[inline]
    pub fn acknowledge(capability: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::interrupt::ACKNOWLEDGE, 0, 0, 0, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }
}

/// The typed calls and defined bits of the methods [`virtual_io`](crate::virtual_io) numbers.
pub mod virtual_io {
    /// The bits [`READ_REGISTER`](crate::virtual_io::READ_REGISTER) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const READ_REGISTER_DEFINED_BITS: [u64; 4] = [u64::MAX, 0, 0, 0];

    /// The values [`READ_REGISTER`](crate::virtual_io::READ_REGISTER) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const READ_REGISTER_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`READ_REGISTER`](crate::virtual_io::READ_REGISTER) makes, and how its answer reads.
    ///
    /// It answers `value` (word 0).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`InvalidArgument`](crate::Error::InvalidArgument).
    #[inline]
    pub fn read_register(capability: u64, offset: u64) -> super::Call<Result<u64, i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::virtual_io::READ_REGISTER, offset, 0, 0, 0],
            answer: |words| super::refusal(words).map(|words| words[0]),
        }
    }

    /// The bits [`WRITE_REGISTER`](crate::virtual_io::WRITE_REGISTER) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const WRITE_REGISTER_DEFINED_BITS: [u64; 4] = [u64::MAX, u64::MAX, 0, 0];

    /// The values [`WRITE_REGISTER`](crate::virtual_io::WRITE_REGISTER) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const WRITE_REGISTER_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`WRITE_REGISTER`](crate::virtual_io::WRITE_REGISTER) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`InvalidArgument`](crate::Error::InvalidArgument).
    #[inline]
    pub fn write_register(capability: u64, offset: u64, value: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::virtual_io::WRITE_REGISTER, offset, value, 0, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }

    /// The bits [`SETUP_QUEUE`](crate::virtual_io::SETUP_QUEUE) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const SETUP_QUEUE_DEFINED_BITS: [u64; 4] = [u64::MAX, u64::MAX, 0, 0];

    /// The values [`SETUP_QUEUE`](crate::virtual_io::SETUP_QUEUE) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const SETUP_QUEUE_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`SETUP_QUEUE`](crate::virtual_io::SETUP_QUEUE) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`InvalidArgument`](crate::Error::InvalidArgument).
    #[inline]
    pub fn setup_queue(capability: u64, entries: u64, queue: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::virtual_io::SETUP_QUEUE, entries, queue, 0, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }

    /// The bits [`NOTIFY`](crate::virtual_io::NOTIFY) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const NOTIFY_DEFINED_BITS: [u64; 4] = [u64::MAX, 0, 0, 0];

    /// The values [`NOTIFY`](crate::virtual_io::NOTIFY) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const NOTIFY_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`NOTIFY`](crate::virtual_io::NOTIFY) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`WRITE`](crate::rights::WRITE).
    ///
    /// Its own refusals: [`DeviceRefused`](crate::Error::DeviceRefused), [`InvalidArgument`](crate::Error::InvalidArgument), [`WrongState`](crate::Error::WrongState).
    #[inline]
    pub fn notify(capability: u64, queue: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::virtual_io::NOTIFY, queue, 0, 0, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }
}

/// The typed calls and defined bits of the methods [`port_range`](crate::port_range) numbers.
pub mod port_range {
    /// The bits [`REVOKE`](crate::port_range::REVOKE) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const REVOKE_DEFINED_BITS: [u64; 4] = [0, 0, 0, 0];

    /// The values [`REVOKE`](crate::port_range::REVOKE) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const REVOKE_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`REVOKE`](crate::port_range::REVOKE) makes, and how its answer reads.
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    ///
    /// The rights it reads: [`GRANT`](crate::rights::GRANT).
    #[inline]
    pub fn revoke(capability: u64) -> super::Call<Result<(), i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::port_range::REVOKE, 0, 0, 0, 0],
            answer: |words| super::refusal(words).map(|_| ()),
        }
    }
}

/// The typed calls and defined bits of the methods [`reboot`](crate::reboot) numbers.
#[cfg(feature = "unstable")]
pub mod reboot {
    /// The bits [`REBOOT`](crate::reboot::REBOOT) defines in argument words 2 to 5, word 2 first. A bit outside them faults
    /// the caller.
    pub const REBOOT_DEFINED_BITS: [u64; 4] = [0, 0, 0, 0];

    /// The values [`REBOOT`](crate::reboot::REBOOT) admits in argument words 2 to 5, word 2 first. A word with a list holds
    /// one of its values or faults the caller; an empty list admits any value inside its bits.
    pub const REBOOT_DEFINED_VALUES: [&[u64]; 4] = [&[], &[], &[], &[]];

    /// The call [`REBOOT`](crate::reboot::REBOOT) makes, and how its answer reads.
    ///
    /// It answers `reset` (word 0), `reason` (word 1).
    ///
    /// A refusal is the negative word 0, an [`Error`](crate::Error) code.
    #[inline]
    pub fn reboot(capability: u64) -> super::Call<Result<[u64; 2], i64>> {
        super::Call {
            number: super::super::SYSTEM_CALL_INVOKE,
            words: [capability, super::super::reboot::REBOOT, 0, 0, 0, 0],
            answer: |words| super::refusal(words).map(|words| [words[0], words[1]]),
        }
    }
}
// End of the part generated from method-table.toml.
