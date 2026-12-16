# Delegation program → naclac port: overview & status

## Goal

Port MagicBlock's on-chain delegation program (`examples/magicblock-labs/delegation-program`,
Pinocchio-based, 28 instructions) into naclac as faithfully as possible, as a stress test to
find gaps in naclac's framework layer. Not a from-scratch redesign — every account, security
check, and state transition in the source program must be accounted for before implementation
starts.

## Status

- [x] Architecture read-through (delegate/commit/finalize/undelegate flow, Pinocchio vs
      solana-program split)
- [x] naclac capability survey vs. delegation program's low-level requirements
- [x] IDL staleness check — confirmed stale, not used as a source of truth (see below)
- [x] Fast-path instruction inventory (delegate/commit/finalize/undelegate family, 15 instructions)
- [x] Slow-path instruction inventory (fee vaults / whitelist / call handlers, 13 instructions)
- [x] Consolidated accounts/state/constants/errors doc (`delegation-02-accounts-and-state.md`)
- [x] Security-checks-per-instruction docs (`delegation-03-instructions-core.md`,
      `delegation-04-instructions-admin.md`)
- [x] Cross-cutting security considerations (`delegation-05-security-considerations.md`)
- [x] naclac framework gap-closure plan (`delegation-06-naclac-gap-plan.md`)
- [x] Open questions / design decisions doc (`delegation-07-open-questions.md`)
- [x] Scope decided: full 28-instruction port (Q1), Pinocchio-only architecture (see below)
- [ ] Implementation

## Decided: Pinocchio-only, no mixed solana-program/pinocchio build

The source program compiles two coexisting instruction dispatchers in one `.so` —
`fast_process_instruction` on raw `pinocchio::AccountView` and `slow_process_instruction` on
`solana_program::AccountInfo`. **naclac cannot replicate this.** `naclac-core`'s `AccountInfo` is
defined once under `#[cfg(not(feature = "pinocchio"))]` and once under
`#[cfg(feature = "pinocchio")]` in the same module (`naclac-core/src/prelude.rs:191` and the
pinocchio-gated definition further down) — enabling both features on one crate is a
duplicate-definition compile error, not just an unusual combination. `#[component]`'s zero-copy
decision (`naclac-macros/src/component.rs:43-44`) is the same story: one global boolean per
compiled crate, not selectable per-instruction.

Consequence: the naclac port builds **everything** — fast-path and all 13 admin instructions —
under naclac's `pinocchio` feature. This is a strictly-better fit anyway (nothing the admin
instructions do is Pinocchio-incapable), with one concrete adjustment: `init_validator_fees_vault`,
`whitelist_validator_for_program`, `protocol_claim_fees`, and `close_validator_fees_vault` read the
program's BPF-Upgradeable-Loader `ProgramData` account via `solana_program`'s
bincode-deserialized `UpgradeableLoaderState` in the source (`load_program_upgrade_authority`,
used only by the slow path). Under Pinocchio there's no `bincode` — but the source already
establishes the replacement pattern in `undelegate_confined_account.rs`'s admin check, which
manually parses the raw Loader-v3 byte layout (byte 0 = variant tag, offset 12 = `Option::Some`
tag, next 32 bytes = pubkey) instead of using `bincode`. The naclac port applies that same
manual-parsing helper to all five admin-authority checks instead of the bincode path.

This resolves delegation-07's Q6 in the "wire-compatible where possible" direction by necessity —
PDA seeds, error codes, and account discriminators still target byte-for-byte parity with
upstream; only the *transport* (Pinocchio vs. solana-program) differs, and that was never
externally observable anyway (both compile to the same SBF instruction-processing ABI).

## Source of truth

`delegation-program/idl/delegation.json` is **stale — do not use it**. It documents only 3 of
the program's 28 instructions (`delegate`, `finalize`, `undelegate`). All planning here is
derived directly from reading `delegation-program/src/` and `delegation-program/dlp-api/src/`.

## naclac capability findings so far

Two friction points identified against naclac's current macro/core layer (see
[naclac-macros/src/accounts.rs](../../../../naclac-macros/src/accounts.rs),
[naclac-macros/src/instruction/security.rs](../../../../naclac-macros/src/instruction/security.rs)):

1. **On-chain runtime-program-id PDA validation** (delegate.rs needs to validate the delegated
   PDA against a caller-supplied `owner_program`, not the local program id) — **already solved**,
   no framework change needed. naclac's `#[account(seeds = [...], bump = <expr>, seeds::program =
   <expr>)]` syntax (`security.rs:384`, `parser.rs:265-274`) accepts an arbitrary runtime
   expression for the seeding program id and does the hash-and-compare optimization against it.
   Confirmed working/tested precedent: `tests/accounts-constraints/.../check_external_pda.rs`.

2. **Optional/variable-length trailing accounts** (`undelegate`'s 12 required + 0-or-1 optional
   accounts, via the source's own `require_n_accounts_with_optionals!` macro) — **real gap**,
   needs a scoped naclac-macros feature addition. naclac's `#[derive(Accounts)]` today assumes
   every field is a fixed, statically-indexed slot. See `delegation-06-naclac-gap-plan.md` (TODO)
   for the scoped feature spec once written.

3. **Mixed zero-copy/Borsh state** — not a blocker, just a modeling note: 3 of 5 delegation
   state structs (`DelegationRecord`, `CommitRecord`, `UndelegationRequest`) are `#[repr(C)]
   Pod` and map cleanly onto naclac's `#[component]` zero-copy path under the `pinocchio`
   feature. 2 (`DelegationMetadata` — has `Vec<Vec<u8>>` seeds; `ProgramConfig` — has
   `BTreeSet<Pubkey>`) are hand-written variable-length Borsh in the source, and naclac's
   `pinocchio` feature forces `#[component]`/`Accounts`-derived fields into fixed-size zero-copy
   Pod with no `Vec`/`String` fields allowed. Plan: treat those two as raw `AccountInfo` with
   manual Borsh (de)serialization, same as `dlp-api` itself does — not a naclac gap, just means
   those two accounts don't get the typed-component convenience wrapper.

## Next docs in this set

- `delegation-02-accounts-and-state.md` — every PDA, every state struct field, every constant,
  every error code, all constant seed tags.
- `delegation-03-instructions-core.md` — the 15 fast-path (Pinocchio) instructions: full account
  lists, args, security checks in order, state mutations, CPIs.
- `delegation-04-instructions-admin.md` — the 13 slow-path (solana-program) instructions: fee
  vaults, whitelist, call handlers.
- `delegation-05-security-considerations.md` — cross-cutting invariants and attack surface notes
  (e.g. call_handler's unrestricted CPI relay, lamport-accounting overflow/underflow behavior,
  signer/doc-comment mismatches found during inventory).
- `delegation-06-naclac-gap-plan.md` — scoped spec for the optional-accounts naclac-macros
  feature, to be built and tested before `undelegate`/`undelegate_confined_account` are ported.
- `delegation-07-open-questions.md` — decisions to make with the user before implementation
  starts.
