//! **The user address-space layout of the Moho binary interface**: which band of a process's low
//! half holds what, the same on all three architectures. A kernel, a loader and every program
//! built for the interface compile these numbers in, so they are part of the surface
//! [`VERSION`](crate::VERSION) covers.
//!
//! The bands tile `[0, 2 GiB)` with no gap (a `const` assert holds that, and Kani proves it per
//! address). Above 2 GiB the layout assigns nothing; the counter frequency page sits there, at the
//! address [`counter_frequency`](crate::counter_frequency) gives for each architecture.
//!
//! | band | start | end | size | what goes in it |
//! |---|---|---|---|---|
//! | [`NULL_GUARD`] | `0x0000_0000` | `0x0020_0000` | 2 MiB | nothing, ever |
//! | [`PAIR_PAGES`] | `0x0020_0000` | `0x1000_0000` | 254 MiB | pages one builder agrees with the one program it builds, and a program's private windows |
//! | [`RUNTIME_WINDOWS`] | `0x1000_0000` | `0x4000_0000` | 768 MiB | windows a loader or runtime places for a program |
//! | [`HEAP`] | `0x4000_0000` | `0x5000_0000` | 256 MiB | the heap and nothing else |
//! | [`SERVICE_WINDOWS`] | `0x5000_0000` | `0x6000_0000` | 256 MiB | large windows a service contract names |
//! | [`IMAGE`] | `0x6000_0000` | `0x7F00_0000` | 496 MiB | the program's code and data |
//! | [`STACK`] | `0x7F00_0000` | `0x7FFF_0000` | 16 MiB less 64 KiB | the stack, growing down; its lowest page is never mapped |
//! | [`PROCESS_PAGES`] | `0x7FFF_0000` | `0x8000_0000` | 64 KiB | pages the kernel maps into every process unasked |
//!
//! # Stability
//!
//! A band that moves, a changed [`PAGE_BYTES`] or a fixed address that moves raises
//! [`VERSION_BREAKING`](crate::VERSION_BREAKING), a breaking release. A new fixed window inside a
//! band raises [`VERSION_ADDITIONS`](crate::VERSION_ADDITIONS).
//!
//! # BUGS
//!
//! - **The layout is fixed**, so there is no address-space layout randomization. The design buys
//!   a pair page checked at compile time and one linker script, and gives up the guess an
//!   attacker would otherwise have to make.
//! - Pair pages are checked against their band, not against each other; a program with several
//!   holds them apart with [`assert_disjoint`] itself.
//! - A loader that reports a too-large image as "could not spawn" hides [`check_image`]'s reason.

use core::fmt;
use memory_address_kinds::VirtualCpuAddress;

/// The page size every loader maps in, on all three architectures, in bytes.
pub const PAGE_BYTES: u64 = 4096;

/// **A half-open range of user virtual addresses**, `[start, end)`, non-empty and on a page at
/// both ends. [`Band::new`] is the only way to build one, so every band passed its checks.
///
/// # Where a new page goes
///
/// Ask in order, and stop at the first yes.
///
/// 1. Is it the program's code or data? [`IMAGE`].
/// 2. Is it the stack? [`STACK`], down from [`STACK_TOP_PAGE_VIRTUAL_ADDRESS`].
/// 3. Does the kernel map it into every process without being asked? [`PROCESS_PAGES`].
/// 4. Is it the heap? [`HEAP`].
/// 5. Does a loader or a runtime place it, for programs that did not choose the address?
///    [`RUNTIME_WINDOWS`], with a written argument for the address in the crate that owns it.
/// 6. Is it a large window a service contract names for several programs? [`SERVICE_WINDOWS`].
/// 7. Otherwise it is a pair page: [`PAIR_PAGES`]. Two pairs never share an address space, so
///    pairs reuse addresses freely.
///
/// Then write it with its band's [`Band::window`], or [`Band::page`] for one page, so the compiler
/// checks the whole window against the band. Hold the windows one process maps apart with
/// [`assert_disjoint`], and apart from the windows in [`RESERVED_WINDOWS`].
///
/// # Examples
///
/// ```
/// use memory_address_kinds::VirtualCpuAddress;
/// use moho_abi::layout::{self, Window, PAIR_PAGES, SERVICE_WINDOWS};
///
/// // A page one builder shares with its program, and an 8 MiB channel a service names. Each is
/// // checked against its band where it is written, so a wrong address stops the build.
/// const CONTROL: Window = PAIR_PAGES.page(VirtualCpuAddress::new(0x60_0000));
/// const CHANNEL: Window = SERVICE_WINDOWS.window(VirtualCpuAddress::new(0x5000_0000), 8 << 20);
/// const _: () = layout::assert_disjoint(&[CONTROL, CHANNEL]);
/// assert_eq!(CONTROL.start(), VirtualCpuAddress::new(0x60_0000));
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Band {
    start: VirtualCpuAddress,
    end: VirtualCpuAddress,
}

impl Band {
    /// **A band from `start` to `end`, checked where it is built.**
    ///
    /// # Panics
    ///
    /// When the band is empty or inverted, or does not start and end on a page. In a `const` the
    /// panic stops the build.
    ///
    /// # Examples
    ///
    /// ```
    /// use memory_address_kinds::VirtualCpuAddress;
    /// use moho_abi::layout::Band;
    ///
    /// const SCRATCH: Band = Band::new(VirtualCpuAddress::new(0x10_0000), VirtualCpuAddress::new(0x20_0000));
    /// assert_eq!(SCRATCH.size_bytes(), 0x10_0000);
    /// ```
    pub const fn new(start: VirtualCpuAddress, end: VirtualCpuAddress) -> Band {
        assert!(start.get() < end.get(), "a band must start below its end");
        assert!(
            start.is_multiple_of(PAGE_BYTES),
            "a band must start on a page"
        );
        assert!(end.is_multiple_of(PAGE_BYTES), "a band must end on a page");
        Band { start, end }
    }

    /// The first address in the band.
    ///
    /// # Examples
    ///
    /// ```
    /// use memory_address_kinds::VirtualCpuAddress;
    ///
    /// assert_eq!(moho_abi::layout::IMAGE.start(), VirtualCpuAddress::new(0x6000_0000));
    /// ```
    pub const fn start(&self) -> VirtualCpuAddress {
        self.start
    }

    /// The first address past the band.
    ///
    /// # Examples
    ///
    /// ```
    /// use memory_address_kinds::VirtualCpuAddress;
    ///
    /// assert_eq!(moho_abi::layout::IMAGE.end(), VirtualCpuAddress::new(0x7F00_0000));
    /// ```
    pub const fn end(&self) -> VirtualCpuAddress {
        self.end
    }

    /// The band's width in bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(moho_abi::layout::HEAP.size_bytes(), 256 << 20);
    /// ```
    pub const fn size_bytes(&self) -> u64 {
        self.end.get() - self.start.get()
    }

    /// Is `virtual_address` inside the band?
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::layout::IMAGE;
    ///
    /// assert!(IMAGE.contains(IMAGE.start()));
    /// assert!(!IMAGE.contains(IMAGE.end()));
    /// ```
    pub const fn contains(&self, virtual_address: VirtualCpuAddress) -> bool {
        virtual_address.get() >= self.start.get() && virtual_address.get() < self.end.get()
    }

    /// Does the whole of `[start, end)` lie inside the band? An empty or inverted range does not.
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::layout::IMAGE;
    ///
    /// assert!(IMAGE.contains_range(IMAGE.start(), IMAGE.end()));
    /// assert!(!IMAGE.contains_range(IMAGE.start(), IMAGE.end().checked_add(1).unwrap()));
    /// assert!(!IMAGE.contains_range(IMAGE.start(), IMAGE.start()));
    /// ```
    pub const fn contains_range(&self, start: VirtualCpuAddress, end: VirtualCpuAddress) -> bool {
        start.get() < end.get() && start.get() >= self.start.get() && end.get() <= self.end.get()
    }

    /// **One page of the band at `start`, checked at compile time when used in a `const`.** The
    /// same as [`Band::window`] with [`PAGE_BYTES`].
    ///
    /// # Panics
    ///
    /// When `start` is not on a page or its page is not inside the band. In a `const` the panic
    /// stops the build.
    ///
    /// # Examples
    ///
    /// ```
    /// use memory_address_kinds::VirtualCpuAddress;
    /// use moho_abi::layout::{Window, PAIR_PAGES};
    ///
    /// const CONTROL: Window = PAIR_PAGES.page(VirtualCpuAddress::new(0x60_0000));
    /// assert_eq!(CONTROL.start(), VirtualCpuAddress::new(0x60_0000));
    /// assert_eq!(CONTROL.end(), VirtualCpuAddress::new(0x60_1000));
    /// ```
    pub const fn page(&self, start: VirtualCpuAddress) -> Window {
        self.window(start, PAGE_BYTES)
    }

    /// **A window of `bytes` at `start`, checked whole against the band at compile time when used
    /// in a `const`.** [`Band::try_window`] is the form for a window worked out at run time.
    ///
    /// # Panics
    ///
    /// When [`Band::try_window`] refuses the window: it wraps, is empty, does not start and end on
    /// a page, or does not lie wholly inside the band. In a `const` the panic stops the build.
    ///
    /// # Examples
    ///
    /// ```
    /// use memory_address_kinds::VirtualCpuAddress;
    /// use moho_abi::layout::{Window, SERVICE_WINDOWS};
    ///
    /// const BLOCK_CHANNEL: Window = SERVICE_WINDOWS.window(VirtualCpuAddress::new(0x5000_0000), 8 << 20);
    /// assert_eq!(BLOCK_CHANNEL.start(), VirtualCpuAddress::new(0x5000_0000));
    /// ```
    pub const fn window(&self, start: VirtualCpuAddress, bytes: u64) -> Window {
        match self.try_window(start, bytes) {
            Ok(window) => window,
            Err(Error::Wraps { .. }) => {
                panic!("a window must not wrap past the top of the address space")
            }
            Err(Error::Empty { .. }) => panic!("a window must hold at least one page"),
            Err(Error::NotOnAPage { .. }) => {
                panic!("a window must start on a page and be a whole number of pages")
            }
            Err(Error::OutsideBand { .. } | Error::TooLarge { .. }) => {
                panic!("a window must lie wholly inside its band")
            }
        }
    }

    /// **One page of the band at `start`, or the reason it is not one**: [`Band::page`] for an
    /// address worked out at run time. *(Name provisional.)*
    ///
    /// # Errors
    ///
    /// [`Error::NotOnAPage`] when `start` is not on a page, and [`Error::Wraps`] or
    /// [`Error::OutsideBand`] when its page is not inside the band.
    ///
    /// # Examples
    ///
    /// ```
    /// use memory_address_kinds::VirtualCpuAddress;
    /// use moho_abi::layout::{Error, PAIR_PAGES};
    ///
    /// let page = VirtualCpuAddress::new(0x60_0000);
    /// assert_eq!(PAIR_PAGES.try_page(page).map(|w| w.start()), Ok(page));
    /// assert!(matches!(
    ///     PAIR_PAGES.try_page(VirtualCpuAddress::new(0x60_0001)),
    ///     Err(Error::NotOnAPage { .. })
    /// ));
    /// ```
    pub const fn try_page(&self, start: VirtualCpuAddress) -> Result<Window, Error> {
        self.try_window(start, PAGE_BYTES)
    }

    /// **A window of `bytes` at `start`, or the reason it is not one**: [`Band::window`] for a
    /// window worked out at run time. *(Name provisional.)*
    ///
    /// # Errors
    ///
    /// In the order they are checked: [`Error::Wraps`] when `start + bytes` passes the top of the
    /// address space, [`Error::Empty`] when `bytes` is zero, [`Error::NotOnAPage`] when `start`
    /// or `bytes` is not a whole number of pages, and [`Error::OutsideBand`] when the window does
    /// not lie wholly inside the band.
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::layout::{Error, SERVICE_WINDOWS};
    ///
    /// let last = SERVICE_WINDOWS.end().checked_sub(0x1000).unwrap();
    /// assert!(SERVICE_WINDOWS.try_window(last, 0x1000).is_ok());
    /// assert!(matches!(
    ///     SERVICE_WINDOWS.try_window(last, 0x2000),
    ///     Err(Error::OutsideBand { .. })
    /// ));
    /// ```
    pub const fn try_window(&self, start: VirtualCpuAddress, bytes: u64) -> Result<Window, Error> {
        let Some(end) = start.checked_add(bytes) else {
            return Err(Error::Wraps {
                start_virtual_address: start,
                bytes,
            });
        };
        if bytes == 0 {
            Err(Error::Empty {
                start_virtual_address: start,
                end_virtual_address: end,
            })
        } else if !start.is_multiple_of(PAGE_BYTES) || !end.is_multiple_of(PAGE_BYTES) {
            Err(Error::NotOnAPage {
                start_virtual_address: start,
                end_virtual_address: end,
            })
        } else if !self.contains_range(start, end) {
            Err(Error::OutsideBand {
                start_virtual_address: start,
                end_virtual_address: end,
                band: *self,
            })
        } else {
            Ok(Window { start, end })
        }
    }
}

/// Prints both addresses in hexadecimal, as the layout's table writes them.
impl fmt::Debug for Band {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Band")
            .field("start", &format_args!("{:#x}", self.start.get()))
            .field("end", &format_args!("{:#x}", self.end.get()))
            .finish()
    }
}

/// **A run of whole pages inside one band**, `[start, end)`. Only [`Band::window`],
/// [`Band::page`] and their fallible forms build one, so every window lies inside the band it was
/// checked against.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Window {
    start: VirtualCpuAddress,
    end: VirtualCpuAddress,
}

impl Window {
    /// The window's first address: the number a program maps at.
    ///
    /// # Examples
    ///
    /// ```
    /// use memory_address_kinds::VirtualCpuAddress;
    /// use moho_abi::layout::PAIR_PAGES;
    ///
    /// let page = VirtualCpuAddress::new(0x60_0000);
    /// assert_eq!(PAIR_PAGES.page(page).start(), page);
    /// ```
    pub const fn start(&self) -> VirtualCpuAddress {
        self.start
    }

    /// The first address past the window.
    ///
    /// # Examples
    ///
    /// ```
    /// use memory_address_kinds::VirtualCpuAddress;
    /// use moho_abi::layout::PAIR_PAGES;
    ///
    /// let window = PAIR_PAGES.window(VirtualCpuAddress::new(0x60_0000), 0x3000);
    /// assert_eq!(window.end(), VirtualCpuAddress::new(0x60_3000));
    /// ```
    pub const fn end(&self) -> VirtualCpuAddress {
        self.end
    }

    /// **Do the two windows share an address?** Two windows that only touch, one ending where the
    /// other starts, do not.
    ///
    /// # Examples
    ///
    /// ```
    /// use memory_address_kinds::VirtualCpuAddress;
    /// use moho_abi::layout::PAIR_PAGES;
    ///
    /// let two = PAIR_PAGES.window(VirtualCpuAddress::new(0x60_0000), 0x2000);
    /// assert!(two.overlaps(PAIR_PAGES.page(VirtualCpuAddress::new(0x60_1000))));
    /// assert!(!two.overlaps(PAIR_PAGES.page(VirtualCpuAddress::new(0x60_2000))));
    /// ```
    pub const fn overlaps(&self, other: Window) -> bool {
        self.start.get() < other.end.get() && other.start.get() < self.end.get()
    }
}

/// Prints both addresses in hexadecimal, as the layout's table writes them.
impl fmt::Debug for Window {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Window")
            .field("start", &format_args!("{:#x}", self.start.get()))
            .field("end", &format_args!("{:#x}", self.end.get()))
            .finish()
    }
}

/// **Stops the build when two of `windows` share an address.** Use it in a `const` over the
/// windows one process maps: `const _: () = assert_disjoint(&[A, B, C]);`.
///
/// # Panics
///
/// When any two of `windows` overlap ([`Window::overlaps`]). In a `const` the panic stops the
/// build.
///
/// # Examples
///
/// ```
/// use memory_address_kinds::VirtualCpuAddress;
/// use moho_abi::layout::{assert_disjoint, Window, RUNTIME_WINDOWS};
///
/// const RING: Window = RUNTIME_WINDOWS.window(VirtualCpuAddress::new(0x1100_0000), 0x4000);
/// const DOORBELL: Window = RUNTIME_WINDOWS.page(VirtualCpuAddress::new(0x1100_4000));
/// const _: () = assert_disjoint(&[RING, DOORBELL]);
/// ```
pub const fn assert_disjoint(windows: &[Window]) {
    let mut rest = windows;
    while let [first, later @ ..] = rest {
        let mut others = later;
        while let [other, beyond @ ..] = others {
            assert!(!first.overlaps(*other), "two windows overlap");
            others = beyond;
        }
        rest = later;
    }
}

/// **The highest address a static `x86_64` image may reach.** `code-model: small` with a static
/// relocation model puts every symbol under 2 GiB. The image band ends at or below this, and every
/// band in the layout lies under it. The other two architectures would accept a higher image; one
/// layout for all three is the rule.
pub const CODE_MODEL_CEILING_VIRTUAL_ADDRESS: VirtualCpuAddress =
    VirtualCpuAddress::new(0x8000_0000);

/// **Nothing is ever mapped here**, so a null pointer, and a null pointer plus any offset under 2
/// MiB, faults instead of reading something.
pub const NULL_GUARD: Band =
    Band::new(VirtualCpuAddress::new(0), VirtualCpuAddress::new(0x20_0000));

/// **Pages one builder agrees with the one program it builds.** See question 7 of "Where a new
/// page goes". Test harnesses, fixtures and a builder's native children place their shared windows
/// here, and pairs reuse addresses freely. A program's own private windows go here as well.
pub const PAIR_PAGES: Band = Band::new(NULL_GUARD.end, VirtualCpuAddress::new(0x1000_0000));

/// **Windows a loader or runtime places on a program's behalf**: a standard library's runtime
/// pages and per-socket frames, a builder's scratch cursor, the initial ramdisk, a swap image.
pub const RUNTIME_WINDOWS: Band = Band::new(PAIR_PAGES.end, VirtualCpuAddress::new(0x4000_0000));

/// **The heap.** A runtime's heap starts at this band's start and grows to at most its width. A
/// program with no heap still leaves it empty.
pub const HEAP: Band = Band::new(RUNTIME_WINDOWS.end, VirtualCpuAddress::new(0x5000_0000));

/// **Large windows a service contract names**, which several programs speaking one protocol share:
/// a block channel, a C seam's grant pages, a screen aperture.
pub const SERVICE_WINDOWS: Band = Band::new(HEAP.end, VirtualCpuAddress::new(0x6000_0000));

/// **The program's own Executable and Linkable Format (ELF) segments.** A program's linker script
/// links at [`IMAGE_BASE_VIRTUAL_ADDRESS`], and the host test that holds the two to the same
/// number lives with the script's owner.
pub const IMAGE: Band = Band::new(SERVICE_WINDOWS.end, VirtualCpuAddress::new(0x7F00_0000));

/// **The stack**, growing down from [`STACK_TOP_VIRTUAL_ADDRESS`]. It sits directly above the
/// image, so the one limit on an image is the stack's base, and a refusal can say exactly that
/// ([`check_image`]). Its lowest page is never mapped ([`MAXIMUM_STACK_PAGES`]).
pub const STACK: Band = Band::new(IMAGE.end, VirtualCpuAddress::new(0x7FFF_0000));

/// **Pages the kernel maps into every process unasked**, placed beside the stack so they share its
/// page tables. Sixteen pages, of which the current-CPU page uses the last.
pub const PROCESS_PAGES: Band = Band::new(STACK.end, CODE_MODEL_CEILING_VIRTUAL_ADDRESS);

/// Every band, in address order, with the name a message or a table prints.
pub const BANDS: &[(&str, Band)] = &[
    ("NULL_GUARD", NULL_GUARD),
    ("PAIR_PAGES", PAIR_PAGES),
    ("RUNTIME_WINDOWS", RUNTIME_WINDOWS),
    ("HEAP", HEAP),
    ("SERVICE_WINDOWS", SERVICE_WINDOWS),
    ("IMAGE", IMAGE),
    ("STACK", STACK),
    ("PROCESS_PAGES", PROCESS_PAGES),
];

/// **Where every program is linked.** The linker script's `. =` line, as a number.
pub const IMAGE_BASE_VIRTUAL_ADDRESS: VirtualCpuAddress = IMAGE.start;

/// **The stack pointer a thread starts with.** Stacks grow down, so this is one past the highest
/// stack byte.
pub const STACK_TOP_VIRTUAL_ADDRESS: VirtualCpuAddress = STACK.end;

/// **The highest stack page**: the one page every loader maps, and the page below which a program
/// given a deeper stack gets the rest.
pub const STACK_TOP_PAGE_VIRTUAL_ADDRESS: VirtualCpuAddress = page_below(STACK_TOP_VIRTUAL_ADDRESS);

/// **The most stack pages a loader may map**, down from [`STACK_TOP_PAGE_VIRTUAL_ADDRESS`]. One
/// fewer than the band holds: the lowest page is a guard, so a stack at its limit faults before it
/// can touch the last page of a maximal image.
pub const MAXIMUM_STACK_PAGES: u64 = STACK.size_bytes() / PAGE_BYTES - 1;

/// **Where the kernel maps the current-CPU page**: the last page of [`PROCESS_PAGES`], in the same
/// 2 MiB page-table window as [`STACK_TOP_PAGE_VIRTUAL_ADDRESS`].
pub const CURRENT_CPU_PAGE_VIRTUAL_ADDRESS: VirtualCpuAddress = CURRENT_CPU_PAGE.start;

const CURRENT_CPU_PAGE: Window = PROCESS_PAGES.page(page_below(PROCESS_PAGES.end));

/// The page that ends at `end`, which the layout's own constants never place below zero.
const fn page_below(end: VirtualCpuAddress) -> VirtualCpuAddress {
    match end.checked_sub(PAGE_BYTES) {
        Some(start) => start,
        None => panic!("a page below address zero"),
    }
}

/// **Where a spawner maps the startup page**, read-only, in every process it starts: the one
/// fixed address a program reads before it can find any other window it was given. A page of
/// [`RUNTIME_WINDOWS`]. *(Name provisional.)*
pub const STARTUP_PAGE_VIRTUAL_ADDRESS: VirtualCpuAddress = STARTUP_PAGE.start;

const STARTUP_PAGE: Window = RUNTIME_WINDOWS.page(VirtualCpuAddress::new(0x1800_0000));

/// **Where the kernel maps the initial ramdisk archive**, read-only, into the first process before
/// its `_start` runs. The start of a window of [`RUNTIME_WINDOWS`]
/// [`INITIAL_RAMDISK_MAXIMUM_BYTES`] long.
pub const INITIAL_RAMDISK_VIRTUAL_ADDRESS: VirtualCpuAddress = INITIAL_RAMDISK.start;

/// **The largest initial ramdisk archive the layout holds**, in bytes: 256 MiB, up to the next
/// window a runtime places at `0x3000_0000`. A kernel refuses a larger archive rather than map it
/// over that window. *(Name provisional.)*
pub const INITIAL_RAMDISK_MAXIMUM_BYTES: u64 = 0x1000_0000;

const INITIAL_RAMDISK: Window = RUNTIME_WINDOWS.window(
    VirtualCpuAddress::new(0x2000_0000),
    INITIAL_RAMDISK_MAXIMUM_BYTES,
);

/// **The windows the system maps into a process without the program asking**: the startup page,
/// the initial ramdisk (into the first process only) and the current-CPU page, in address order.
/// A crate that places a window in the same band holds it apart from these with
/// [`assert_disjoint`]. *(Name provisional.)*
///
/// # Examples
///
/// ```
/// use memory_address_kinds::VirtualCpuAddress;
/// use moho_abi::layout::{assert_disjoint, Window, RESERVED_WINDOWS, RUNTIME_WINDOWS};
///
/// const SCRATCH: Window = RUNTIME_WINDOWS.window(VirtualCpuAddress::new(0x1400_0000), 0x10_0000);
/// const _: () = assert_disjoint(&[
///     RESERVED_WINDOWS[0],
///     RESERVED_WINDOWS[1],
///     RESERVED_WINDOWS[2],
///     SCRATCH,
/// ]);
/// ```
pub const RESERVED_WINDOWS: &[Window] = &[STARTUP_PAGE, INITIAL_RAMDISK, CURRENT_CPU_PAGE];

/// **Why a window or an image does not fit the layout.** Each variant names the numbers a reader
/// needs to fix the caller. [`Band::try_window`], [`Band::try_page`] and [`check_image`] return it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// The image starts in [`IMAGE`] and runs past its end, into the stack band.
    #[non_exhaustive]
    TooLarge {
        /// One past the image's last byte.
        image_end_virtual_address: VirtualCpuAddress,
        /// The lowest address the stack band reaches, which is where the image had to stop.
        stack_base_virtual_address: VirtualCpuAddress,
    },
    /// The range does not lie wholly inside the band it was checked against. For an image, it was
    /// linked for an address outside [`IMAGE`] and would land among other bands' pages.
    #[non_exhaustive]
    OutsideBand {
        /// The range's first byte.
        start_virtual_address: VirtualCpuAddress,
        /// One past its last byte.
        end_virtual_address: VirtualCpuAddress,
        /// The band it had to lie in.
        band: Band,
    },
    /// The range does not start and end on a page. *(Name provisional.)*
    #[non_exhaustive]
    NotOnAPage {
        /// The range's first byte.
        start_virtual_address: VirtualCpuAddress,
        /// One past its last byte.
        end_virtual_address: VirtualCpuAddress,
    },
    /// The range holds no byte: it ends at or below its start. *(Name provisional.)*
    #[non_exhaustive]
    Empty {
        /// The range's first byte.
        start_virtual_address: VirtualCpuAddress,
        /// Where it ends.
        end_virtual_address: VirtualCpuAddress,
    },
    /// The window runs past the top of the address space. *(Name provisional.)*
    #[non_exhaustive]
    Wraps {
        /// The window's first byte.
        start_virtual_address: VirtualCpuAddress,
        /// The length asked for.
        bytes: u64,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Error::TooLarge {
                image_end_virtual_address,
                stack_base_virtual_address,
            } => write!(
                f,
                "the program image is too large: it ends at {:#x}, past the stack's base at {:#x}; \
                 an image may be at most {} MiB",
                image_end_virtual_address.get(),
                stack_base_virtual_address.get(),
                IMAGE.size_bytes() >> 20
            ),
            Error::OutsideBand {
                start_virtual_address,
                end_virtual_address,
                band,
            } => {
                write!(
                    f,
                    "the range {:#x}..{:#x} is outside the band {:#x}..{:#x}",
                    start_virtual_address.get(),
                    end_virtual_address.get(),
                    band.start.get(),
                    band.end.get()
                )?;
                if band == IMAGE {
                    write!(
                        f,
                        "; relink the program at {:#x}",
                        IMAGE_BASE_VIRTUAL_ADDRESS.get()
                    )?;
                }
                Ok(())
            }
            Error::NotOnAPage {
                start_virtual_address,
                end_virtual_address,
            } => write!(
                f,
                "the range {:#x}..{:#x} does not start and end on a page of {PAGE_BYTES:#x} bytes",
                start_virtual_address.get(),
                end_virtual_address.get()
            ),
            Error::Empty {
                start_virtual_address,
                end_virtual_address,
            } => write!(
                f,
                "the range {:#x}..{:#x} holds no byte",
                start_virtual_address.get(),
                end_virtual_address.get()
            ),
            Error::Wraps {
                start_virtual_address,
                bytes,
            } => write!(
                f,
                "a window of {bytes:#x} bytes at {:#x} runs past the top of the address space",
                start_virtual_address.get()
            ),
        }
    }
}

impl core::error::Error for Error {}

/// **Does an image spanning `[start, end)` fit the layout?** `start` and `end` are the lowest and
/// highest page bounds over the image's loadable segments. A loader calls this before mapping
/// anything, so an image that does not fit costs nothing and says why.
///
/// # Errors
///
/// In the order they are checked: [`Error::Empty`] when `end` is at or below `start`,
/// [`Error::NotOnAPage`] when either bound is not on a page, [`Error::TooLarge`] when the image
/// starts in [`IMAGE`] and runs past its end, and [`Error::OutsideBand`] for any other image
/// [`IMAGE`] does not hold.
///
/// # Examples
///
/// ```
/// use moho_abi::layout::{check_image, Error, IMAGE};
///
/// // An image that fits is placed; one that runs into the stack is told so, in those words.
/// assert!(check_image(IMAGE.start(), IMAGE.start().checked_add(0x29_c000).unwrap()).is_ok());
/// let refusal = check_image(IMAGE.start(), IMAGE.end().checked_add(0x1000).unwrap()).unwrap_err();
/// assert!(matches!(refusal, Error::TooLarge { .. }));
/// assert!(refusal.to_string().contains("too large"));
/// ```
pub const fn check_image(start: VirtualCpuAddress, end: VirtualCpuAddress) -> Result<(), Error> {
    if end.get() <= start.get() {
        Err(Error::Empty {
            start_virtual_address: start,
            end_virtual_address: end,
        })
    } else if !start.is_multiple_of(PAGE_BYTES) || !end.is_multiple_of(PAGE_BYTES) {
        Err(Error::NotOnAPage {
            start_virtual_address: start,
            end_virtual_address: end,
        })
    } else if IMAGE.contains_range(start, end) {
        Ok(())
    } else if IMAGE.contains(start) {
        Err(Error::TooLarge {
            image_end_virtual_address: end,
            stack_base_virtual_address: STACK.start,
        })
    } else {
        Err(Error::OutsideBand {
            start_virtual_address: start,
            end_virtual_address: end,
            band: IMAGE,
        })
    }
}

/// **The bit at which each architecture's user half ends**, so every user address is below
/// `1 << shift`: aarch64 48, `x86_64` 47, `riscv64` under Sv39 38. Page-table code that splits the
/// halves can test its own numbers against this table.
pub const LOW_HALF_SPLIT_SHIFTS: &[(&str, u32)] =
    &[("aarch64", 48), ("x86_64", 47), ("riscv64", 38)];

// The layout's shape, checked where every consumer compiles it: the bands tile
// `[0, CODE_MODEL_CEILING_VIRTUAL_ADDRESS)` in `BANDS` order, which with `Band::new`'s own checks
// makes them disjoint and ordered; the ceiling is a user address on every architecture; and the
// reserved windows share no address. `verification.rs` proves the same layout per address with
// Kani.
const _: () = {
    let mut at = 0;
    let mut i = 0;
    while i < BANDS.len() {
        let band = BANDS[i].1;
        assert!(
            band.start.get() == at,
            "a band does not start where the band below it ends"
        );
        at = band.end.get();
        i += 1;
    }
    assert!(
        at == CODE_MODEL_CEILING_VIRTUAL_ADDRESS.get(),
        "the bands do not end at the code-model ceiling"
    );
    let mut shifts = LOW_HALF_SPLIT_SHIFTS;
    while let [(_, shift), later @ ..] = shifts {
        assert!(
            (CODE_MODEL_CEILING_VIRTUAL_ADDRESS.get() - 1) >> *shift == 0,
            "the layout reaches past an architecture's user half"
        );
        shifts = later;
    }
    assert_disjoint(RESERVED_WINDOWS);
};

// The derived constants, checked where every consumer compiles them.
const _: () = {
    assert!(IMAGE_BASE_VIRTUAL_ADDRESS.is_multiple_of(2 * 1024 * 1024));
    assert!(
        STACK_TOP_PAGE_VIRTUAL_ADDRESS.get() >> 21 == CURRENT_CPU_PAGE_VIRTUAL_ADDRESS.get() >> 21
    );
    assert!(
        STACK.contains(STACK_TOP_PAGE_VIRTUAL_ADDRESS)
            && STACK_TOP_PAGE_VIRTUAL_ADDRESS.is_multiple_of(PAGE_BYTES)
    );
    assert!(
        STACK_TOP_PAGE_VIRTUAL_ADDRESS.get() - (MAXIMUM_STACK_PAGES - 1) * PAGE_BYTES
            == STACK.start.get() + PAGE_BYTES
    );
    assert!(
        PROCESS_PAGES.size_bytes() == 16 * PAGE_BYTES
            && CURRENT_CPU_PAGE_VIRTUAL_ADDRESS.get() == PROCESS_PAGES.end.get() - PAGE_BYTES
    );
};

#[cfg(kani)]
mod verification;

#[cfg(test)]
mod tests;
