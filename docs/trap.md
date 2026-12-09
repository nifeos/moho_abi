# The trap

| | aarch64 | riscv64 | `x86_64` |
|---|---|---|---|
| instruction | `svc #0` | `ecall` | `syscall` |
| written by every call | `x0` to `x5` | `a0` to `a5` | `rdi`, `rsi`, `rdx`, `r10`, `r8`, `r9`, `rcx`, `r11` |

A program loads the number and the six words into the registers that the crate root's
table names and runs the instruction. Execution continues at the next instruction, with the answer in the same six
registers. Word 0 comes back where it went in, so on `x86_64` the result is in `rdi`, not in
`rax` as on Linux. [`system_call::Call`] holds one call's number and words, and each typed call
in [`system_call`] says which words its method reads and which it answers.

A caller treats all six word registers as written by every call, including the words a method
does not answer. On `x86_64` the `syscall` instruction itself also writes `rcx` (the return
address) and `r11` (the flags), so a caller treats those two as written too. Every other register comes
back as it was:

- the number register (`x8`, `a7`, `rax`) and the stack pointer;
- the thread pointer (`tpidr_el0`, `tp`, the `fs` base);
- every other general register;
- the floating-point and vector registers, which the kernel keeps for each thread: `q0` to `q31` with
  `fpcr` and `fpsr` on aarch64, `f0` to `f31` with `fcsr` on riscv64, and the `x87` registers,
  `mxcsr` and `xmm0` to `xmm15` on `x86_64`.

The condition flags are not promised. The wider vector units (the Scalable Vector Extension on
aarch64, the vector extension on riscv64, the Advanced Vector Extensions on `x86_64`) are off,
and an instruction that uses one faults.

[`program_start`] says how a program starts: its registers, its stack and its start words.
