use crate::service_error::Code;

/// **The permission bits of a directory capability**, and the combinations the contract names:
/// `ENUMERATE`, `READ`, `WRITE`, `CREATE`, `REMOVE`, `DESCEND` and `SET_MODIFICATION_TIME_AT`, then
/// `ALL`, `PARENT_RIGHTS` and `REMOVE_TREE`. Paths read `directory::rights::READ`.
pub mod rights {
    /// List the names in it ([`crate::file_system::Operation::READDIR`]). Separable because
    /// enumeration is the right globbing and tab completion consume, and "you may open the file I
    /// named" should not imply "you may find out what else is in there".
    pub const ENUMERATE: u64 = 1 << 0;
    /// Open a name in it for reading, and read a file handle obtained through it.
    pub const READ: u64 = 1 << 1;
    /// Open a name in it for writing, and write or truncate a file handle obtained through it.
    /// Separate from [`READ`] because the motivating case is a directory a program may
    /// append to and not read.
    pub const WRITE: u64 = 1 << 2;
    /// Make a new name in it ([`crate::file_system::Operation::CREATE`]).
    pub const CREATE: u64 = 1 << 3;
    /// Take a name out of it. This is the right the log-writing case exists to withhold: [`WRITE`]
    /// and [`CREATE`] without [`REMOVE`] is "add to this, destroy nothing", which is the
    /// motivating sentence. Three verbs consult it: [`crate::file_system::Operation::RENAME`],
    /// whose source name goes away, [`crate::file_system::Operation::UNLINK`], which is
    /// `rm`'s, and [`crate::file_system::Operation::RMDIR`], which takes an empty
    /// directory's name out of its parent.
    pub const REMOVE: u64 = 1 << 4;
    /// Walk into a child directory ([`crate::file_system::Operation::OPENDIR`]).
    ///
    /// **Separate from [`READ`] on purpose**, and this is the rung the first design did not name.
    /// If descending came with reading, then granting a directory would silently grant its whole
    /// subtree, transitively and to any depth, and how much authority a grant carried would be
    /// decided by the shape of the tree rather than by the grant. That is ambient authority
    /// reintroduced by recursion, which is the thing this design exists to refuse.
    pub const DESCEND: u64 = 1 << 5;
    /// **Assert an arbitrary modification time**
    /// ([`crate::file_system::Operation::SET_MODIFICATION_TIME_AT_UNIX_SECONDS`], `touch -t`).
    /// Every other mutating right bounds what the caller may do to the bytes or names in a
    /// directory; this one bounds what it may claim about when it did. Plain `touch`
    /// ([`crate::file_system::Operation::SET_MODIFICATION_TIME`]) needs only [`WRITE`], because the
    /// server observed that value. POSIX's `utime()` draws the same line, and the wall clock draws
    /// it between reading the clock and setting it.
    pub const SET_MODIFICATION_TIME_AT: u64 = 1 << 6;

    /// Every right this contract defines. The mount binds its root with exactly this; nothing below
    /// the root can ever be constructed with more.
    pub const ALL: u64 =
        ENUMERATE | READ | WRITE | CREATE | REMOVE | DESCEND | SET_MODIFICATION_TIME_AT;

    /// **"The parent's rights, whatever they are"**, spelled as `1 << 63` in the rights word of
    /// [`crate::file_system::Operation::OPENDIR`] and
    /// [`crate::file_system::Operation::MKDIR`].
    ///
    /// A client cannot read its own capability, so a directory it holds for later use has no
    /// minimum to ask for, and asking for [`ALL`] is [`PermissionDenied`](crate::service_error::Code::PermissionDenied) under every narrowed grant. This value
    /// says "whatever the parent carries": the server resolves it with
    /// [`super::Rights::substitute_parent_rights`] and the result is `parent & parent`, so it
    /// cannot widen anything.
    ///
    /// **It cannot collide with a rights mask.** A mask is a subset of [`ALL`], the seven low bits,
    /// and this value has none of them set; a compile-time assertion below fails the build if a
    /// right is ever added at bit 63. It is compared by equality, so a word that merely has bit 63
    /// set among others is not the sentinel and keeps the meaning it had before: the server ignores
    /// bits outside [`ALL`].
    pub const PARENT_RIGHTS: u64 = 1 << 63;

    const _: () = assert!(
        PARENT_RIGHTS & ALL == 0 && PARENT_RIGHTS != 0,
        "the parent-rights sentinel must not be a rights mask: a right was added at bit 63"
    );

    /// **What a recursive removal needs, at every level**: [`ENUMERATE`] to
    /// see what is there, [`DESCEND`] to walk into it, [`REMOVE`] to take names out. Named here
    /// because the `rm` program asks for exactly this on every descent and the wiring that grants
    /// it hands over exactly this, so the two cannot drift into a capability nobody meant.
    ///
    /// **It carries no [`READ`] and no [`WRITE`]**, which is not an oversight but the interesting
    /// part: a program handed this can destroy the subtree and cannot read one byte of it. On Unix
    /// the same `rm` could read every file it is about to unlink, because the authority came from
    /// the process rather than from the command.
    pub const REMOVE_TREE: u64 = ENUMERATE | DESCEND | REMOVE;
}

/// **What a refusal from this contract means, in one sentence a shell can print.**
///
/// The [`Code`] a verb answers is part of this module's design rather than an implementation
/// detail, because it decides what the holder *learns* (see this module's header). So the
/// sentence that renders it belongs here too, next to the decision, instead of in each program
/// that has to explain itself to a human. Every line is a statement about **the capability or
/// the thing**, never about a policy: there is no policy here to have said yes.
///
/// A code this contract does not answer reads as "the filesystem refused".
///
/// # Examples
///
/// ```
/// use moho_abi::file_system::directory::explain;
/// use moho_abi::service_error::Code;
///
/// assert_eq!(explain(Code::NotFound), "no such name in this directory");
/// assert_eq!(explain(Code::UnknownOperation), "the filesystem refused");
/// ```
pub const fn explain(code: Code) -> &'static str {
    match code {
        // `NotFound`: two very different situations, one sentence, and that is the point: a
        // holder that may not reach a name must not be able to tell "it is not there" from "you
        // may not name it". The sentence is true either way.
        Code::NotFound => "no such name in this directory",
        Code::PermissionDenied => "this capability does not carry that right",
        Code::ReadOnlyFilesystem => "through this capability that directory is read-only",
        Code::IsADirectory => "that is a directory",
        Code::NotADirectory => "that is not a directory",
        // `AlreadyExists`: create is create, not create-or-open, so this is a fact about the
        // directory.
        Code::AlreadyExists => "that name is already there",
        Code::DirectoryNotEmpty => "that directory is not empty",
        // `BadHandle`, `TooManyOpenFiles`: facts about a handle rather than about a capability.
        Code::BadHandle => "no such handle",
        Code::TooManyOpenFiles => "too many handles open at once",
        Code::InvalidInput => "that is not a name this contract can resolve",
        // The extended-attribute vocabulary, rendered here beside the rest for this function's
        // reason.
        Code::AttributeNotFound => "that attribute is not set",
        Code::InvalidAttributeName => "that is not a name an attribute can have",
        Code::ValueTooLarge => "that attribute value is too large to store",
        Code::StorageFull => "that already holds as many attributes as it can",
        Code::Unsupported => "this capability does not carry extended attributes",
        _ => "the filesystem refused",
    }
}

/// **A rights set on one directory or file handle.** Opaque on purpose: the only ways to make
/// one are [`Rights::root`], which the mount calls once for the directory the endpoint is bound
/// to, and [`Rights::attenuate`], which cannot widen.
///
/// # Examples
///
/// Attenuation is a bitwise AND, so no chain of calls widens a child past its parent.
///
/// ```
/// use moho_abi::file_system::directory::{self, Rights};
///
/// // What a shell holds over the user's home directory.
/// let home = Rights::root(directory::rights::ALL);
///
/// // What it hands a log writer: somewhere to write, and no power to delete what is there.
/// let logs = home.attenuate(directory::rights::READ | directory::rights::WRITE | directory::rights::CREATE);
/// assert!(logs.allows(directory::rights::WRITE));
/// assert!(logs.denies_all(directory::rights::REMOVE));
///
/// // The log writer passing its authority on cannot widen it back, however it asks.
/// let narrower = logs.attenuate(directory::rights::ALL);
/// assert_eq!(narrower.bits(), logs.bits());
/// assert!(narrower.denies_all(directory::rights::REMOVE));
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rights(u64);

/// Each right's name, in bit order, for [`Rights`]'s `Debug`.
const RIGHT_NAMES: [(u64, &str); 7] = [
    (rights::ENUMERATE, "ENUMERATE"),
    (rights::READ, "READ"),
    (rights::WRITE, "WRITE"),
    (rights::CREATE, "CREATE"),
    (rights::REMOVE, "REMOVE"),
    (rights::DESCEND, "DESCEND"),
    (rights::SET_MODIFICATION_TIME_AT, "SET_MODIFICATION_TIME_AT"),
];

const _: () = assert!(
    RIGHT_NAMES[0].0
        | RIGHT_NAMES[1].0
        | RIGHT_NAMES[2].0
        | RIGHT_NAMES[3].0
        | RIGHT_NAMES[4].0
        | RIGHT_NAMES[5].0
        | RIGHT_NAMES[6].0
        == rights::ALL,
    "every right needs a name in RIGHT_NAMES"
);

/// Names the rights, as `Rights(ENUMERATE | DESCEND | REMOVE)`, and an empty set as
/// `Rights(0x0)`.
impl core::fmt::Debug for Rights {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Rights(")?;
        let mut first = true;
        for (bit, name) in RIGHT_NAMES {
            if self.0 & bit != 0 {
                if !first {
                    f.write_str(" | ")?;
                }
                f.write_str(name)?;
                first = false;
            }
        }
        if first {
            f.write_str("0x0")?;
        }
        f.write_str(")")
    }
}

impl Rights {
    /// The rights the endpoint's bound directory carries. This is the only place a rights set is
    /// made out of thin air, and the only caller is the code that binds a server to a directory.
    pub const fn root(mask: u64) -> Self {
        Rights(mask & rights::ALL)
    }

    /// **The child's rights: what the parent has, intersected with what was asked for.**
    ///
    /// The whole of the monotonicity property is this one `&`. It is a total
    /// function with no failure mode, which is the point: a caller cannot ask for a right the
    /// parent lacks and receive it, because there is no branch here to get wrong. The server
    /// separately *refuses* a request whose intersection came up short, so a caller is never
    /// silently given less than it asked for, but that refusal is about telling the truth and
    /// this line is about the property.
    pub const fn attenuate(self, requested: u64) -> Self {
        Rights(self.0 & requested)
    }

    /// Whether this set carries **every** right in `needed`. Written as "all of", not "any of",
    /// because an operation that needs two rights and is allowed by either is a hole.
    pub const fn allows(self, needed: u64) -> bool {
        self.0 & needed == needed
    }

    /// Whether it carries none of `any`. The negative form, for the "neither read nor write"
    /// test [`crate::file_system::Operation::OPEN`] makes.
    pub const fn denies_all(self, any: u64) -> bool {
        self.0 & any == 0
    }

    /// The raw mask, for reporting it (a test's verdict, or a listing of what a capability allows).
    /// Not a way back into a [`Rights`]: there is no constructor that takes this.
    pub const fn bits(self) -> u64 {
        self.0
    }

    /// **The rights word a request means**, given the rights of the directory it is made on:
    /// [`rights::PARENT_RIGHTS`] becomes this set's own bits, and any other word is returned as it
    /// is.
    ///
    /// It only picks which mask [`Rights::attenuate`] is then given, so the intersection stays that
    /// one `&`. With the sentinel the result is `self & self`.
    pub const fn substitute_parent_rights(self, requested: u64) -> u64 {
        if requested == rights::PARENT_RIGHTS {
            self.0
        } else {
            requested
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(kani)]
mod verification;
