# Bench progress

Running record of the benchmark work. Update as state changes.

## Purpose

`bench/` holds every benchmark program. One folder per program, one
sub-folder per framework, one `harness/` per program that loads each built
`.so` into litesvm and writes `results.json` (CU per instruction, `.so`
size). The docs benchmark page (`website/docs/benchmarks.mdx`) is filled from
those results.

`bench/unfinished/` holds programs moved out of `examples/` because they are
not for this framework or not updated to its current API. A program comes back
to `examples/` only after it is updated.

## Rules agreed with the user

- Programs: counter, escrow, treasury, in that order. launchpad and
  swiv-privacy stay in `examples/` untouched for now.
- Every implementation of a program does exactly the same thing: same
  accounts, same seeds, same state, same checks, same errors, same event.
  Anything a framework cannot match is listed in that program's `SPEC.md`
  under Deviations. Nothing is hidden.
- Naclac variants depend on `naclacframework/naclac-fw` branch `pending` by
  git. Anchor v2 depends on `otter-sec/anchor` branch `release-bump/2.0.0-rc.4`
  (package `anchor-lang`, `lang-v2/`). Quasar depends on `blueshift-gg/quasar`
  branch `master`. Anchor v1 is crates.io `anchor-lang =1.2.2`.
- One Cargo workspace per framework (different Solana and pinocchio versions
  and toolchains will not share one lockfile).
- Nothing is built or run locally. CI builds and runs. `bench.yml` is added
  after the first program is complete.
- After a program's bench exists, the matching `examples/<program>` is cut
  down to pinocchio + bytemuck only.

## Done

- `bench/` and `bench/unfinished/` created. Moved to unfinished:
  Protocol-v2, clear-msig, donation-relay, magicblock-labs, pump-fun-program,
  quasar-bench, token-vault, types-lab, vault.
- `examples.yml` deleted. `ci.yml` / `suites.yml` `paths-ignore` removed.
- `.gitignore` paths updated; `!/bench/**/*.md` added.

## Counter: confirmed facts

- Naclac variants share identical source; only Cargo features and the program
  id differ.
- Quasar `PodU64 += 1` is `wrapping_add` when `debug_assertions` is off
  (zeropod 0.3.5 `pod/numeric.rs`), so it wraps silently in release. Every
  implementation therefore uses an explicit `checked_add` with an `Overflow`
  error instead of `+=`.
- Anchor's own bench sets `overflow-checks = false`; every workspace here sets
  it `true`.
- All frameworks use their default 8-byte sha256 discriminators; Quasar is
  given the same 8 bytes explicitly.
- Quasar `has_one(authority) @ Error` is supported (`parse_trailing_error`).
- Naclac (`derive/src/accounts/field/checks/pda.rs`) and Anchor v2
  (`lang-v2/derive/src/pda.rs`, "macro-time PDA bump precomputation") compute
  the bump at compile time when every seed is a literal. The counter therefore
  uses the runtime seeds `[b"counter", authority]`, and the harness grinds a
  payer whose canonical bump is 255 for each program id, so every framework's
  derivation finishes on its first attempt.
- Naclac `init` under runtime seeds requires `bump`; non-init accounts without
  a stored bump are verified by `find_bump_for_address`.

- Naclac `#[system]` rewrites `+=`/`-=` to checked ops raising a framework
  error, so the bench copies write `checked_add`/`checked_sub` out explicitly
  and do not use `#[system]`.
- Naclac `#[error_code]` doc comments are only IDL messages (idl-build); the
  bench copies omit them.

## Counter: status

Spec: `bench/counter/SPEC.md`.

- naclac: written (5 programs, git dep on `pending`). Not yet compiled; CI
  does that.
- quasar: written (git dep on `master`). Not yet compiled.
- anchor-v1: written (crates.io `anchor-lang =1.2.2`), modular layout.
- anchor-v2: written (git dep `release-bump/2.0.0-rc.4`, `default-features =
  false`, `#[event(bytemuck)]`), modular layout. Not yet compiled.
- File layout rule: every framework's program has the same tree: `lib.rs`
  (declares `pub mod` errors, events, instructions, state and only delegates),
  `errors.rs`, `events.rs`, `state.rs`, `instructions/{mod,initialize,
  increment,decrement}.rs`. Each instruction file holds its accounts struct and
  a free handler function. No `constants.rs` anywhere: Quasar's `#[seeds]`
  needs a byte-string literal, so the seed `b"counter"` is a literal in all.
- No `#[inline(always)]` on any handler in any implementation. The handlers
  are called once, and adding it to only some frameworks would skew size and
  CU.
- Known remaining style difference: Quasar's handlers take `&mut Accounts`
  (not `ctx`).
- harness: written (`bench/counter/harness`, upstream litesvm 0.18.0 with the
  Solana crate pins Anchor's bench compiles against). Checks every SPEC
  behaviour per implementation (state, authority, events with a fixed Clock
  timestamp, errors 6000/6001/6002, double initialize, non-PDA account), then
  writes CU and `.so` size to a results file. Panics with a message naming the
  implementation on any mismatch. Not yet compiled.
- examples/counter cleanup: not started.
- `.so` expected at `<fw>/target/deploy/*.so` for each workspace; the harness
  fails with a clear message if one is missing.

## Next step

1. Build flags match `naclac build` (`cli/src/commands/build.rs`): one
   `cargo build-sbf --manifest-path <program>/Cargo.toml --tools-version v1.58
   --arch v3 --sbf-out-dir <fw>/target/deploy` per program, never a whole
   workspace at once (cargo would unify the naclac-lang features of all five
   variants). The same flags are used for Anchor and Quasar.
   `.github/workflows/bench.yml` is written (4 parallel build
   jobs, then one harness job; uploads `counter-results` with `counter.json`
   and the resolved git sources). Triggers on pushes to `pending` touching
   `bench/counter/**`, or by hand. Not yet run.
2. Push to `pending`, then read the CI result (`gh run list`, `gh run view`)
   and fix whatever it reports. Known risks to check first: Anchor v2
   `rust-version = 1.95.0` against the platform-tools rustc; Quasar built with
   plain `cargo build-sbf` instead of its CLI; the exact `has_one ... @ Error`
   and `seeds(.., authority)` syntax in each framework.
3. Cut `examples/counter` down to pinocchio + bytemuck (remove
   counter_borsh, counter_wincode, counter_wincode_pinocchio, counter_zc, their
   `tests/kit` TypeScript tests, `cu.md`).
4. Fill the Counter tables in `website/docs/benchmarks.mdx` from `results.json`.
