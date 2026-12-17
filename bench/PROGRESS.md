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

## Counter: CI result

Bench run 49869709541 (commit `2bd455e`) passed: all 8 implementations built
and passed every harness check. Results are recorded in
`bench/counter/RESULTS.md` and `bench/counter/results.json`, and the Counter
tables and `BenchChart` data in `website/docs/benchmarks.mdx` are filled from
them. Reproduce-section and Tool versions table in the docs page are updated
(platform-tools compiler version and Solana CLI version are not in the CI log,
so they are not stated).

`examples/counter` is cut to the pinocchio + bytemuck `counter` program: the
four other program folders, their generated clients, IDLs and deploy outputs,
their kit/legacy tests, the stale `cu.md` and their `Naclac.toml` entries are
removed. Not compiled or tested yet; CI (`ci.yml` / `suites.yml`) will show if
anything still depended on them.

Counter is complete.

## CI gates (decided with the user)

Order in `.github/workflows/bench.yml`: per program, `cargo clippy --manifest-path
<member>/Cargo.toml -- -D warnings`, then the SBF build; then in the harness job
`cargo clippy --manifest-path <program>/harness/Cargo.toml --all-targets --
-D warnings`, then the harness run. A warning in any of them fails the job.
Warnings are fixed, never allowed. Clippy only lints the local crates (git and
registry dependencies are capped by cargo). Unverified until the first run:
that every program crate passes a host `cargo clippy` (they are `no_std`
cdylibs).

## First CI run with the clippy gate (run 49906133016)

Passed clippy and the SBF build: all Naclac programs (counter and escrow, 10
members), counter on Anchor v2 and Quasar. Failed at clippy:

- Anchor v1, counter and escrow: `ambiguous_glob_reexports` from
  `pub use instructions::*;` next to the `#[program]` exports. Fixed by a
  private `use instructions::*;`, as Naclac and Quasar already had. Applied to
  Anchor v2 as well so the four frameworks stay identical.
- Anchor v1 escrow: `CpiContext::new` / `new_with_signer` take the program
  `Pubkey` in anchor-lang 1.2.2, not an `AccountInfo`. Now
  `ctx.accounts.token_program.key()`.
- Anchor v2 escrow: `unused variable: id` on `#[instruction(id: u64)]`, from
  Anchor's own generated `exit_accounts` (Anchor's Treasury bench allows the
  lint in its crate for the same reason). Fixed without an `allow` by naming
  the argument `_id` in the attribute and in the seeds that read it, which is
  the compiler's own suggestion. Reported to the user.
- Quasar escrow: `PodU64: SchemaWrite<..>` not satisfied. Cause: upstream
  Quasar at `b0de7db` has `quasar-lang` on `wincode 0.4`, and a fresh resolve
  picks `zeropod 0.3.6` (wincode ^0.5.5), so the two `wincode` versions
  disagree. This is an upstream problem: it does not build from a fresh
  resolve. Quasar's own `Cargo.lock` pins `zeropod 0.3.3` (wincode 0.4.9).
  Fixed in `bench/escrow/quasar/Cargo.toml` only, with `zeropod = "=0.3.3"`
  (`zeropod 0.3.3` has the `PodU64` methods the bench uses). The counter
  Quasar bench builds without it and is left unpinned. No lockfiles are
  committed. The user permitted a lint `allow` for this one dependency in the
  Quasar escrow only, if cargo's `unused_dependencies` warning fires for it;
  none has been added. Add `[lints.cargo] unused_dependencies = "allow"` to
  that one Cargo.toml only if CI shows the warning.

IMPORTANT: the user's local `quasar-master` checkout has uncommitted edits
(`git status` shows `lang/Cargo.toml`, `spl/Cargo.toml` and others modified, and
examples that do not exist upstream such as `escrow-state`, `counter`,
`treasury`). Upstream `b0de7db` has only `escrow`, `multisig` and `vault`.
Anything read from the local checkout may differ from what CI builds. Upstream
`quasar-spl` does have `TokenCpi::transfer_checked` and a `token(mint, authority)`
behaviour with a `check` path, so the Quasar escrow API matches.

## Second CI run (run 49911505344)

Clippy passes for all 8 escrow and counter programs, including the Quasar
escrow with the `zeropod` pin (no `allow` was needed). Only the Anchor v1 and
v2 escrows fail, at the SBF link step with `--arch v3`: the object of
`spl_token_confidential_transfer_proof_extraction` (from
`spl-token-2022-interface`, pulled in by `anchor-spl`) is incompatible with the
program object; it is the only dependency rlib left outside the fat-LTO merge.
Not seen in any program without `anchor-spl`.

Actions taken (agreed with the user):
- Anchor v1 escrow: `anchor-spl` with `default-features = false, features =
  ["token", "mint"]`. The default features include `token_2022`, which pulls
  the failing crate. Classic SPL Token only, as in the Naclac and Quasar
  escrows. A forced deviation from "default features".
- Anchor v2 escrow: `anchor-spl` (`spl-v2`) depends on `spl-token-2022-interface`
  unconditionally, so there is no feature switch. A TEMPORARY, non-gating job
  `diagnose-anchor-v2-arch` in `bench.yml` builds it with `--arch v0` and
  `--arch v3` to learn whether the failure is specific to v3. The v0 build is
  a diagnostic only and must never enter the results. Remove the job once the
  question is answered. Options after that: drop `anchor-spl` in the v2 escrow
  for direct `pinocchio-token` CPIs, or report "does not build for SBPF v3".

## Third CI run (run 49913954756)

- Diagnostic result: the Anchor v2 escrow BUILDS with `--arch v0` and FAILS to
  link with `--arch v3` (same `spl_token_confidential_transfer_proof_extraction`
  incompatible-object error). The failure is specific to SBPF v3. The
  diagnostic job is removed from `bench.yml`.
- Anchor v1 escrow failed at clippy: `anchor-spl` needs exactly one of
  `solana-v3` / `solana-v4`, and `default-features = false` had dropped
  `solana-v3`. Added back (`features = ["token", "mint", "solana-v3"]`).
- Open decision for the Anchor v2 escrow on v3 (see the conversation): direct
  `pinocchio-token` CPIs instead of `anchor-spl`, or report that it does not
  build for SBPF v3. Building it for v0 is NOT acceptable for the results
  (different architecture from every other column).

## Anchor v2 escrow: trying `anchor-next`

On the user's request, `bench/escrow/anchor-v2` now depends on branch
`anchor-next` of `otter-sec/anchor` (commit `f27abd7`, 2026-12-10, same
`2.0.0-rc.4` label, same package names) to see whether the SBPF v3 link failure
is fixed there. Its `spl-v2/Cargo.toml` has the same unconditional
`spl-token-2022-interface = "2"` dependency, so a fix is not expected from the
dependency list. `bench/counter/anchor-v2` stays on `release-bump/2.0.0-rc.4`.
If `anchor-next` links, the counter must move to the same branch (and be
re-measured) so the Anchor v2 column uses one source; if it fails the same way,
revert the escrow to `release-bump/2.0.0-rc.4`.

## Fourth CI run (run 49916264278): `anchor-next` did not help

- Anchor v2 escrow on `anchor-next` fails the same way as `release-bump`.
- Anchor v1 escrow with `anchor-spl` trimmed to `token`/`mint`/`solana-v3`
  passes clippy but still fails to link with the same crate: the `solana-v3`
  feature itself enables `dep:spl-token-2022-interface-v3`, so the crate comes
  back whatever `token_2022` does.
- Newest releases: `spl-token-confidential-transfer-proof-extraction` 0.7.0 and
  `spl-token-2022-interface` 4.0.0 (both 2026-10-28). Anchor v2 pins interface
  `"2"` (-> proof-extraction ^0.5), Anchor v1's default cohort uses `^3` (-> ^0.6),
  so neither reaches them from our manifests. Anchor v1 has a `solana-v4`
  feature set that uses interface 4.0.0.
- TEMPORARY non-gating job `diagnose-anchor-escrow` in `bench.yml` (remove it
  when answered): v2 escrow at arch v2 and v1, v1 escrow at arch v2, and v1
  escrow at arch v3 with the `solana-v4` feature set (a `sed` edit on a CI
  checkout only).
- User's plan if the dependency cannot be bumped: build ALL frameworks at the
  highest arch where Anchor links (likely v2), and return to v3 once Anchor
  fixes it. Do not mix architectures between columns.

## Fifth CI run (run 49917551131): arch v2 for every framework

Diagnostic results: the Anchor v2 escrow links on arch v1 and arch v2 and fails
only on v3; the Anchor v1 escrow links on arch v2. The `solana-v4` test on v3
was mis-set (`anchor-spl` re-enabled the default `solana-v3` features, so the
two feature sets clashed) and is dropped.

The Anchor v2 escrow is back on `release-bump/2.0.0-rc.4` (same as the counter),
since `anchor-next` fixed nothing. Its arch-v2 link was proven on `anchor-next`;
the earlier arch-v0 diagnostic proved `release-bump` links on a lower arch, so
v2 on `release-bump` is expected but not yet confirmed.

Decision (user, final): Counter stays on `--arch v3` and is unaffected. Only
the Escrow bench (and any later program that uses Anchor's SPL crates) is
built with `--arch v2`, with `--tools-version v1.58`, for every framework in
that program. `bench.yml` picks the arch from the program (`escrow` -> v2,
otherwise v3). The diagnostic job is removed. Never mix architectures between
columns of one program. When Anchor fixes the v3 link failure, switch Escrow
back to `v3` and remeasure. The arch and the reason are stated in
`bench/escrow/SPEC.md` ("Why arch v2") and on the docs page. Naclac's own CLI
defaults to v3; the Escrow bench overrides it on purpose.

Counter numbers: valid for Naclac, Quasar and Anchor v1. The Anchor v2 column
is still stale (measured with `guardrails` off); it is refreshed by the next
full run.

## Sixth CI run (run 49919167102)

All 8 builds passed (Counter on arch v3, Escrow on arch v2, both Anchor escrows
included). Both harness jobs failed at the harness clippy gate on one lint,
`clippy::result_large_err`: `send` returned `Result<_, FailedTransactionMetadata>`.
Fixed without an `allow` by returning `Box<FailedTransactionMetadata>`
(`TxResult`, `.map_err(Box::new)`) in both harnesses. The harnesses have not run
yet; the first run will show whether every behaviour check holds.

## Seventh CI run (run 49920083117, commit a9348cf): everything passes

All builds, both clippy gates and both harnesses pass: Counter (arch v3) and
Escrow (arch v2), 8 implementations each, every behaviour check holds.

Done from this run: `bench/counter/RESULTS.md` and `results.json` refreshed (only
the Anchor v2 column changed: it now has the guardrails on, 1,879 / 901 / 903
CU, 12,672 bytes); `bench/escrow/RESULTS.md` and `results.json` written; the
docs page has the Counter Anchor v2 column, both Escrow tables, the `BenchChart`
data, the Naclac commit and the top note updated.

Done: `examples/escrow` is cut to the pinocchio + bytemuck `escrow` only (the
four variant programs, their generated clients, IDLs, on-chain IDLs, deploy
outputs, kit/legacy tests, `cu.md` and the `Naclac.toml` entries are removed;
`SIZE_INVESTIGATION.md` and `programs/escrow/tests/quasar_compare.txt` are the
user's records and were left). Not compiled or tested; CI will show whether
anything depended on the removed files.

Remaining:
1. Treasury (spec first, as for Counter and Escrow).
2. When Anchor fixes the SBPF v3 link failure with its SPL crates: switch the
   Escrow bench back to `--arch v3`, remeasure, update RESULTS, docs and the
   "Why arch v2" notes.

## Treasury: findings before the spec

- The docs page is already current: only the Treasury cells (12 instructions
  plus the size row, on both tabs) are still `Pending`.
- Upstream Quasar (`b0de7db` and the current master head) has only `escrow`,
  `multisig` and `vault`; there is NO upstream `treasury`. The Quasar Treasury
  and the Anchor v2 Treasury (`bench/programs/treasury/anchor-v2` with its
  `DEVIATIONS.md`) exist only in the user's local checkouts; both are the
  user's own ports of the Naclac Treasury. There is no Anchor v1 Treasury.
  The local Quasar checkout is dirty, so the local Quasar port may not match
  the upstream API CI builds.
- Naclac `examples/Treasury` is ONE program (pinocchio runtime, bytemuck
  layout, 12 instructions, discriminators 1-12, accounts with discriminators
  1-3, 18 errors from 6000). The docs table needs Naclac Treasury on all five
  runtime/layout pairs, so four more Naclac variants are needed.
- `FixedVec`, `ZcEnum` and `Bool` live in the `naclac-pod` crate and have no
  borsh or wincode impls (grep finds none), so the existing source can only
  build with the bytemuck layout. The borsh and wincode variants need heap
  types (`Vec`, plain enum, `bool`) and their own state definitions.
- The Treasury exercises: fixed-capacity vector (members, approvals), enum
  state, optional account (`note` in `propose`), remaining accounts (`approve`),
  realloc (`resize_note`), close (`close_proposal`), self-CPI event
  (`execute`), return data (`execute` returns the vault lamports), signed
  lamport transfer from a PDA, unsigned transfer (`deposit`), relation
  constraints between accounts.
- State bytes differ by layout (FixedVec is a `u16` length plus 5 x 32 bytes;
  a heap `Vec` is not), so the Treasury spec should be defined by behaviour
  (outcomes, errors, events, return data, lamports, closed accounts, account
  sizes) and not by state bytes. The harness would then not decode state.

## Treasury: decisions and status

User decisions: the spec is defined by behaviour (the harness never decodes an
account); framework-level error codes are asserted per framework (read from
source where possible; unknown ones are printed by the harness and tightened
from CI output); arch v3; each layout and framework uses its natural types
(bytemuck: `FixedVec`/`ZcEnum`/`Bool`; borsh, wincode, Anchor v1: `Vec`, plain
enum, `bool`).

`bench/treasury/SPEC.md` is written and NOT yet reviewed by the user. No
programs or harness yet. Design notes: 8-byte sha256 discriminators for
instructions, accounts and events (the Naclac example uses 1-byte custom ones;
the bench uses the default like Counter and Escrow); every account created at
maximum capacity so only `resize_note` changes a size; the note is 57 bytes;
the `execute` event is a self-CPI and the harness checks only the end of the
inner instruction data (the tag differs per framework); the harness grinds keys
so every searched PDA has bump 255.

Security review of the Naclac Treasury (user asked for it; "hackers must not
penetrate"). Added to the spec, for every implementation: (1) `execute` requires
the executor to be a current member (`NotAMember`); (2) `execute` counts only
approvals by current members (removing a member did not revoke their approvals);
(3) `execute` rejects `recipient == vault` (Naclac gets it from its duplicate
account check; the others need an explicit check; otherwise the payout moves
nothing but still reduces `total_deposited`); (4) `resize_note` requires
`new_space >= 57`, new error `InvalidSpace` = 6018. Considered, not added:
`approve` while paused, threshold above member count, stale approvals filling
the 5 approval slots (jams one proposal, cannot move funds).
`examples/Treasury` has the same gaps. By the "fix everywhere" rule it must get
the same four changes (surfaced to the user; do it when the example is cut).

FIRST TREASURY CI RUN (run 49933292463): all 5 Naclac variants and Anchor v2
passed clippy and the SBF build on the first try. Two failures, both fixed:
- Anchor v1 `approve`: `require!` only takes Anchor errors, not a raw
  `ProgramError`; now an explicit `if !account.is_signer { return Err(..) }`.
- Quasar `execute`: `emit_cpi!` expands to `self.program.emit_event(&event,
  &self.event_authority, crate::EventAuthority::BUMP)` and so needs `self`; the
  free handler now makes that same call through `accounts`.
Open, not hidden: cargo's `unused_dependencies` lint prints `unused dependency
anchor-lang` for the two Anchor v1 programs (counter and treasury) even though
the code uses it; it is a cargo manifest lint, not a rustc lint, so `-D warnings`
does not turn it into an error. Cause not established (suspected false positive
through Anchor v1's proc macros); not suppressed.

SECOND TREASURY CI RUN (run 49937501908): all 12 builds green; Counter and
Escrow harnesses green; the Treasury harness panicked on the first
implementation (`naclac-pinocchio-bytemuck`) at the `resize_note` rent check
after every earlier check had passed. Cause was the harness, not Naclac: litesvm
applies SIMD-0437 (`lamports_per_byte` 6333 / 5080 / 2575 / 1322 steps) and the
CI feature set has 2575 active, so a resized 157-byte note correctly holds
285 x 2575 = 733,875 lamports, not the 1,983,600 my hard-coded 6,960 gave. The
harness now reads the Rent sysvar from the VM (`solana-rent ~4.4.0`, the version
litesvm uses). The other 7 implementations had not run yet. The Treasury
harness now also runs every implementation even if one panics (`catch_unwind`),
prints each panic as it happens, and fails at the end listing all failed
implementations, so one CI run shows every mismatch. (Counter and Escrow
harnesses still stop at the first panic; they pass.)

THIRD TREASURY CI RUN (run 49939140254): 6 of 8 implementations passed the whole
lifecycle (all 5 Naclac variants and Anchor v1). Anchor v2 and Quasar failed only
on `resize_note` below 57 bytes: the framework itself rejects it with
`AccountDataTooSmall` while loading the account, before the handler's
`InvalidSpace` check. Fix: the explicit check (and the now-unused `NOTE_SIZE`)
is removed from Anchor v2 and Quasar; the harness expects `AccountDataTooSmall`
for those two (`framework_rejects_small_resize`) and `InvalidSpace` (6018) for
the rest; the spec's `resize_note` rule says so.

NACLAC REALLOC FLOOR (verified by reading the source, after an earlier wrong
claim that Naclac had no such check): `derive/src/accounts/field/realloc.rs`
rejects `realloc = <expr>` below `T::SPACE` on an `Account<T>` with
`NaclacError::AccountDataTooSmall` (code `10000 + account_index * 100 + 10`, so
10110 for `note`, index 1), same in every runtime and layout, and
`tests/realloc` covers all five variants. `realloc` runs in `teardown`, after the
handler, so the bench's explicit `NOTE_SIZE` check in the Naclac handlers always
fired first and the framework check was never exercised. Fix: the check, the
`InvalidSpace` variant and `NOTE_SIZE` are removed from all five Naclac Treasury
programs; the harness has `SmallResize` (Handler = Anchor v1 `InvalidSpace`
6018, NaclacFramework = 10110, Runtime = `AccountDataTooSmall` for Anchor v2
and Quasar), replacing the `framework_rejects_small_resize` flag. `Note::SPACE`
is 57 in every Naclac layout (zero-copy struct is `repr(C, packed)`, 49 + 8);
the harness already asserts 57-byte notes. Not yet confirmed by CI.

Framework-level errors observed so far (`InstructionError(0, ..)`; Naclac is
identical across its five variants):

| case | Naclac | Anchor v1 | Anchor v2 | Quasar |
| --- | --- | --- | --- | --- |
| wrong vault bump (create_treasury) | 10206 | 2006 | InvalidSeeds | InvalidSeeds |
| account already exists (create / propose / init_note) | 10114 / 10214 / 10114 | 0 | 0 | AccountAlreadyInitialized |
| relation mismatch (admin / treasury / proposer) | 10121 | 2001 | 2012 | 3005 |
| execute recipient is not the proposal's | 10221 | 2001 | 2012 | 3005 |
| missing admin signature | 10002 | 3010 | MissingRequiredSignature | MissingRequiredSignature |
| invalid status argument | 10012 | 102 | InvalidInstructionData | InvalidInstructionData |
| wrong vault (deposit) | 10206 | 2006 | InvalidSeeds | 3002 |
| execute with the vault as recipient | 10325 | 2040 | InvalidArgument (explicit) | AccountBorrowFailed (structural) |
| merge_notes of a note into itself | 10125 | 2040 | not yet observed | not yet observed |
| resize / merge by another member | 10121 | 2001 | not yet observed | not yet observed |

Quasar's structural duplicate rejection is confirmed by the vault-as-recipient
case (no explicit check there). The exact codes will be pinned in the harness
per framework once a run completes every case for all 8.

STATUS UPDATE 2: the Treasury harness is written (`bench/treasury/harness`) and
`treasury` is in the harness-job matrix of `bench.yml`, so the next push builds,
lints and tests all of it. Nothing of Treasury has been compiled yet. The harness
asserts exact codes for every `TreasuryError` and for `MissingRequiredSignature`
(approve); for framework-level failures (seeds, relations, missing signature,
duplicate account, invalid status byte, account already exists) it asserts only
that the transaction fails and prints `observed <key> | <case> | <error>` so the
real codes can be read from the CI log and then pinned per framework. It grinds
the admin so treasury, vault and proposal-0 bumps are 255, and a member whose
note-0 bump is 255. It measures all 12 instructions (approve with 2 approvers).

STATUS UPDATE: all 8 Treasury programs are now written (Naclac x5, Anchor v1,
Anchor v2, Quasar) and all 4 frameworks are in the `bench.yml` build matrix
(arch v3); the harness is next and the harness-job matrix does not list
treasury yet. Notes: Anchor v2 uses `anchor_lang::system_program::transfer`
(the ergonomic path), not the direct `pinocchio_system` call of the local port;
`from`/`to` duplicate check in Anchor v2 `merge_notes` is left to its borrow
tracking and in Quasar/Naclac to the structural duplicate check (the harness
must confirm each); `recipient != vault` is explicit in Anchor v1 and v2 only.
Quasar keeps the local port's `abort` shim and host-only `wincode = "0.4"`
dependency, and pins `zeropod = "=0.3.3"` as in the escrow.

(older status) the 5 Naclac Treasury variants are written under
`bench/treasury/naclac/programs/{treasury, treasury_zc, treasury_borsh,
treasury_wincode, treasury_wincode_pinocchio}` (zero-copy source in `treasury` and
`treasury_zc`, heap source in the other three; heap uses `#[max_len(5)] Vec<Address>`,
a plain `#[defined_type]` enum and `bool`). They are NOT compiled yet. Added only
the `treasury`/`naclac` entry to the `bench.yml` build matrix (not to the harness
matrix) for an early compile + clippy check; `ARCH` stays v3 for treasury.
Program ids reuse known-valid ids from the Counter bench (separate svm per
program, so no clash): treasury `2bfcZf...` (the example's), zc `3377S5...`,
borsh `BKPVSL...`, wincode `DDmzYu...`, wincode_pinocchio `2RwdRp...`.
Not yet written: Anchor v1, Anchor v2, Quasar, the harness, matrix entries for
the other frameworks, docs, the `examples/Treasury` cut and its four security
fixes. Things to check on the first CI run: `#[defined_type]` enum derives for
heap (`Copy, PartialEq, Eq`), `FixedVec::iter().filter(..)` closure types, and
the `#[max_len(5)]` literal.

The user approved the spec. Next: the 5 Naclac variants (bytemuck keeps
`FixedVec`; borsh and wincode need `Vec`, plain enum and `bool` — first check how
Naclac heap layouts size an account with a `Vec` and what `max_len`-style
attribute they need), Anchor v1 (new), Anchor v2 and Quasar (start from the
user's local ports, adapted to upstream APIs), the harness, `bench.yml`
matrix entries (treasury, arch v3), docs, `examples/Treasury` cut.

## Why the Anchor v2 escrow `take` costs about twice its `make`

Finding (read from source; not profiled, so the split is estimated):

- It is not `take` itself. Against Naclac (pinocchio, bytemuck) the Anchor v2
  extra is `make` +5,076, `cancel` +8,617, `take` +13,131, which tracks the
  number of token CPIs (1, 2, 3): about 4,300-4,500 CU extra per CPI.
  Adding one unsigned transfer (`take` minus `cancel`) costs 1,453 CU in
  Naclac, 1,418 in Quasar and 5,967 in Anchor v2.
- Cause, in `anchor-spl` and `lang-v2` of `otter-sec/anchor` at
  `release-bump/2.0.0-rc.4`, per token CPI:
  - `TokenCpiExt::transfer_checked` builds the instruction with
    `spl_token_2022::instruction::transfer_checked`, which allocates a
    `Vec<AccountMeta>` and a `Vec<u8>` (`TokenInstruction::pack`) and checks
    the program id.
  - `CpiContext::invoke_ix` collects the handles into capacity vectors and
    builds the optional-sentinel flags.
  - `resolve_instruction_account_bindings` (`lang-v2/src/program.rs`) allocates
    a `(accounts + 1) x (handles + 1)` table with `vec![false; rows * cols]`
    and fills it with a nested loop that compares 32-byte addresses per cell. It
    runs twice per CPI: in `validate_instruction_accounts` and in
    `required_cpi_account_count`.
  - Naclac and Quasar build a fixed-size call on the stack with no allocation.
- Anchor's own v2 bench programs bypass this path: their Treasury, Multisig and
  Vault ports call `pinocchio_system::instructions::Transfer { .. }.invoke()`
  directly.
- Anchor v1's per-CPI extra over Naclac (solana runtime) is smaller, about
  2,000-2,700 CU, so the v2 ergonomic token CPI is slower than v1's.
- Not proven: the exact CU of each part. To prove it, build a diagnostic copy
  of the v2 escrow that calls `pinocchio_token` directly and compare. That copy
  would not go into the results (the bench measures idiomatic Anchor).

## Anchor build settings (decided with the user)

Rule from the user: benchmark what a normal user gets, with Anchor's defaults.
Anchor's own template (`cli/src/template.rs`) writes a plain `anchor-lang`
dependency, so default features apply (v2: `guardrails` on). The first Counter
run also set `default-features = false` on Anchor v2, copied from Anchor's own
bench; that is removed. The one deliberate change from the template is
`no-log-ix-name` on by default in the Anchor bench programs, so the
instruction name is not logged (a user can switch it off in one line, and
Naclac and Quasar log nothing outside events). The Anchor v2 `pinocchio`
dependency was also dropped; the template has none.

STALE until the Bench workflow is rerun on the new commit: the Anchor v2
column in `bench/counter/RESULTS.md`, `bench/counter/results.json` and
`website/docs/benchmarks.mdx` (tables and `BenchChart` data), because the
guardrails are now on. Anchor v1 should be unchanged (it only ever had
`no-log-ix-name`). After the rerun: update all three, and drop "`guardrails`
off" from the Anchor v2 row of the "What each column is" table in
`RESULTS.md`. Naclac and Quasar numbers should not change.

## Escrow: status

`bench/escrow/SPEC.md` is written and approved by the user. All 8 programs
(`bench/escrow/{naclac,anchor-v1,anchor-v2,quasar}`) and the harness
(`bench/escrow/harness`) are written but NOT yet compiled or run. `bench.yml`
now builds and measures both Counter and Escrow (`program` matrix dimension).
Expect compile errors on the first CI run: the Anchor v2 token API
(`TokenCpiExt`, `token::mint` constraints with `token` imported by name,
`address = escrow_state.mint_a @ Err` on the mint fields), Quasar
`has_one(..) @ Err` ordering with `close(dest = ..)`, and Naclac `seeds` with a
literal prefix plus `id: u64`. Anchor v2's `#[instruction(id)]` argument used
only in seeds may produce an `unused_variables` warning from the generated
code; it must be reported, not allowed.

Confirmed facts (read from source):

- Naclac rejects an account that repeats an earlier declared account unless the
  field is `dup` (`core/src/cursor.rs` `DuplicateSlots::check`,
  `ConstraintDuplicateAccount` / `ConstraintDuplicateMutableAccount`; both
  runtimes use `UNIQUE_MASK`). So `make` with `mint_a == mint_b` and `take`
  with `taker == maker` fail while parsing; the Naclac escrow needs no
  explicit check.
- Quasar's fast path compares the 4-byte account header to one that requires
  the non-duplicate marker `0xFF`; `parse_account_dup` only accepts a duplicate
  for an explicit `dup` field. Its example still has an explicit
  `mint_a != mint_b` check, which looks redundant. Not yet proven: the harness
  must show Quasar rejects both duplicate cases without the explicit check.
- Anchor v1 checks duplicates only among mutable fields of types that write
  back on exit (`lang/syn/.../try_accounts.rs`), so it needs explicit checks.
- Anchor v2 (`lang-v2/src/cursor.rs` `next`, `accounts/slab.rs`): a repeated
  account resolves to the earlier view with no error; only a second borrow of
  an exclusively borrowed `Account<T>` fails (`AccountBorrowFailed`). Two
  read-only `Account<Mint>` or a `Signer` plus an `UncheckedAccount` are
  accepted, so v2 needs explicit checks too.
- Quasar `escrow-state` is the matching Quasar example (the `escrow` example
  is a different, ATA-creating design). Its `make` account order differs from
  Naclac's; `take` and `cancel` match. Its error enum has an extra unused
  `Unauthorized` and `ZeroAmount` is 6002, so the bench copy drops
  `Unauthorized`.
- Anchor v1 needs `anchor-spl =1.2.2`; Anchor v2 has `anchor-spl` in
  `spl-v2/` (same package name, so rename the dependency keys).

Next: user reviews SPEC, then write the 8 programs, extend the harness (raw SPL
mint and token account bytes, balances, closes), generalise `bench.yml` to a
program dimension, then `examples/escrow` cut and docs.

## Next step (older notes below; item 3 and 4 are the open ones)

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
