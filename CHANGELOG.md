# Changelog

Dates are UTC. One line per release, what changed and why, so a reader of the diff has the
sentence beside it.

## 0.1.0-pre.1

- First version.
- Add the `layout` module, the user address-space layout, so every program checks its fixed
  addresses against one set of bands. No interface takes id 2 again.
- Add the `program_argument` module, the argument page, folded from its own crate so the page's
  writer and reader share this crate. It keeps its interface id 18 and its version 2.0, which the
  crate's `VERSION` does not cover.
- Add the `block_roster` module, the page that lists the attached block devices, folded from its
  own crate. It keeps its interface id 5 and its version 1.0, which the crate's `VERSION` does not
  cover.
- Add the `environment` module, the page that carries a process's time zone, locale and terminal
  type, folded from its own crate. It keeps its interface id 13 and its version 1.0, which the
  crate's `VERSION` does not cover.
- Add the `byte_sink` module, the framing a writer sends bytes to a sink in, folded from its own
  crate. It keeps its interface id 6 and its version 1.0, which the crate's `VERSION` does not
  cover. A contract module's scan now reads each variant of a public enum with an integer
  representation as a number to pin.
- Add the `clock` module, the wall-clock page and its propose protocol, folded from its own crate
  so the clock service and its readers share this crate. It keeps its interface id 8, its version
  1.0 and its magic `CLOCKv01`. The crate's `VERSION` does not cover them. A contract module's
  scan now reads an array of numbers as a literal, and its loom models run only under
  `--cfg loom`.
- Add the `grant` module, the grant declarations and capability slot numbers, folded from its own
  crate so a program, its spawner and its planner share this crate. It keeps its interface id 17
  and its version 1.0, which the crate's `VERSION` does not cover.
- Refuse a clock request the service cannot decode with a `service_error` code rather than the
  clock's own `Status` 4, so every service's refusals read alike. `Status::BAD_REQUEST` is gone,
  and `Status::from_reply` and `State::from_reply` read a reply's first word.
- Make the clock's `Operation::decode` refuse an unknown opcode first and a set reserved bit
  second, with a `DecodeError` shaped like the byte-sink framing's, so a service decodes every
  protocol in one order. A refusal's reply carries the code and then 0.
- Make `Operation::decode` take both request words and refuse a `STATE` request whose second
  word is not zero, since the contract reserves that word and a set bit there would otherwise pass
  unseen.

## BUGS

- The template's lag check guards the CI pin, not this file; a change that matters to a user of
  the crate belongs in a release line here.
