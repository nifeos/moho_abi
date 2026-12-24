# The stranger cadence

The release's whole claim is that a stranger, given this repository and nothing else, can build
the crate and run its proofs from the README alone. An agent with no prior knowledge of the project runs that check on a
cadence, and the weekly `stranger cadence` job fails when the
last run is past 28 days.

What a run is:

1. Start from nothing: a fresh agent with no memory, instructions or other context about the project,
   on a clean stock Ubuntu host, cloning the repository from GitHub. It reads only what a stranger
   finds: this repository, the pages it links to, its public issues, crates.io and docs.rs.
2. Follow the README and nothing else: build, test, and run the proofs.
   The README must name the build and test commands (with any feature a test target needs), the
   bare-metal build with `rustup target add`, the Kani install before the first `cargo kani`, how
   long the proofs take and how to run one harness, what a passing run prints that looks alarming,
   how to run and revert one falsification patch, and how to check the minimum Rust version.
   Each one it lacks is a finding.
3. Note every place the README lied, omitted, or assumed. Those are findings against the README,
   not against the stranger.
4. Commit the agent's report unchanged as `docs/stranger-test-runs/YYYY-MM-DD.md`, record its date
   on the line below, and add a paragraph after that line that begins `Result of that run:`, states
   the outcome in a sentence and links the report. Each finding becomes an issue only when it
   gives a wrong result, is a security matter or blocks other work, and otherwise goes on the
   repository's cleanup issue, the one open issue titled `Cleanup: small findings` (open it if
   there is none). Report a vulnerability privately, as `SECURITY.md` says, never in a public
   issue; when the report describes one, record the date now, and commit and link the report only
   after the release that fixes it. Link each public issue from that paragraph. The report sits in
   its own folder because the prose gates read `docs/*.md` only, and the standalone vocabulary and
   spelling checks skip `docs/stranger-test-runs/`; a report kept unchanged is not written to pass
   them.

Last run: 2026-12-19

Result of that run: the stranger read this file, `README.md`, the public GitHub issues and pull requests, crates.io and docs.rs, and it built and tested the crate, built all three bare-metal targets, ran the loom models, one Kani harness, one falsification patch and all 115 Kani harnesses in 57 minutes 48 seconds; `cargo +1.88 test` failed to compile. The report is [docs/stranger-test-runs/2026-12-19.md](stranger-test-runs/2026-12-19.md) and its journal is [docs/stranger-test-runs/2026-12-19-journal.md](stranger-test-runs/2026-12-19-journal.md). Its findings became issues [#80](https://github.com/nifeos/moho_abi/issues/80) for the Rust install step, [#81](https://github.com/nifeos/moho_abi/issues/81) for `cargo +1.88 test`, [#82](https://github.com/nifeos/moho_abi/issues/82) for the C linker, [#83](https://github.com/nifeos/moho_abi/issues/83) for the proof time, [#84](https://github.com/nifeos/moho_abi/issues/84) for Kani's own toolchain and memory, [#85](https://github.com/nifeos/moho_abi/issues/85) for the warning frequency, [#86](https://github.com/nifeos/moho_abi/issues/86) for the unpublished status, and [#87](https://github.com/nifeos/moho_abi/issues/87) for the `cargo-fuzz` install step; finding 6 is an unchecked minor example that needs no change, and finding 10 repeats finding 2. This change fixes the README for those issues and imports `crate::terminal as proto` in `src/terminal/tests.rs` so Rust 1.88 compiles the tests.
