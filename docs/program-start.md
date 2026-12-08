A thread starts at the entry and on the stack that
[`thread_control_block::CONFIGURE`] gave it. The stack pointer is that value exactly: nothing
aligns it or pushes onto it, so a starter passes a 16-byte-aligned address. On `x86_64` a C
function expects the stack pointer 8 bytes below such an address, as if a `call` had pushed a
return address, so an entry point written as one first runs a `call` of its own. The thread
pointer is the one `CONFIGURE` gave, zero if none.

The thread finds four start words in the registers that carry a C function's first four
arguments, so an entry point may be an `extern "C"` function of four `u64` parameters:

| start word | aarch64 | riscv64 | `x86_64` |
|---|---|---|---|
| 0 | `x0` | `a0` | `rdi` |
| 1 | `x1` | `a1` | `rsi` |
| 2 | `x2` | `a2` | `rdx` |
| 3 | `x3` | `a3` | `rcx` |

On `x86_64` start word 3 is in `rcx`, where a C function reads its fourth argument, and not in
`r10`, where the trap carries word 3. Every other general register is zero, and so are the
floating-point and vector registers.

A thread started with [`thread_control_block::START`] gets the words its starter passed. The
first program, the progenitor, gets its words from the kernel:

| start word | the progenitor receives |
|---|---|
| 0 | the console's register shape, read with [`uart::RegisterShape`] |
| 1 | the length in bytes of the initial ramdisk archive, mapped read-only before it starts |
| 2 | the rights on the file service rendezvous, or 0 when the machine has no file service |
| 3 | the version pair of the kernel's interface |

The version pair is one `u32` in the low half of the word, laid out as the crate's [`VERSION`][crate-version] is: the
breaking part in bits 31 to 16 and the additions part in bits 15 to 0. A program runs on a
kernel whose breaking part equals the one the program declares and whose additions part is at
least as large.

Names here are provisional.
