# naclac vs Quasar: macro and lang comparison (no token)

Running record of the comparison work. Update as state changes.

## Goal

Find where naclac wins and where Quasar wins on the macros and `lang`
(performance, binary size, security, developer experience), one feature at a
time, token left out. Naclac side is pinocchio + bytemuck (its cheapest
configuration). Quasar side is `quasar-master` first, then
`quasar-0.2.0-release` later if wanted.

Rules agreed with the user:

- Each feature is one small instruction written once per framework with the
  same accounts, the same instruction data, the same seeds and the same end
  state. No story, no approximation.
- Where a framework has no equivalent, the row is reported as "no
  equivalent" and is not compared.
- Every place Quasar is better (performance, security, developer experience)
  is reported to the user and discussed before anything in naclac changes.
- Nothing is built or run locally (CLAUDE.md). The Quasar `.so` is built by the
  user in WSL; the comparison test reads it from an environment variable, as
  `examples/escrow/programs/escrow/tests/quasar_compare.rs` does.

## Existing groundwork (read, not changed)

- `examples/escrow/programs/escrow/tests/quasar_compare.rs`: escrow vs Quasar
  `escrow-state`, env vars `QUASAR_ESCROW_SO` / `QUASAR_MASTER_ESCROW_SO`,
  program loaded with `provider.add_program`, Quasar instructions hand-built
  with `InstructionBuilder`.
- `examples/launchpad/launchpad/programs/{amm,token_creator}/tests/quasar_compare.rs`:
  same pattern, `QUASAR_AMM_SO`, `QUASAR_TOKEN_CREATOR_SO`, reports CU and `.so` size.
- `tests/layout-bench`: instruction counts of native fields vs Quasar's
  alignment-1 byte-array fields on SBF.
- All of these are token applications. None isolates one macro feature.

## Confirmed about Quasar master (read from source)

zeropod 0.3.5 is the pinned version (`quasar-master/Cargo.lock`).

- No `f32`/`f64` as account field, instruction argument or event field.
- No data-carrying enums in accounts: zeropod-derive rejects non-unit variants.
- Unit enums: only `repr(u8|u16|u32|u64)`, explicit discriminants required.
  `repr(i8)` is rejected.
- `#[event]` fields: integers, bool and `Address` only.
- Multi-byte discriminators are supported; all-zero multi-byte ones are rejected.
- Account field layout is alignment-1 (`PodU64` etc. are byte arrays).
- Release branch (zeropod 0.4.0) is a different, Borsh-encoded layout and
  excludes floats on purpose, so it cannot be matched 1:1 on layout.

## Quasar token-free examples (features they exercise)

- `counter`: `init` with `address = Counter::seeds()`, `has_one(authority)`,
  `set_inner`, `emit!` with `Clock::get()`.
- `vault`: `#[derive(Seeds)]`, `UncheckedAccount`, system-program transfer via
  `invoke`, manual lamport move.
- `multisig`: `CtxWithRemaining`, `Remaining<Signer, 10>`, `Sysvar<Rent>`,
  dynamic `String<32>` / `Vec<Address, 10>` account fields, `set_inner` with
  payer and rent, `as_mut(payer)` guard for a dynamic field, `invoke_signed`.

## Feature areas to compare

Candidate rows, to be confirmed one by one against both sources before the
bench program is written:

1. Account checks: signer, mut, owner, address, executable, data length,
   discriminator.
2. `init` through the system program with PDA seeds and bump.
3. `close`.
4. `realloc`.
5. `has_one` and relation checks.
6. Duplicate mutable accounts.
7. Optional accounts.
8. Remaining accounts (typed and bounded in Quasar).
9. Events: log and self-CPI.
10. Errors and error codes.
11. Custom and multi-byte discriminators.
12. Sysvar access, return data.
13. System-program CPI, signed and unsigned.
14. Types in the shared subset (no floats, data-carrying enums, `i8` enum,
    rich events).
15. Polymorphic accounts / interfaces (optional, user may drop).

## Candidate places Quasar may be better (to discuss, none verified yet)

Observed while reading the examples. Each needs verification before it is
presented as a fact.

- Developer experience: `Remaining<Signer, N>` is a typed, bounded view of
  remaining accounts.
- Developer experience: dynamic account fields (`String<N>`, `Vec<T, N>`)
  with a guard that handles the account resize.
- Developer experience: instruction logic as a method on the accounts struct.
- Performance and binary size: unknown, measured by the bench.
- Security: unknown, to be read from the generated checks.

## Verified comparisons (read from both sources)

Same on both sides, nothing to flag:

- Account header check: one `header & mask == expected` compare covers
  non-duplicate, signer, writable and executable
  (`core/src/cursor.rs` `account_header_check`; Quasar `parse_account`).
- Duplicate accounts are rejected by default; an explicit opt-out exists.
  Quasar: `#[account(dup)]` needs a `/// CHECK:` comment, may be `mut`, but
  not with `init`, `realloc`, `close` or behaviour groups. Naclac: `dup` is
  read-only and needs a `/// SAFETY:` comment; a mutable duplicate uses
  `unsafe(alias)`.
- PDA search: both call `sol_sha256` + `sol_curve_validate_point` directly.
  Naclac also has `find_program_address_const` (compile-time PDA for literal
  seeds). Whether Quasar can evaluate a PDA at compile time is not verified.
- Realloc: both refund excess lamports to the payer on shrink, fund growth
  with a system transfer, and zero-fill grown bytes (naclac per the comment in
  `derive/src/accounts/field/realloc.rs`, not yet checked in `resize`).

Naclac has it, Quasar master rejects it at compile time:

- `init` on an `Option<Account<T>>` field and `realloc` on one
  (`derive/src/accounts/resolve/rules.rs`: "init(...) cannot be used on
  Option<T> fields", "`realloc = ...` cannot be used on Option<T> fields").
  Naclac supports both plus `close` (`tests/optional-accounts`).
- Not in the bench program (no equivalent).

Realloc, fully verified:

- Both naclac runtimes zero-fill grown bytes: `solana-account-info` 3.1.1
  `AccountInfo::resize` (`sol_memset`) and pinocchio 0.11.2
  `Resize::resize_unchecked` (`write_bytes`), which also runs a borrow check
  first. Shrinking leaves old bytes past `data_len`, and any later growth
  zero-fills them. Quasar's extra zeroing on shrink is therefore redundant,
  not a naclac gap.
- Quasar rejects a new size below the account type's `Space`
  (`AccountDataTooSmall`), in both the `realloc = expr` attribute path and
  `Account<T>::realloc`. Naclac's plain `realloc = expr` path and
  `resize_with_rent` accept any size; only `realloc::any_of` is bounded by
  the type size. **Open point to discuss.**

Differences where naclac looks better:

- `#[event_cpi]` injects the event authority and program accounts. Quasar
  requires `EventAuthority` and `Program<..>` fields declared by hand.
- `init` / `realloc` on `Option<Account<T>>` (above).

Differences where Quasar looks better (developer experience, to discuss):

- Remaining accounts: Quasar parses them lazily with a type and a bound
  (`Remaining<Signer, 10>`). Naclac gives an untyped `&[AccountType]` (but
  checks it for aliasing against declared mutable slots).
- Dynamic (compact) accounts with automatic resize on change. Naclac has no
  equivalent; the earlier decision in `docs/quasar-fixed-and-dynamic-analysis.md`
  was to build only the fixed-capacity form first.

Same on both sides, later batch:

- Handler return values become return data: naclac `-> Result<T>` through
  `NaclacReturnData`; Quasar `Result<T, ProgramError>` with a returned value.
- Custom errors: naclac `#[error_code]` is `offset` (6000) plus discriminant,
  user range 6000..10000 enforced. Quasar numbers from 0 unless a variant has
  `= N`, so the Quasar enum starts at `= 6000`. Framework error codes differ
  between the two, so tests compare failure and the custom codes only.
- Layouts of the fixed-capacity types match in shape: `FixedVec<T, N>` is a
  2-byte little-endian length then N slots, as zeropod `Vec<T, N>` (default
  prefix 2). `FixedString<N>` has a 2-byte prefix; zeropod `String<N>` defaults
  to 1, so the Quasar side uses `PodString<N, 2>`
  (`derive/src/helpers.rs` maps `PodString<N, PFX>` with an explicit prefix).
  `Opt<T>` and `PodOption<T, 1>` are both a tag byte then the value; `Bool`
  and `PodBool` are one byte. Integers are little-endian bytes in both.
- Naclac `#[account]` forces `#[repr(C, packed)]`, so both sides have no
  padding and alignment 1.
- Quasar's `fixed_capacity` mode is the one that matches `FixedVec`. It is
  declared but never exercised in Quasar's own tests (only `PodVec` /
  `PodString` have Kani proofs). A defect found there is a Quasar finding.
- Naclac zeroes freed slots on pop, remove and clear; zeropod leaves stale
  slots. Raw account bytes can differ after a shrink, so end-state checks
  compare logical contents.

Analysis of the two points the user chose to look into (no code changed):

- Realloc minimum size. `SPACE` is exact only in the bytemuck layout
  (`size_of::<Self>() + disc`, `derive/src/account/mod.rs:239`). In borsh and
  wincode it is the maximum reserved size (`mod.rs:360`, `:400`), so a plain
  "new size >= SPACE" rule would wrongly block legitimate shrinks there. A
  correct rule needs a new minimum-size constant for the heap layouts. Syntax
  unchanged; only behaviour tightens. `tests/realloc` shrinks to 50 bytes.
- Remaining accounts. Quasar's `Signer` sets `REJECT_DUPLICATES = false`, so a
  repeated signer is accepted there too; naclac rejects a trailing account
  only when it repeats a declared mutable one. The typed view adds a bound,
  a per-item check and less code, not extra duplicate protection.

## Done: realloc floor (agreed with the user)

A resize below the account type's `SPACE` now fails with `AccountDataTooSmall`.
The user's rule: the size the type needs is the floor, in every layout.

- `derive/src/accounts/field/realloc.rs`: check before `resize_with_rent`, for
  `realloc = <expr>` on an `Account<T>` (also `Box<Account<T>>`). Optional
  fields are skipped when absent, as before. One codegen serves both runtimes
  and all three layouts (`SPACE` exists in each: `derive/src/account/mod.rs`
  lines 239, 360, 400).
- `derive/src/type_classify.rs`: `account_inner_type`, with unit tests.
- `tests/realloc/variants/tests/realloc_test.rs`: new test, shared by the five
  generated modes (resizes to 1 and 8 bytes, expects code 10110, length
  unchanged).
- Not covered, by design: `realloc::any_of` (its size comes from the matched
  type), and fields that are not `Account<T>` (`AccountInfo`,
  `InterfaceAccount<T>`): no single type to take a floor from.
- Checked, no change needed: existing realloc tests (50, 500, 1000, 24 bytes,
  all above their type's `SPACE`), `pump_fees` (4073 vs 3273), the Rust and
  TypeScript clients (code 10 already mapped), IDL and generated clients (no
  realloc handling).
- Status: written, not built. Needs CI.
- Not changed: `#[component]` appears nowhere in tracked files. The copy seen
  earlier was a stale generated `tests/*/programs/` directory (gitignored).

Not verified: whether Quasar can compute a PDA at compile time, and the
exact `init_if_needed` equivalent (Quasar has `init(idempotent)`, which needs
a behaviour group or address constraint).

Design changes this forced:

- Instruction 10 (`merge_counters`) tests the default duplicate rejection, not
  an aliased mutable pair: two distinct mutable accounts succeed, the same
  account passed twice must fail in both frameworks. Neither allows an
  aliased mutable pair by default.
- `resize_note` is paid by a payer that is not the account owner, so the
  refund and funding paths are both exercised.

## Naclac program as written (examples/Treasury, pinocchio + bytemuck)

The user scaffolded it with `naclac init Treasury`. The Quasar port must
mirror this exactly. Status (2026-11-22): builds; all 18 tests in
`programs/treasury/tests/treasury_test.rs` pass; `naclac profile` works.
Repeated identical transactions need `provider.expire_blockhash()` first
(litesvm `AlreadyProcessed`); the tests do it through a `send` helper.

Naclac CU baseline (pinocchio + bytemuck, `naclac profile`, avg):
set_status 93, close_proposal 106, merge_notes 138, add_member 125,
remove_member 179, approve 244 (max 324), resize_note 1523, deposit 2358,
init_note 2136, create_treasury 2869, propose 2370 (max 3347), execute 3602.

## Quasar port (master) as written

`C:\Users\hp\Documents\quasar\quasar-master\examples\treasury` (crate
`quasar-treasury`, program id `7777...7` x44, output `quasar_treasury.so`).
Written, not built. Verified against Quasar's source before writing: `init`
writes the discriminator; `#[derive(Seeds)]` + `address =` generates
`<field>_signer(bumps)`; a `QuasarSerialize` enum is both an argument and an
account field (stored as its `u8`, also implements `ZcField`); `has_one`
works on optional accounts; `realloc = expr` needs `payer = field`; a handler
returning `Result<u64, _>` becomes return data; zeropod `Vec<T, N>` has
`try_push`, `remove`, `contains` (through the slice deref).

Byte-for-byte parity with naclac (checked by reading both layouts):

- Account sizes match: Treasury 215, Proposal 285, Note 50 bytes, one-byte
  discriminators, lists at full capacity (`fixed_capacity`).
- Instruction data matches: one-byte discriminators 1..12, little-endian
  arguments in the same order, so the naclac-generated client builders can
  drive the Quasar program by swapping the program id. Account order and
  signer/writable flags are mirrored; `execute` ends with `event_authority`
  and `program`, as naclac's `#[event_cpi]` puts them.
- Error codes: the custom errors are 6000.. in the same order. Framework
  errors (relations, signer, seeds) differ between the frameworks, so a
  comparison test asserts failure and the custom codes only.

Known, unavoidable differences (report, do not hide):

- `approve`: Quasar parses the remaining accounts (signer flag, bound of 5)
  before the handler runs; naclac checks `AlreadyExecuted` first and each
  signer inside the loop. Only differs when two conditions fail at once.
- `create_treasury`: naclac verifies the supplied bump during account load;
  Quasar finds the canonical bump during load and the handler compares it to
  the argument. Both reject a non-canonical bump before the threshold check.
- Quasar's zeropod list does not zero freed slots; naclac's does. Raw account
  bytes can differ after a removal, so end-state checks compare contents.
- Quasar's `fixed_capacity` mode is unused in its own tests, so a defect in
  it is a Quasar finding.

Build (same flags as naclac's CLI), in WSL:

    cd /mnt/c/Users/hp/Documents/quasar/quasar-master/examples/treasury
    cargo build-sbf --tools-version v1.58 --arch v3

The `.so` lands in `quasar-master/target/deploy/quasar_treasury.so`.

Build history (2026-11-22), all with `--tools-version v1.58`:

- `--arch v3`, first try: the Rust compiled; the link failed with
  `undefined symbol: abort`. I first blamed `crate-type = ["cdylib", "lib"]`
  (copied from multisig) and removed `"lib"` (the other built examples use
  `["cdylib"]`); that was kept but was NOT the cause: the same error came back.
- `--arch v2`: builds. So the failure is v3 only.
- Real cause: on a static-syscalls target (arch v3) the precompiled `core`
  calls a plain `abort` symbol on its panic paths (`core::panicking::panic_fmt`),
  and nothing defines it. On v0 to v2 the loader resolves `abort` as a
  syscall. Quasar's own examples link on v3 only because they have no panic
  path. naclac handles it by defining `abort` (`core/src/panic.rs`,
  `__naclac_abort_symbol!`, gated on `target_feature = "static-syscalls"`).
- Fix: the Quasar port defines `abort` the same way, with Quasar's own
  `abort_program()` as the body (what its panic handler runs), gated on
  `target_os = "solana"` (Quasar's workspace lint config does not list the
  `static-syscalls` target feature). Both programs then build with identical
  flags: `--tools-version v1.58 --arch v3`. Do not build Quasar at `v1.52`;
  the user builds all programs at `v1.58`, and a different compiler would
  confound size and CU.

Status: the Quasar port builds with `--tools-version v1.58 --arch v3`
(2026-11-22). The user reports sizes: quasar ~41 KB, naclac ~39 KB.

## Comparison test

`examples/Treasury/programs/treasury/tests/quasar_compare.rs`, `#[ignore]`
(needs `QUASAR_TREASURY_SO`, panics with a clear message when unset). It runs
one 17-step scenario against each program in its own litesvm provider, driving
both with the naclac-generated builders (only the program id differs), then:

- asserts both end in the same state: execute's return value, the proposal
  (before it is closed), treasury, both notes, balances, and the data length of
  each account (this is also the proof that the Quasar port matches);
- prints CU per step twice, program-only and whole transaction, with the
  cheaper side and a total; and both `.so` sizes.

Fairness controls: the admin key and the note ids are ground so the treasury,
vault, proposal 0 and note PDAs all have bump 255 under both program ids
(otherwise a longer canonical bump search, about 544 CU per extra attempt,
would measure luck). Not controllable: the event-authority bump depends on
each program id alone.

Run (WSL):

    cd /mnt/c/Users/hp/Documents/naclac-fw/examples/Treasury
    QUASAR_TREASURY_SO=/mnt/c/Users/hp/Documents/quasar/quasar-master/target/deploy/quasar_treasury.so \
      cargo test -p treasury --test quasar_compare -- --ignored --nocapture

Not yet covered: failure-path CU (rejections), and the `quasar-0.2.0-release`
branch.

### Results, run 1 (2026-11-22, v1.58, arch v3, both programs)

The state assertion passed: both programs end in identical state.
Transaction CU (the system program's cost is included; it logs no `consumed`
line, so the "program only" split was empty and the table was removed):

    step              naclac  quasar  cheaper
    create_treasury     2536    2482  quasar -54
    add_member           120     123  naclac -3
    add_member           127     134  naclac -7
    set_status            93     111  naclac -18   (x2)
    deposit             2025    1913  quasar -112
    init_note           1862    1847  quasar -15   (x2)
    propose             2216    2161  quasar -55
    approve              228     246  naclac -18
    approve              243     260  naclac -17
    execute             3269    3434  naclac -165
    close_proposal       106     113  naclac -7
    merge_notes          138     157  naclac -19
    resize_note         1523    1472  quasar -51
    add_member           134     139  naclac -5
    remove_member        186     184  quasar -2
    total              16761   16734  quasar -27 (0.16%)

Steps cheaper: naclac 10, quasar 7. Size: naclac 38,928 bytes, quasar 40,976
bytes (naclac 2,048 smaller, 5.0%).

Reading: a tie on total CU. Quasar is cheaper on steps that create an
account, transfer lamports or search a PDA (deposit -112, propose -55,
create_treasury -54, resize_note -51, init_note -15). naclac is cheaper on
plain account logic and on execute (-165).

### Investigation of the `deposit` gap (2026-11-22, read from source, not measured)

- PDA search: ruled out too early, CORRECTED later (see "Next lead" below). The
  search loops are the same, but I compared only the loops, not the generated
  code around them (Address copy, second compare, duplicate bump check), and I
  used `init_note` (a different codegen branch) as evidence about the vault.
  Treat it as an unmeasured candidate, not as excluded. `core/src/prelude.rs` `find_program_address` and
  Quasar `lang/src/pda.rs` `based_try_find_program_address` /
  `verify_canonical_program_address` are the same algorithm: build the hash
  inputs once, loop from bump 255 down, `sol_sha256` + `sol_curve_validate_point`,
  stop at the first off-curve result. With bump 255 that is exactly one hash
  and one curve check in both. Both also skip the curve check where the
  account is known to exist (naclac `find_bump_for_address` / stored bump;
  Quasar `verify_existing*`). The bench grinds keys so every PDA is bump 255
  under both program ids.
- System CPI (likely cause, Quasar is leaner): naclac `transfer_signed`
  (`core/src/system_program.rs`, pinocchio) copies both 32-byte addresses onto
  the stack, then calls `invoke_signed_pinocchio_handles`, which is pinocchio's
  generic `invoke_signed_with_bounds`: per account an address-vs-meta compare
  plus a borrow check. Quasar `system::transfer` builds a fixed-size
  `CpiCall<2, 12>` (data written in place, no address copies) and
  `invoke_inner` calls `invoke_signed_unchecked` with NO borrow checking at all
  (module doc, `lang/src/cpi/mod.rs`). naclac already has a leaner path,
  `invoke_signed_pinocchio_paired_array`, which keeps the borrow check and
  drops the address compare because the metas come from the same handles; the
  system helpers do not use it. Evidence: `resize_note` (a transfer CPI, no
  event, no PDA search) is 51 CU cheaper on Quasar.
- Log event: naclac `emit` builds an `EventFrame` (two `push`es with runtime
  `assert!`s, then `finish`); Quasar writes the discriminator and does one
  fixed-size copy. Probably small after inlining; not measured. Evidence:
  `create_treasury` (-54) and `deposit` (-112) both emit a log event.
- Safety trade-off to keep: naclac checks that no writable account is borrowed
  before every CPI; Quasar does not. The check itself is a few instructions;
  the overhead is the address copies and compares around it.

### Change 1 (system program CPI), written 2026-11-22, not yet built or measured

Approved by the user ("do the system aspect first"; then re-run; events only if
CU drops).

- Reading showed only `transfer` / `transfer_signed` use the generic path. The
  whole `create_account*` family (`create_account_checked_raw`,
  `create_account_unchecked_raw`, the `*_for_init` entry points) already does
  its own cheap `is_borrowed()` checks and `invoke_signed_unchecked`, with no
  address copies or compares, so it was left alone. (`init_note` differs by
  only 15 CU, consistent with that.)
- `core/src/cpi.rs`: new `invoke_signed_pinocchio_paired_array_builtin`
  (program id by address, for a built-in program with no account of its own);
  `invoke_signed_pinocchio_paired_array` now delegates to it, unchanged
  behaviour.
- `core/src/system_program.rs` (pinocchio): `transfer_signed` builds the
  handles first, takes the instruction accounts' addresses from them (no
  32-byte copies) and calls the paired builtin path. The borrow rule is the
  same: for a writable account `is_borrowed()` and `check_borrow_mut()` both
  fail exactly when `borrow_state != NOT_BORROWED`, with
  `AccountBorrowFailed`. What is dropped is the address-vs-meta compare, which
  only pairs a view with its meta and holds by construction here.
- Test: `pinocchio_transfer_tests` in `system_program.rs` builds
  `RuntimeAccount`s on the host and checks a transfer from or to a borrowed
  account (states 0, 2, 254) is rejected before it is sent, so the check the
  change touches is covered. Runs in the existing `cargo test -p naclac-core`
  matrix (pinocchio combinations only).
- Solana backend: no change. `transfer_signed` there already uses
  `invoke_signed_builtin_slice`, the paired path.
- Checked, not changed: the `metadata` crate also uses the generic
  `invoke_signed_pinocchio_handles` (not the system program; out of scope).

Measured (2026-11-22, run 2): `deposit` 2025 -> 1981, `resize_note` 1523 ->
1478, `execute` 3269 -> 3224: each step has exactly one system transfer and
each dropped about 45 CU (total 16761 -> 16627, naclac now 107 CU below
quasar's 16734, 0.64%). The hypothesis is confirmed: about 45 CU per transfer.
Binary: naclac 38,928 -> 39,064 bytes (+136, the paired path is inlined);
quasar 40,976; naclac still 1,912 bytes smaller. Remaining steps where quasar
is cheaper: create_treasury -54, deposit -68, propose -55, init_note -15 (x2),
resize_note -6, remove_member -2. `propose` and `init_note` have no event, so
events cannot explain those.

### Experiment (events), 2026-11-22: RESULT, AND RESTORED

Result: events are NOT a gap. Removing the `emit!` dropped each side by almost
the same amount: deposit naclac 1981 -> 1721 (260 CU), quasar 1913 -> 1654
(259 CU); create_treasury naclac 2536 -> 2282 (254 CU), quasar 2482 -> 2230
(252 CU). A log event costs about 255 CU on both sides, nearly all of it the
`sol_log_data` syscall; the framework paths differ by 1-2 CU. No change to
`emit!` is warranted. The gaps did not move: create_treasury -52, deposit -67,
propose -55 (naclac total 16113, quasar 16223 without the two events).
CORRECTION: the `emit!` calls were NOT restored when this was first written
(only the `use` lines were; the compiler's unused-import warnings in run 4
exposed it). The four `emit!` calls were put back later on 2026-11-22, after
experiment 3. Runs 3 and 4 are therefore event-free on both sides.

(History) To measure the log-event cost without guessing, the `emit!` was removed from
the two steps that have one, in BOTH programs. Rebuild both and re-run
`quasar_compare`; for each of `deposit` and `create_treasury`, the event cost
of a side is (baseline - new) and the event overhead difference is the
difference between the two sides. Baselines (run 2): deposit naclac 1981 /
quasar 1913; create_treasury naclac 2536 / quasar 2482.

What was removed, and restored (the client tests `treasury_test.rs` assert
the events):

- naclac `examples/Treasury/programs/treasury/src/instructions/deposit.rs`:
  re-add `events::Deposited` to the `crate::{..}` imports and, before the final
  `Ok(())`: `emit!(Deposited { depositor: ctx.accounts.depositor.address(), amount, });`
- naclac `.../create_treasury.rs`: re-add `events::TreasuryCreated` to the
  imports and, before `Ok(())`: `emit!(TreasuryCreated { admin: ctx.accounts.admin.address(), threshold, });`
- quasar `quasar-master/examples/treasury/src/instructions/deposit.rs`: re-add
  `events::Deposited` to the imports and, before `Ok(())`:
  `emit!(Deposited { depositor: *self.depositor.address(), amount, });`
- quasar `.../create_treasury.rs`: re-add `events::TreasuryCreated` to the
  imports and, before `Ok(())`: `emit!(TreasuryCreated { admin: *self.admin.address(), threshold, });`

### How naclac verifies a PDA, by case (read from `derive/src/accounts/field/checks/pda.rs`, 2026-11-22)

Confirmed by test for the AccountInfo case: `create_treasury_rejects_a_vault_bump_that_is_not_the_canonical_one`
passes (a valid but non-canonical bump with its own address is rejected).

- All seeds literal: the PDA and bump are computed at compile time; at run time
  only a compare (`precomputed_creation`).
- `init`, runtime seeds: bare `bump` only; `find_program_address` (sha256 +
  `sol_curve_validate_point`, from 255 down) then compare. `init` with
  `bump = <expr>` is a compile error ("`init` takes a bare `bump`, not
  `bump = <expr>`"); the code comment gives the reason: a client-supplied bump
  cannot be trusted at creation, only a canonical search is. This also applies
  to `init_if_needed` and `init_unchecked` (`init_config` is set for all three).
- Existing `Account<T>` / `InterfaceAccount<T>` (owner-validated):
  - `bump = <expr>` (client argument or a state field): `derive_program_address`
    (one sha256, no curve check) then compare with the account's address.
  - bare `bump` with a stored bump (`#[seeds(.., bump = field)]`):
    `stored_bump()` then `derive_program_address` then compare.
  - bare `bump` or seeds only, no stored bump: `find_bump_for_address`: for
    bump 255 downward, one sha256 per candidate compared with the account's
    address, no curve check. Sound only because an existing account owned by
    another program than the System Program can only have been created by that
    program at a valid off-curve PDA.
- Existing `AccountInfo` (not owner-validated): bare `bump` or seeds only is a
  compile error. `bump = <expr>` runs `find_program_address` (full) and
  requires the canonical bump to equal the supplied one, then compares the
  address: the supplied bump is an assertion, not a shortcut.
- Quasar equivalents: init and unchecked accounts: `verify` ->
  `verify_canonical_program_address` (hash + curve + `keys_eq`);
  owner-validated with a stored bump: `verify_existing_from_account` ->
  `verify_program_address` (hash + compare); owner-validated without one:
  `verify_existing` -> `find_bump_for_address` (hash + compare). naclac's
  `find_bump_for_address` is the counterpart of Quasar's `find_bump_for_address`,
  NOT of `verify_canonical_program_address`; the counterpart of the latter is
  naclac's `find_program_address` plus the address compare.

Found while checking (not changed):

- Diagnostic inconsistency: `dynamic_creation` says an `init` under runtime
  seeds "needs `bump` (canonical search) or `bump = <value>`", but `pda_checks`
  rejects `init` with `bump = <value>` first.
- `examples/vault/programs/vault/src/instructions/deposit.rs` uses
  `init_if_needed` with `bump = user_bump`, which the current code rejects; the
  example looks stale (CI builds only `examples/types-lab`).
- Design point for the vault: its bump is proven canonical at `create_treasury`
  and stored in an owner-validated account, but the framework cannot know that,
  so every deposit and execute pays hash + curve check. A hand-written
  `derive_program_address(seeds, treasury.vault_bump, program_id)` compare
  would cost one hash, and is sound only if the program writes `vault_bump`
  after the canonical check. Quasar pays the full check for an unchecked
  account as well, so today the two are equal here.

### Experiment 3 (2026-11-22): `#[inline]` on `find_program_address` (one line)

Agreed with the user. `core/src/prelude.rs`: `#[inline]` added to
`find_program_address` (Quasar's `based_try_find_program_address` has it). Idea:
if the compiler sees the returned `Address` is only compared, it can drop the
32-byte copy. Only two callers exist, both in generated PDA code
(`pda.rs`: the `init` search and the `AccountInfo` explicit-bump branch).
Success is a drop in deposit, create_treasury, propose, init_note without a
large size increase; if the gain is negligible, revert it and do not add more.
Baselines as first written (WRONG, the emit! calls were missing; the correct
event-free baseline is run 3, in the result below): deposit 1981 /
1913, create_treasury 2536 / 2482, propose 2216 / 2161, init_note 1862 / 1847;
naclac binary 39,064 bytes, quasar 40,976 bytes. NOTE: the `.so` files from
the events experiment were built WITHOUT the events; rebuild BOTH programs
before measuring.

Result (run 4, event-free on both sides; baseline = run 3):

    step              before (run 3)     after (run 4)   quasar
    deposit               1721               1696         1654   (gap 67 -> 42)
    create_treasury       2282               2282         2230   (unchanged)
    propose               2216               2216         2161   (unchanged)
    init_note             1862               1862         1847   (unchanged)
    execute               3224               3224         3434   (unchanged)
    binary (bytes)       38,752             39,088       40,688

Only `deposit` improved (-25 CU, -1.5%), at +336 bytes (+0.9%). `execute` has
the same vault field and did not move; `#[inline]` is only a hint, so LLVM
inlined the call in `deposit` and apparently not in the larger functions. The
25 CU shows the returned-Address copy and compare are real overhead, but the
hint captures it at one call site only. Decision pending with the user: revert
the line, or replace it with a structural fix (one shared loop; the generated
code compares in place and takes only the bump). The line is still in
`core/src/prelude.rs`, uncommitted.

Two options, two different changes (do not mix them up):

- A. Same full check, fewer copies and compares (this experiment, then
  possibly one shared loop with two thin wrappers). Expected saving: tens of CU.
- B. Trust a stored bump (opt-in), about 100 CU per call (the curve check) and
  no loop when the bump is below 255, but it moves a trust assumption to the
  program author. Needs a design first.

### Next lead: canonical PDA verification (read from source, not measured)

Remaining steps where quasar is cheaper all involve one or two PDA checks or an
init: deposit -67 (one vault check, no init), create_treasury -52, propose -55,
init_note -15. Quasar's `AddressVerify::verify` for a seed set calls
`verify_canonical_program_address` (`lang/src/pda.rs`): find the bump, then
`keys_eq` in place, return the bump. naclac's path for an `AccountInfo` PDA
(`derive/src/accounts/field/checks/pda.rs`, `dynamic_creation`, explicit-bump
branch) does more around the same hash and curve checks:

- `find_program_address` is a plain (non-inline) function returning
  `Result<(Address, u8)>`, so the 32-byte hash is copied into an `Address` and
  returned, then compared with the account's address in the generated code;
- `.map_err(..)?` on the result;
- a second comparison, `bump_verification`, re-reads the bump expression
  (`treasury.vault_bump`) and compares it with the value just read;
- the init path (`use_manual_search`) has the same copy and compare.

Proposed experiment: add a naclac `verify_canonical_program_address` that
compares in place and returns the bump (as Quasar's does), use it for the
`AccountInfo` explicit-bump check and the init search, on both runtimes, then
re-measure deposit, create_treasury, propose and init_note.

Hypotheses, NOT verified (to discuss with the user before any change):

- PDA search or system CPI: `deposit` differs by 112 CU although it does one
  canonical search and one transfer CPI. naclac's `find_program_address`
  copies the seeds into a scratch array (`build_pda_hash_inputs`); Quasar
  passes the seed slices to the syscall directly (its source comment). Needs
  an instruction count of both paths.
- `set_status` and `approve` cost Quasar about 18 CU more: its enum
  `from_zc`/`to_zc` matches and `Remaining` parsing are candidates.
- `execute`: naclac -165; the self-CPI event and the signed transfer are the
  candidates.

Discriminators are 1 byte everywhere: instructions 1 to 12, accounts 1 to 3,
events 1 to 3 (naclac's reserved event-CPI tag is 0x22, no clash).

Accounts, all `#[repr(C, packed)]`:

- `Treasury` (disc 1), seeds `[b"treasury", admin]`, stored bump: admin
  `Address`, bump `u8`, vault_bump `u8`, threshold `u8`, status
  `ZcEnum<Status>` (`Active`, `Paused`, repr u8), next_id `u64`,
  total_deposited `u64`, members `FixedVec<Address, 5>`.
- `Proposal` (disc 2), seeds `[b"proposal", treasury, id: u64]`, stored bump:
  treasury, id, proposer, recipient `Address`/`u64`, amount `u64`, deadline
  `i64`, executed `Bool`, bump `u8`, approvals `FixedVec<Address, 5>`.
- `Note` (disc 3), seeds `[b"note", authority, id: u64]`, stored bump:
  authority `Address`, id `u64`, count `u64`, bump `u8`.
- Vault: system-owned PDA `[b"vault", treasury]`, no data, no stored bump
  (kept in `Treasury.vault_bump`).

Instructions (arguments after the accounts; every check in the order written):

1. `create_treasury(vault_bump: u8, threshold: u8)`: `init` treasury; the
   vault PDA is verified with the caller's `vault_bump` (naclac proves it is
   the canonical bump with a full search, because `AccountInfo` is not
   owner-validated); error `InvalidThreshold` unless 1..=5; sets fields,
   `vault_bump` stored, status Active; event `TreasuryCreated` (log). The
   Quasar port takes the same two arguments and must reject a `vault_bump`
   that is not the canonical bump.
2. `add_member(member)`: admin relation; `AlreadyMember`, then `MembersFull`.
3. `remove_member(member)`: admin relation; `NotAMember`, then
   `BelowThreshold` (needs members.len() > threshold).
4. `set_status(status)`: admin relation; `SameStatus`.
5. `deposit(amount)`: `ZeroAmount`, then `Paused`; system transfer
   depositor to vault (vault checked with the stored bump); total_deposited
   checked add; event `Deposited` (log).
6. `propose(id, recipient, amount, deadline)`: proposal `init`; checks in
   order `Paused`, `NotAMember`, `InvalidProposalId` (id == next_id),
   `ZeroAmount`, `DeadlinePassed` (deadline > now); next_id = id + 1; optional
   `note` (mut): if present it must belong to the proposer
   (`NotNoteAuthority`, a hand check) and its count is bumped.
7. `approve()`: proposal bound to treasury by relation; `AlreadyExecuted`;
   each remaining account must be a signer (`MissingRequiredSignature`), a
   member (`NotAMember`), not already approved (`AlreadyApproved`), and fit
   the 5-slot list.
8. `execute() -> u64`: relations proposal.treasury and proposal.recipient;
   `Paused`, `AlreadyExecuted`, `NotEnoughApprovals`, `DeadlinePassed`
   (now <= deadline), `InsufficientFunds` (total_deposited checked sub);
   executed = true; vault signs a system transfer to the recipient; event
   `ProposalExecuted` through self-CPI; returns the vault's lamports as
   return data.
9. `close_proposal()`: proposer relation, `close = proposer`; `NotExecuted`.
10. `init_note(id)`: `init` note.
11. `resize_note(new_space)`: authority relation, `realloc` paid by the
    authority (naclac applies the new `SPACE` floor).
12. `merge_notes(amount)`: two mutable `Note`s, authority relation on each;
    `InsufficientCount`, then checked add. The same note twice is rejected by
    duplicate-mutable protection.

Errors, numbered from 6000 in this order: InvalidThreshold, MembersFull,
AlreadyMember, NotAMember, BelowThreshold, Paused, SameStatus, ZeroAmount,
Overflow, InvalidProposalId, DeadlinePassed, AlreadyApproved, AlreadyExecuted,
NotExecuted, NotEnoughApprovals, InsufficientFunds, NotNoteAuthority,
InsufficientCount.

Choices made while writing it:

- Admin and owner checks use a relation compare (a 32-byte equality) instead
  of deriving the PDA again, per the rule against duplicated checks. PDA
  derivation stays where it is needed: `init`, and the vault with its stored
  bump.
- No strings in the bench program (the `PodString<N, 2>` layout match and
  Quasar's `fixed_capacity` mode are still unverified in practice).
- First `naclac build` failed on `create_treasury`: a bare `bump` on an
  existing `AccountInfo` PDA field is refused by design
  (`derive/src/accounts/field/checks/pda.rs`, `HASH_ONLY_INELIGIBLE_MSG`).
  Only `Account<T>` and `InterfaceAccount<T>` are owner-validated. Fixed by
  taking the bump as an instruction argument. In `deposit` and `execute` the
  vault uses `bump = treasury.vault_bump`, so naclac runs a full canonical
  search each call; Quasar does the same for an unchecked account
  (`AddressVerify::verify`).
- Vault deposits and payouts must keep the vault at or above the rent
  minimum for a zero-data account (890,880 lamports) or the transfer fails.

Found while writing it, then fixed (agreed with the user):

- A relation constraint (`field = target`) on an `Option<Account<T>>` field
  could not compile: `derive/src/accounts/field/checks/relational.rs` emitted
  `__me.<field>.<relation_field>` with no optional handling and no
  diagnostic. Not a silent skip; a missing feature with an unreadable error.
  Quasar master supports `has_one` on optional accounts and runs it only when
  the account is present (`wrap_optional` in `derive/src/accounts/emit/parse.rs`).
- Fix: on an optional field a relation, and an `owner = other_field`
  relation, run only when the account is present, as every other constraint
  already does (`field_loaders.rs`: an absent slot runs no constraint). A
  relation or owner whose TARGET is optional is a compile error, since an
  absent target has no address. Two new messages, covered by unit tests in
  `relational.rs` and by two lines in `tests/compile-fail/exemptions.txt`.
- Runtime tests: `Owned` account, `init_owned` and `touch_owned` added to both
  `tests/optional-accounts/variants` families (`full`, `nobox`), so every
  generated runtime and layout runs them: present and matching, present and
  a stranger (code 10121), absent with a stranger (no-op).
- Status: written, not built. Needs CI.
- The bench's `propose` still checks the note's authority by hand. Once the
  fix passes CI it can become `authority = proposer` on the optional `note`
  (the Quasar port would then use `has_one(authority)`).
- `*.md` is gitignored in this repo, so this file is local only.

## Program design (proposed, not yet agreed in detail)

One program per framework, a shared treasury with proposals, so the features
depend on one another the way they do in a real contract. Token is left out;
the vault holds lamports.

Accounts:

- `Treasury`, PDA `[b"treasury", admin]`: bump, admin, threshold, members
  (fixed-capacity vec of addresses), name (fixed-capacity string), status
  (unit enum, `repr(u8)`), next proposal id, a counter.
- `Proposal`, PDA `[b"proposal", treasury, id]`: bump, treasury, proposer,
  recipient, amount, deadline, approvals (fixed-capacity vec of addresses),
  executed flag.
- Vault, system-owned PDA `[b"vault", treasury]`, holds the lamports.

Instructions and the features each one exercises together:

1. `create_treasury`: `init` through the system program, seeds and bump,
   multi-byte discriminator, event.
2. `add_member` / `remove_member`: `has_one(admin)`, signer, mut, fixed-capacity
   vec, custom errors.
3. `set_status`: unit enum, admin check, error when already in that state.
4. `deposit`: unsigned system-program CPI into the vault, event.
5. `propose`: `init` of a PDA whose seed is a counter on another account,
   optional delegate account, member check, Clock sysvar for the deadline.
6. `approve`: bounded remaining accounts as signers, relation check between
   proposal and treasury, duplicate approvals rejected.
7. `execute`: threshold and deadline checks, signed CPI out of the vault PDA,
   event through self-CPI, return data.
8. `close_proposal`: `close` with rent refund to the proposer, status checks.
9. `resize_note`: `realloc` of a growing account paid by the payer.
10. `merge_counters`: two mutable accounts of the same type that may be the
    same account (duplicate-mutable handling).

Not in the program because Quasar master cannot express it: floats,
data-carrying enums, `i8` enum, events with dynamic fields.

To verify on both sides before any code is written: duplicate-mutable
handling, realloc and close, self-CPI events, optional accounts, return data,
bounded remaining accounts, and whether `FixedVec` / `FixedString` and
zeropod `Vec<T, N>` / `String<N>` store the same bytes.

## Next step

1. Done: verification of both sources; the instruction list is fixed to what
   both can express (see "Naclac program as written").
2. Done, unbuilt: the naclac program in `examples/Treasury`. Next: the user
   runs `naclac build` in WSL and pastes the errors; fix them; then write the
   Rust test from the generated client (the scaffold's counter tests were
   removed; `tests/treasury.test.ts` is still the stale counter test).
3. Port to Quasar master, then write the comparison test.

## PDA structural change (written, not yet built or measured)
- core/src/prelude.rs: shared `search_canonical`; `find_program_address` unchanged in behaviour; new `verify_canonical_address(seeds, program_id, expected) -> Option<u8>`.
- derive pda.rs: init bare-bump search and the non-owner-validated explicit-bump branch call `verify_canonical_address`; both set skip_address_check (init Metadata branch now honors it); tautological dynamic explicit `bump_verification` dropped.
- Tests: derive unit tests updated/added; pda-seeds `dynamic_seeds_init_bare_bump_rejects_an_address_that_is_not_the_canonical_pda` (expects 10206). `find_program_address` still called directly by tests/token create_mint2022_* programs.
- Next: CI green, then rebuild BOTH bench programs (events are back: deposit/create_treasury baselines +~255) and re-measure deposit, create_treasury, propose, init_note, execute.

## Failure-path findings (2026-11-22, quasar_compare `treasury_failure_paths_*`)
- Wrong-address failures (naclac vs quasar CU): create_treasury 451/463, deposit 496/485, init_note 448/474 (naclac fine); propose, note absent 678/558.
- Instruction args: 3 extra args on init_note cost +32 CU on naclac (448 -> 480, throwaway copy ~/naclac-exp). Handler args are decoded one by one (bounds check + naclac_try_from_bytes each) before load_and_validate, and `#[instruction(id)]` args again inside it; quasar casts one packed struct after one length check.
- Absent `#[account(mut)]` Option account: fast walk fails (placeholder = program account, not writable) -> cold `finish_walk_slow`. naclac propose wrong-address: note present 548 vs absent 678 (+130 CU). Success path passes Some(note) so it does not pay this.
- quasar "note present" row not comparable: quasar fails earlier (IllegalOwner, 161 CU) because it validates the note account before the proposal PDA.
- Open: success-path propose gap 61 (args ~20-30 plausible, rest unexplained); duplicate-account rejection cost differs (quasar 78, naclac 332 for same dup input, different errors).
- Possible fix to propose to the user: optional-aware fast path in AccountCursor (accept the program-id sentinel inline before falling to the cold walk); pinocchio only, check solana runtime separately.

## Stopped here (2026-11-25)
- In-program CU logging split (naclac / quasar, extra for naclac): deposit gap 43 = pre-handler +27, transfer CPI +15, handler +3, post -2. propose without note gap 65 = pre-handler +50, checks +10, writes +7, post -2; present Option<Account<Note>> adds ~48 more (36 pre-handler).
- Decision: stop CU work. Open ideas, not started: one bounds check for all handler args and no double decode of `#[instruction]` args (~10 CU per arg measured); Account<T> load cost not separable without instrumenting the framework.
- Throwaway copies (~/naclac-exp, quasar examples/treasury_exp and its Cargo.lock entry) deleted.
- Uncommitted in naclac-fw: system transfer fix, verify_canonical_address + pda.rs, optional-aware fast path (cursor.rs, pinocchio.rs), failure-path tests in quasar_compare.rs, pda-seeds rejection test. Needs a full untagged CI run.

## Argument length-check experiment (2026-11-25) - reverted
- Tried one up-front length check for the leading fixed-width handler args (NaclacArgs::naclac_fixed_len + fixed_args_prefix_len, shared check in handler args.rs and accounts ix_args.rs).
- Result vs baseline: total 16540 -> 16596, propose 2228 -> 2274, create_treasury 2502 -> 2513, .so 38080 -> 38448 (+368). Wrong-address failure rows were flat (propose 569 -> 568), so the decode itself did not get cheaper; the rest looks like inlining shifts.
- Reverted core/derive by hand. Kept tests in tests/pda-seeds (truncated args at every length, invalid Bool byte) because they cover existing behavior in all three variants.
- Quasar's struct-cast decode is not reproducible by a length-check-only change; a full ZC-struct reader would be a larger design change, not pursued.

## AccountInfo bump semantics + init diagnostic (2026-11-25, written, not built)
- Decided with the user: existing `AccountInfo`/`AccountView` PDA: bare `bump` = canonical search (`verify_canonical_address`, same as init); `bump = <any expr>` = `derive_program_address` + compare for every field type (trusted; the field's SAFETY note carries the claim); no `bump` at all stays a compile error. init still takes only a bare `bump`.
- Behavior change: `bump = <expr>` on AccountInfo no longer runs the canonical search. Existing examples that pass a client-supplied bump to an AccountInfo PDA (pump-fun examples, launchpad token_creator) now trust it; not reviewed or changed.
- init error text now: "needs `bump` (canonical search)"; error branch defines placeholder `expected_bump` and skips the address compare (17 and 188 snapshots now one error each, hand-written, CI to confirm).
- Treasury: create_treasury uses bare `bump` on the vault and rejects a mismatching `vault_bump` argument with ConstraintSeeds (field idx 2); deposit and execute keep `bump = treasury.vault_bump`, now one hash instead of the canonical search. Re-measure deposit, execute, create_treasury.
- Tests added: accounts-constraints (zc + heap) non-canonical explicit bump accepted; treasury vault_bump argument mismatch; derive unit tests; compile-fail pass fixture account_info_bare_bump.

## 2026-11-27 Quasar 0.2.0-release port (examples/treasury under quasar-0.2.0-release)
Port written by subagent, builds, harness unchanged. DEVIATIONS.md in the port dir lists the differences (u16 list counts, hand-written resize_note, hand-built self-CPI event + 13th handler emit_event, Remaining<Signer> without 5 cap).
Result vs naclac (same run): total 16,167 vs 18,493 CU (naclac -2,326), steps cheaper naclac 17 / quasar 0, binary 38,408 vs 45,768 bytes (naclac -7,360).
Master quasar for reference: 16,734 CU, 40,976 bytes. 0.2.0 port is +1,759 CU and +4,792 bytes over master.
Steps unaffected by port deviations (add_member, set_status, deposit, init_note, close_proposal, merge_notes, remove_member): naclac cheaper by 39-237 each.
Steps inflated by port deviations: resize_note (hand-written), execute (hand-built event CPI), approve (Remaining<Signer>).
Failure paths: propose wrong proposal with note present is not comparable (quasar fails at the note load, Custom(3002), before init); create_treasury wrong address quasar 1421 fails at the vault check.
Open: const-seed PDA + explicit bump is checked canonical (precomputed_creation) while runtime-seed explicit bump is trusted; accounts-constraints test an_explicit_bump_on_an_unchecked_account_is_not_checked_to_be_canonical fails on the const fixture; pda_seeds_test.rs:491 clippy fixed; awaiting decision, then new runtime-seed fixture in zc and heap variants.

## 2026-11-28 Anchor v2 (rc.4) port of the Treasury
Port: C:\Users\hp\Documents\anchor\release-bump2.0.0-rc.4\bench\programs\treasury\anchor-v2 (treasury_v2.so, production profile = guardrails off). rust-toolchain.toml at the anchor repo root was removed (it pinned 1.98.0 and made rustup download it). Harness quasar_compare.rs now has Framework::Anchor (ANCHOR_TREASURY_SO, program id 888..8, 8-byte-discriminator decoders, lengths normalised by 7 except the resized note), tests treasury_naclac_against_anchor and treasury_failure_paths_naclac_against_anchor.
First run (STALE .so, built before the has_one -> address = sibling.field change; 51,904 B): total 16,167 naclac vs 19,044 anchor (naclac -2,877), naclac cheaper on 17/17 steps; biggest gaps deposit +868, execute +1,117 (both CPI-heavy); binary 38,416 vs 51,904 B (-13,488).
Reference: quasar master 16,734 CU / 40,976 B; quasar 0.2.0 port 18,493 CU / 45,768 B.
Open: rebuild anchor .so with the has_one fix and re-measure; failure-path table not run yet; optional variant of the port using Anchor's typed system_program::transfer CpiContext instead of pinocchio_system Transfer.invoke (the port follows Anchor's own bench style).
