# AGENTS.md — engineering contract

Cineo: an independent Rust media center for Stremio-protocol addons, for
Linux x86_64 and Windows x86_64 (ADR-0022, ADR-0027; macOS paused, ADR-0056), with an Android
port for arm64 and 32-bit ARM in progress and released as APKs (ADR-0028, ADR-0029, ADR-0050), with an
experimental Android TV interface in it (ADR-0049). Scope and current state:
`docs/COMPATIBILITY.md`. Known limitations: `docs/TECHNICAL_DEBT.md`.

## Architecture invariants (docs/ARCHITECTURE.md, docs/adr/)
- Dependency direction: shells → IO crates → `cineo-core`. **`cineo-core`
  does no IO**: no network, filesystem, clock or async runtime. Time and IO
  results are inputs; effects are returned as data (ADR-0001).
- `cineo-core` returns typed messages, never user-visible prose; the shell
  words them (ADR-0017).
- New crate = new IO/dependency boundary only (ADR-0002). A new concept is a
  module.
- Addon data is untrusted. Lenient field parsing with recorded warnings →
  strict domain types (ADR-0003). Follow the reference-client semantics in
  `docs/ADDON_PROTOCOL.md`.
- All HTTP goes through `cineo-net` and its `NetPolicy` (ADR-0006). The one
  exception is BitTorrent traffic inside `cineo-stream` (ADR-0012). The
  player only receives typed commands (ADR-0014), including those from the
  phone's remote control, whose LAN listener also lives in `cineo-net`
  (ADR-0044).
- The goal is Stremio-equivalent behavior. Cloud sync goes only through our
  own end-to-end encrypted server, `crates/cineo-sync-server` (ADR-0043);
  the server never sees plaintext, and the app's sync client uses
  `cineo-net`.
  Non-URL stream sources go through our own `cineo-stream` engine, never
  Stremio's server (ADR-0010).
- Changing any of these requires a new or updated ADR **before** the code.

## Workflow
1. Understand → read the relevant docs and code. Do not guess current
   behavior; check it.
2. Plan. For multi-file or behavior changes, write a short plan (files,
   tests, docs, ADR impact) and get it approved.
3. Implement the smallest vertical slice. No unrelated refactors, renames
   or reformatting.
4. Test. Every behavior change gets a test; every bug fix gets a regression
   test written first.
5. Verify with `scripts/check.sh` (or `--quick` while iterating). It mirrors
   CI.
6. Review your own diff: scope, error handling, security, tests, docs.
7. Update the docs in the same change (below), then summarize what you
   changed and **how you verified it**.

## Commands
- `scripts/check.sh` — all gates: fmt, clippy `-D warnings`, tests,
  cargo-deny.
- `cargo test -p <crate> <name>` — a single test.
- `cargo fmt --all` — formatting (rustfmt, edition 2024).

## Documentation sync (mandatory, same change)
- User-visible or protocol behavior → `docs/COMPATIBILITY.md` (status only
  goes up with a named test) and `docs/ADDON_PROTOCOL.md`.
- Architecture → ADR + `docs/ARCHITECTURE.md` + this file if an invariant
  changed.
- Security-relevant defaults → `docs/SECURITY.md`.
- New dependency → `docs/DEVELOPMENT.md#dependencies` (+ `docs/LEGAL.md` for a new
  license).
- Known limitation left in place → `docs/TECHNICAL_DEBT.md`.

## Honesty rules
- Label claims **VERIFIED** (tested or observed), **INFERRED** (reasoned) or
  **UNKNOWN**. Never present inferred behavior as fact.
- Docs describe what exists and is tested, not intentions.
- Research current versions and docs (crates.io, official docs) before
  choosing dependencies or relying on tool behavior. Do not answer from
  memory.
- Do not copy code from stremio-web (GPL-2.0) or stremio-shell-ng (no
  license). Record any adapted code in `docs/LEGAL.md`.

## Commits
Conventional Commits (`feat(core): …`, `fix(net): …`, `docs: …`, `ci: …`).
One topic per commit or PR.
