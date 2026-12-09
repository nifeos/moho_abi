//! **How a program starts**: the registers, the stack and the four start words a new thread finds,
//! and the link layout a program is built with. A runtime's entry point is written against this
//! module, and a starter sets what it describes through a thread's configure and start methods.
//!
#![doc = include_str!("../docs/program-start.md")]
//!
//! [`thread_control_block::CONFIGURE`]: crate::thread_control_block::CONFIGURE
//! [`thread_control_block::START`]: crate::thread_control_block::START
//! [`uart::RegisterShape`]: crate::uart::RegisterShape
//! [crate-version]: crate::VERSION
//!
//! # Identity
//!
//! [`INTERFACE_ID`] 20 and [`VERSION`] 1. The crate's own [`VERSION`](crate::VERSION) does not
//! cover this module.
//!
//! *(The module's name is provisional.)*

/// The version of the entry registers and link layout a program starts with: 1. A break bumps it;
/// an addition an older peer ignores does not.
pub const VERSION: u32 = 1;

/// This interface's identity in a program's `INTERFACES` note: 20, naming the entry registers and
/// link layout a program starts with. The number is this interface's for good: no other interface
/// takes it, and a format change is a new version, never a new number. A program declares the
/// pair of this id and [`VERSION`].
pub const INTERFACE_ID: u64 = 20;

#[cfg(test)]
pub(crate) mod tests;
