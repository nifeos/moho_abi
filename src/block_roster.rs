//! **What drives are attached**: the roster page, and the authority it is not. `lsblk` reads an
//! ambient `/sys/block`; here the writer lays this page out once at wiring time and it is mapped
//! read-only into exactly the programs granted it, so a program without it has nowhere to look.
//!
//! The roster says a device exists, its bus and its ordinal, and carries no capacity: size is
//! learned by asking the device, which takes the endpoint. Listing the drives and holding one are
//! different authorities, so the roster is a read-only mapping and not a verb: it has no server and
//! needs no seqlock.

//! The page, little-endian, fixed width and without pointers:
//! ```text
//!   0..8     MAGIC
//!   8..12    count: how many entries follow
//!   12..16   capacity: how many entries this page has room for
//!   16..     entries, ENTRY_BYTES each
//!   an entry:
//!   0..4     ordinal: which device of this transport, 0-based
//!   4..8     transport: a Transport number, one of its kinds below
//! ```
//!
//! [`Roster::read`] checks the header before it lends out an entry: the page holds the header, it
//! starts with [`MAGIC`] (a roster of another version is its own refusal), and the count fits both
//! the page and the capacity word, which in turn fits the page. Each refusal is its own
//! [`ReadError`].
//!
//! # Examples
//!
//! ```
//! use moho_abi::block_roster::{Device, Roster, Transport};
//!
//! # fn main() -> Result<(), Box<dyn core::error::Error>> {
//! // The writer lays out the page once.
//! let mut page = [0u8; 4096];
//! let devices = [Device::new(Transport::NON_VOLATILE_MEMORY_EXPRESS, 0)];
//! moho_abi::block_roster::write(&mut page, &devices)?;
//!
//! // A reader checks the header, then walks the devices.
//! let roster = Roster::read(&page)?;
//! for device in &roster {
//!     assert_eq!(device.transport().name(), Some("nvme"));
//! }
//! # Ok(())
//! # }
//! ```

//! # What a reader may trust
//!
//! The header checks are all `read` does. The ordinal and the transport of each entry are numbers
//! the writer chose, and nothing here bounds them: a reader that indexes a table of its own by
//! [`Device::ordinal`] bounds the index itself, and a transport it does not know has no name
//! ([`Transport::name`] returns `None`). The page is a snapshot of the moment the writer laid it
//! out. It does not change while a program holds it, and it says nothing of a device attached
//! later.

//! # Identity
//!
//! The page's identity is frozen: [`INTERFACE_ID`] is 5, [`VERSION`] is 1.0 (`1 << 16`) and
//! [`MAGIC`] is the bytes `blkrosv1`, whose last digit is the version's breaking part. The id stays
//! 5 for good. A layout break is a new version, which re-mints the magic in the same change; it is
//! never a new id, and a retired value is never reused.
//!
//! The id is drawn from this crate's one list of interface ids, which a test holds distinct, so
//! a program of this binary interface that declares 5 names this page and nothing else.
//!
//! The page is its own interface inside this crate, apart from the system call surface. The
//! crate's own [`VERSION`](crate::VERSION) does not cover this module, and a change here moves this
//! module's [`VERSION`] and not the crate's.

#![forbid(unsafe_code)]

/// The bytes `blkrosv1`, at offset 0. A page that does not start with this is not a roster, and in
/// particular a zeroed frame is not an empty one. The last byte is the digit of the version's
/// breaking part ([`VERSION`]); a bump re-mints both in one change.
pub const MAGIC: [u8; 8] = *b"blkrosv1";

/// The page layout's version: the breaking part in the high 16 bits, the additions part in the low
/// 16, so 1.0 here. It covers the header (the magic, the count word and the capacity word), the
/// width and order of an entry's two words, and the meaning of each [`Transport`] number. A break
/// raises the breaking part and re-mints the magic's last digit in the same change, and
/// `CHANGELOG.md` says what the new layout is. The digit has room up to 9, so a tenth layout
/// re-mints the magic's name as well.
pub const VERSION: u32 = 1 << 16;

const _: () = assert!(VERSION >> 16 <= 9 && MAGIC[7] == b'0' + (VERSION >> 16) as u8);

/// This interface's identity: 5, naming the block roster page. The number is this interface's to keep
/// across a rename and no other interface ever reuses it; the ids of the interfaces a program links
/// must all differ. A program that links this interface declares the pair of this id and
/// [`VERSION`].
pub const INTERFACE_ID: u64 = 5;

/// Bytes per entry. Two `u32`s, and the fixed width is what lets a reader index without parsing.
pub const ENTRY_BYTES: usize = 8;

/// Where the first entry starts: magic, count, capacity.
pub const HEADER_BYTES: usize = 16;

/// The bus a block device came off, as the page's transport word carries it.
///
/// The kinds are associated constants. A number this build does not name is still a `Transport`,
/// since a page from a newer writer may carry one: [`Transport::name`] answers `None` for it, and
/// its `Display` form prints the number.
///
/// # Examples
///
/// ```
/// use moho_abi::block_roster::Transport;
///
/// assert_eq!(Transport::VIRTUAL_IO_PCI.get(), 1);
/// assert_eq!(Transport::new(2), Transport::NON_VOLATILE_MEMORY_EXPRESS);
/// assert_eq!(Transport::new(2).name(), Some("nvme"));
/// assert_eq!(Transport::new(99).name(), None);
/// ```
#[doc(alias = "virtio")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(transparent)]
pub struct Transport(u32);

impl Transport {
    /// A virtio-mmio device: the ordinal is its position among block devices on the mmio bus,
    /// counted the way the writer's own scan counts them.
    #[doc(alias = "virtio-mmio")]
    #[doc(alias = "TRANSPORT_VIRTIO_MEMORY_MAPPED_IO")]
    pub const VIRTUAL_IO_MEMORY_MAPPED_IO: Transport = Transport(0);

    /// A virtio-blk function on the `PCIe` bus (the virtio specification's Peripheral Component
    /// Interconnect (PCI) transport).
    #[doc(alias = "virtio-pci")]
    #[doc(alias = "TRANSPORT_VIRTIO_PCI")]
    pub const VIRTUAL_IO_PCI: Transport = Transport(1);

    /// An `NVMe` controller on the `PCIe` bus, found by its class code: the ordinal is its position
    /// among `NVMe` controllers in the writer's bus walk, so ordinal 0 is the first controller the
    /// writer finds.
    #[doc(alias = "nvme")]
    #[doc(alias = "TRANSPORT_NON_VOLATILE_MEMORY_EXPRESS")]
    pub const NON_VOLATILE_MEMORY_EXPRESS: Transport = Transport(2);

    /// The transport the page's word `number` names, whether or not this build knows it.
    #[must_use]
    pub const fn new(number: u32) -> Transport {
        Transport(number)
    }

    /// The number the page's transport word carries.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }

    /// The transport's name, for a listing a person reads. `None` for a number this build does not
    /// know, which is what a reader of a page written by a newer writer would see.
    ///
    /// The printed names are the ones the outside world already uses rather than the identifiers:
    /// the virtio specification's two transports, and `nvme`, which is QEMU's device model, Linux's
    /// driver and device prefix, and what diagnostics for that hardware print.
    #[must_use]
    pub const fn name(self) -> Option<&'static str> {
        match self {
            Transport::VIRTUAL_IO_MEMORY_MAPPED_IO => Some("virtio-mmio"),
            Transport::VIRTUAL_IO_PCI => Some("virtio-pci"),
            Transport::NON_VOLATILE_MEMORY_EXPRESS => Some("nvme"),
            _ => None,
        }
    }
}

impl From<u32> for Transport {
    fn from(number: u32) -> Transport {
        Transport(number)
    }
}

impl From<Transport> for u32 {
    fn from(transport: Transport) -> u32 {
        transport.0
    }
}

/// The transport's [name](Transport::name), or `transport ` and the number for one this build does
/// not know.
impl core::fmt::Display for Transport {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self.name() {
            Some(name) => f.write_str(name),
            None => write!(f, "transport {}", self.0),
        }
    }
}

/// One attached block device: which bus, and which one of them.
///
/// Deliberately not a handle. Holding this tells you a device exists; it does not let you touch it,
/// and there is no method here that turns one into the other. The system that wires the machine
/// decides which program gets which device's endpoint, at wiring time, and nothing a program
/// computes from a roster can change that.
///
/// Both are the writer's numbers, unchecked: see "What a reader may trust" in the module
/// documentation. The fields are private, behind [`Device::new`] and the two getters.
///
/// The derived order sorts by transport and then by ordinal, so a sorted listing groups the
/// devices by bus. The order of the fields is that sort order, and it is published behavior:
/// moving a field changes how every caller's sorted listing reads. The page layout does not follow
/// the field order, since [`write()`] and [`Roster::get`] name each field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Device {
    /// The bus the device came off.
    transport: Transport,
    /// Which block device of this transport, 0-based, in the order the writer's scan finds them.
    ordinal: u32,
}

impl Device {
    /// The device `ordinal` of `transport`, 0-based.
    #[must_use]
    pub const fn new(transport: Transport, ordinal: u32) -> Device {
        Device { transport, ordinal }
    }

    /// The bus the device came off.
    #[must_use]
    pub const fn transport(&self) -> Transport {
        self.transport
    }

    /// Which block device of its transport this is, 0-based, in the order the writer's scan finds
    /// them.
    #[must_use]
    pub const fn ordinal(&self) -> u32 {
        self.ordinal
    }

    /// The transport's name, for a listing a person reads: [`Transport::name`] of
    /// [`Device::transport`]. `None` for a number this build does not know.
    #[must_use]
    pub const fn transport_name(&self) -> Option<&'static str> {
        self.transport.name()
    }

    /// The device one entry of a page holds: the ordinal in its first four bytes, the transport
    /// in the next four.
    const fn from_entry(entry: &[u8; ENTRY_BYTES]) -> Device {
        Device {
            transport: Transport(u32::from_le_bytes([entry[4], entry[5], entry[6], entry[7]])),
            ordinal: u32::from_le_bytes([entry[0], entry[1], entry[2], entry[3]]),
        }
    }
}

/// How many entries a page of `page_bytes` bytes can hold.
pub const fn entry_capacity(page_bytes: usize) -> usize {
    if page_bytes < HEADER_BYTES {
        0
    } else {
        (page_bytes - HEADER_BYTES) / ENTRY_BYTES
    }
}

/// Lay a roster into `page`, never panicking. Every byte past the last entry, to the end of
/// `page`, is set to zero, so a reused buffer that held a longer list keeps none of its entries.
///
/// A page with room for more than `u32::MAX` entries records a capacity of `u32::MAX`.
///
/// One writer calls this, once, before any program can see the page (see the module header).
///
/// # Errors
///
/// [`WriteError::PageShorterThanHeader`] when `page` is shorter than [`HEADER_BYTES`], and
/// [`WriteError::TooManyDevices`] when `devices` holds more entries than the capacity word the page
/// would carry: [`entry_capacity`] for the page's length, or `u32::MAX` past that. Either refusal
/// leaves `page` untouched.
///
/// # Examples
///
/// ```
/// # use moho_abi::block_roster::*;
/// # fn main() -> Result<(), Box<dyn core::error::Error>> {
/// let mut page = [0u8; 4096];
/// let devices = [
///     Device::new(Transport::VIRTUAL_IO_MEMORY_MAPPED_IO, 0),
///     Device::new(Transport::VIRTUAL_IO_PCI, 0),
///     Device::new(Transport::NON_VOLATILE_MEMORY_EXPRESS, 0),
/// ];
/// moho_abi::block_roster::write(&mut page, &devices)?;
///
/// let roster = Roster::read(&page)?;
/// assert_eq!(roster.len(), 3);
/// assert_eq!(roster.get(2).and_then(|device| device.transport().name()), Some("nvme"));
///
/// // A page with room for one device refuses three, and keeps what it held.
/// let mut small = [0u8; 24];
/// let refusal = moho_abi::block_roster::write(&mut small, &devices);
/// assert!(matches!(refusal, Err(WriteError::TooManyDevices { count: 3, capacity: 1, .. })));
/// assert_eq!(small, [0u8; 24]);
/// # Ok(())
/// # }
/// ```
pub const fn write(page: &mut [u8], devices: &[Device]) -> Result<(), WriteError> {
    if page.len() < HEADER_BYTES {
        return Err(WriteError::PageShorterThanHeader);
    }
    let room = entry_capacity(page.len());
    let capacity = if fits(u32::MAX, room) {
        u32::MAX
    } else {
        // `room` is below `u32::MAX` here, so the conversion keeps every bit.
        room as u32
    };
    if !fits_count(devices.len(), capacity) {
        return Err(WriteError::TooManyDevices {
            count: devices.len(),
            capacity,
        });
    }
    // `devices.len()` is at most `capacity`, a `u32`, so the conversion keeps every bit.
    let count = devices.len() as u32;
    store(page, 0, &MAGIC);
    store(page, 8, &count.to_le_bytes());
    store(page, 12, &capacity.to_le_bytes());
    let mut index = 0;
    while index < devices.len() {
        let at = HEADER_BYTES + index * ENTRY_BYTES;
        store(page, at, &devices[index].ordinal.to_le_bytes());
        store(page, at + 4, &devices[index].transport.0.to_le_bytes());
        index += 1;
    }
    let mut at = HEADER_BYTES + devices.len() * ENTRY_BYTES;
    while at < page.len() {
        page[at] = 0;
        at += 1;
    }
    Ok(())
}

/// Copies `bytes` into `page` from offset `at`. The callers have checked that it fits.
const fn store(page: &mut [u8], at: usize, bytes: &[u8]) {
    let (_, tail) = page.split_at_mut(at);
    let (place, _) = tail.split_at_mut(bytes.len());
    place.copy_from_slice(bytes);
}

/// Whether a header word of `word` entries fits in `room` entries. The comparison widens both to
/// `u64`, so no `usize` narrower than 32 bits truncates the word.
const fn fits(word: u32, room: usize) -> bool {
    (word as u64) <= (room as u64)
}

/// Whether `count` devices fit in a capacity word of `capacity`, compared without truncating either.
const fn fits_count(count: usize, capacity: u32) -> bool {
    (count as u64) <= (capacity as u64)
}

/// The little-endian `u32` at `at` in `page`. The caller has checked that the page holds it.
const fn word(page: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([page[at], page[at + 1], page[at + 2], page[at + 3]])
}

/// Why [`write()`] refused a page. Each variant is its own cause. The writer treats either as a
/// wiring bug rather than a runtime condition: a machine with more disks than a page can name is a
/// machine this design has to be told about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum WriteError {
    /// The page is shorter than [`HEADER_BYTES`], so it holds no roster at all, not even one with
    /// a count of zero.
    PageShorterThanHeader,
    /// The page holds the header but not `count` entries: the capacity word it would carry is
    /// `capacity`, the room [`entry_capacity`] gives for its length, or `u32::MAX` past that.
    #[non_exhaustive]
    TooManyDevices {
        /// How many devices the caller passed.
        count: usize,
        /// How many entries the page has room for.
        capacity: u32,
    },
}

impl core::fmt::Display for WriteError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            WriteError::PageShorterThanHeader => {
                f.write_str("the page is shorter than the roster header")
            }
            WriteError::TooManyDevices { count, capacity } => {
                write!(f, "the page has room for {capacity} of the {count} devices")
            }
        }
    }
}

impl core::error::Error for WriteError {}

/// Why [`Roster::read`] refused a page. Each refusal points at a different fault, so a reader can
/// report which one it met without parsing the page itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ReadError {
    /// The page is shorter than [`HEADER_BYTES`], so it cannot hold even an empty roster: the
    /// mapping is shorter than the page it stands for.
    TooShort,
    /// The page does not start with [`MAGIC`] or with a roster magic of another version: a frame
    /// nobody wrote, or a page of another kind.
    NotARoster,
    /// The page starts with a roster magic whose version digit is `digit`, not the digit of this
    /// build's [`VERSION`]: a roster from a writer of another layout, which this build cannot read.
    #[non_exhaustive]
    OtherVersion {
        /// The digit the page's magic ends with.
        digit: u8,
    },
    /// The count word names more entries than the page has room for: the writer is broken, or
    /// the mapping is shorter than the page.
    CountBeyondPage,
    /// The capacity word names more entries than the page has room for: the mapping is shorter
    /// than the page the writer laid out.
    CapacityBeyondPage,
    /// The count word names more entries than the page's own capacity word: the writer is broken.
    CountBeyondCapacity,
}

impl core::fmt::Display for ReadError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            ReadError::TooShort => "the page is shorter than the roster header",
            ReadError::NotARoster => "the page does not start with the roster magic",
            ReadError::OtherVersion { digit } => {
                return write!(
                    f,
                    "the page is a roster of version digit {}, not {}",
                    *digit as char, MAGIC[7] as char
                );
            }
            ReadError::CountBeyondPage => "the roster's count runs past the end of the page",
            ReadError::CapacityBeyondPage => {
                "the roster's capacity word claims more room than the page has"
            }
            ReadError::CountBeyondCapacity => {
                "the roster's count is larger than its own capacity word"
            }
        })
    }
}

impl core::error::Error for ReadError {}

/// A roster page a program holds, borrowed rather than copied.
///
/// Two rosters are equal when they hold the same devices in the same order and the same capacity
/// word. Its `Debug` form lists the devices, not the bytes they came from.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Roster<'a> {
    /// The counted entries and nothing past them.
    entries: &'a [[u8; ENTRY_BYTES]],
    /// The capacity word, which `read` checked against the page.
    capacity: usize,
}

impl core::fmt::Debug for Roster<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Roster")
            .field("capacity", &self.capacity)
            .field("devices", &self.devices())
            .finish()
    }
}

impl<'a> Roster<'a> {
    /// Read a mapped page, or say why it is not a roster.
    ///
    /// `read` checks the header against the page in this order: the page holds the header
    /// ([`ReadError::TooShort`]), it starts with [`MAGIC`] ([`ReadError::NotARoster`], or
    /// [`ReadError::OtherVersion`] for a roster magic with another version digit), the count
    /// fits the page ([`ReadError::CountBeyondPage`]), the capacity word fits the page
    /// ([`ReadError::CapacityBeyondPage`]), and the count fits the capacity word
    /// ([`ReadError::CountBeyondCapacity`]). A page longer than the capacity word says is
    /// accepted: a reader may map more than the writer laid out.
    ///
    /// Every refusal matters for the same reason: this page arrives from outside the program, and a
    /// reader that trusted a header it did not check would index past its own mapping.
    ///
    /// `read` is a `const fn`, so a build can check a page it embeds.
    ///
    /// # Errors
    ///
    /// The first check the page fails, in the order above: [`ReadError::TooShort`],
    /// [`ReadError::NotARoster`], [`ReadError::OtherVersion`], [`ReadError::CountBeyondPage`],
    /// [`ReadError::CapacityBeyondPage`] or [`ReadError::CountBeyondCapacity`].
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::block_roster::{Device, ReadError, Roster, Transport};
    ///
    /// # fn main() -> Result<(), Box<dyn core::error::Error>> {
    /// let mut page = [0u8; 64];
    /// moho_abi::block_roster::write(&mut page, &[Device::new(Transport::VIRTUAL_IO_PCI, 0)])?;
    /// let roster = Roster::read(&page)?;
    /// assert_eq!(roster.len(), 1);
    /// assert_eq!(roster.capacity(), 6);
    ///
    /// // A frame nobody wrote is not an empty roster.
    /// assert_eq!(Roster::read(&[0u8; 64]), Err(ReadError::NotARoster));
    /// # Ok(())
    /// # }
    /// ```
    pub const fn read(page: &'a [u8]) -> Result<Roster<'a>, ReadError> {
        if page.len() < HEADER_BYTES {
            return Err(ReadError::TooShort);
        }
        let mut at = 0;
        while at < MAGIC.len() - 1 {
            if page[at] != MAGIC[at] {
                return Err(ReadError::NotARoster);
            }
            at += 1;
        }
        let digit = page[MAGIC.len() - 1];
        if digit != MAGIC[MAGIC.len() - 1] {
            return Err(if digit.is_ascii_digit() {
                ReadError::OtherVersion { digit }
            } else {
                ReadError::NotARoster
            });
        }
        let room = entry_capacity(page.len());
        let count = word(page, 8);
        let capacity = word(page, 12);
        if !fits(count, room) {
            return Err(ReadError::CountBeyondPage);
        }
        if !fits(capacity, room) {
            return Err(ReadError::CapacityBeyondPage);
        }
        if count > capacity {
            return Err(ReadError::CountBeyondCapacity);
        }
        let (_, body) = page.split_at(HEADER_BYTES);
        let (entries, _) = body.as_chunks::<ENTRY_BYTES>();
        // Both words fit `room`, a `usize`, so the conversions keep every bit.
        let (entries, _) = entries.split_at(count as usize);
        Ok(Roster {
            entries,
            capacity: capacity as usize,
        })
    }

    /// How many devices are attached.
    pub const fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the machine has no block devices at all. A real answer, not an error: a diskless
    /// boot is a thing a machine can do.
    pub const fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// How many entries the writer laid out room for: the page's capacity word, which
    /// [`Roster::read`] checked against the page. It is at least [`Roster::len`].
    pub const fn capacity(&self) -> usize {
        self.capacity
    }

    /// The device at `index`, counting from 0, or `None` past the end.
    pub const fn get(&self, index: usize) -> Option<Device> {
        if index < self.entries.len() {
            Some(Device::from_entry(&self.entries[index]))
        } else {
            None
        }
    }

    /// Every device, in the order the writer found them. The iterator borrows the page, not the
    /// `Roster`, and it knows its length, which is [`Roster::len`].
    pub fn devices(&self) -> Devices<'a> {
        Devices {
            entries: self.entries.iter(),
        }
    }

    /// How many of the devices came off `transport`.
    #[must_use]
    pub fn count_by_transport(&self, transport: Transport) -> usize {
        self.devices()
            .filter(|device| device.transport() == transport)
            .count()
    }
}

impl<'a> IntoIterator for Roster<'a> {
    type Item = Device;
    type IntoIter = Devices<'a>;

    fn into_iter(self) -> Devices<'a> {
        self.devices()
    }
}

impl<'a> IntoIterator for &Roster<'a> {
    type Item = Device;
    type IntoIter = Devices<'a>;

    fn into_iter(self) -> Devices<'a> {
        self.devices()
    }
}

/// The devices of a [`Roster`], in page order, from [`Roster::devices`] or a `for` loop over a
/// roster. It borrows the page, so it may outlive the `Roster` it came from. Its `Debug` form lists
/// the devices it has left.
#[derive(Clone)]
pub struct Devices<'a> {
    /// The entries not yet yielded.
    entries: core::slice::Iter<'a, [u8; ENTRY_BYTES]>,
}

impl core::fmt::Debug for Devices<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_list().entries(self.clone()).finish()
    }
}

impl Iterator for Devices<'_> {
    type Item = Device;

    fn next(&mut self) -> Option<Device> {
        self.entries.next().map(Device::from_entry)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.entries.size_hint()
    }
}

impl DoubleEndedIterator for Devices<'_> {
    fn next_back(&mut self) -> Option<Device> {
        self.entries.next_back().map(Device::from_entry)
    }
}

impl ExactSizeIterator for Devices<'_> {}

impl core::iter::FusedIterator for Devices<'_> {}

#[cfg(kani)]
mod verification;

#[cfg(test)]
mod tests;
