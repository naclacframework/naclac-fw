# naclac framework gap: optional accounts — RESOLVED

**Decision (2026-08-08): naclac's existing sentinel-based `Option<T>` account fields are what
`undelegate`'s optional `undelegation_request_account` will use.** This supersedes the
trailing-omission design originally proposed below in favor of the mechanism already implemented
in `naclac-macros/src/accounts.rs` (see `naclac-macros/docs/optional-accounts-plan.md`) — a
general framework feature, not something built specifically for this port.

Rationale: the sentinel scheme (optional field always occupies its declared slot; absence =
caller passes the program's own address in that slot, checked via `ToAddress::address(info) ==
*program_id`) is Anchor's own shipped, audited convention, not a novel mechanism — and it needed
zero changes to naclac's existing fixed-slot bounds-check model. The tradeoff, accepted
explicitly: the naclac port's `undelegate` always expects exactly 13 account slots (sentinel-filled
when there's no request), which does **not** match the real MagicBlock program's actual
12-or-13-account transaction shape (`dlp-api`'s instruction builder conditionally `.push()`es the
13th account rather than sentinel-filling it — see the trailing-omission analysis below, kept for
the record). This means the naclac port cannot accept transactions built by real MagicBlock
tooling unmodified, or vice versa — acceptable since this port's purpose is stress-testing
naclac's own framework, not shipping a wire-compatible fork.

Practical consequence for the `undelegate` field: `undelegation_request_account:
Option<Account<UndelegationRequest>>` (or `Option<AccountInfo>` if kept as a manual-load type),
no `naclac-macros`/`naclac-idl`/`naclac-client-gen` changes needed — the feature already exists.

---

## Original proposal (superseded, kept for context on what was considered and why it was dropped)

Scoped spec for the one real naclac-macros feature gap identified — to be built and tested
*before* porting `undelegate` (the only fast-path instruction that structurally needs it). This
doc is a proposal to confirm with the user before implementation starts (see
`delegation-07-open-questions.md` for the specific decisions needed).

## What the source actually needs (narrower than it first looked)

Re-checking both agents' inventories, there are two superficially similar but structurally
different "extra accounts" patterns in the source — only one of them is a real naclac gap:

1. **`undelegate`'s 0-or-1 trailing `undelegation_request_account`** (`require_n_accounts_with_optionals!(accounts, 12)`)
   — a genuinely optional *structural* account: when present, it's PDA-validated and
   deserialized (`require_valid_undelegation_request`), and its presence changes control flow
   (the `OwnerProgram`-requester-without-request-account check). **This is the real gap.**

2. **`delegate_with_actions`'s unbounded `remaining_accounts` tail** — used only to look up
   specific pubkeys by byte-comparison and check their signer bit; not a fixed-position typed
   account with its own constraints. **This is already covered** by naclac's existing
   `remaining_accounts` slice (returned from `load_and_validate` per the earlier capability
   survey) — no new macro feature needed here, just use it the way Anchor-style
   `remaining_accounts` is normally used.

So the actual scope is: **support a fixed number of trailing, individually-typed, individually
constrained `Option<T>` account fields**, not a general "arbitrary optional accounts anywhere"
mechanism. `undelegate` only ever needs exactly one.

## Proposed shape

- New field type recognized by `#[derive(Accounts)]`'s parser (`naclac-macros/src/accounts.rs`):
  `Option<AccountInfo>` / `Option<Account<T>>` / `Option<AccountLoader<T>>` — same account-type
  vocabulary naclac already supports, just wrapped in `Option`.
- **Ordering constraint**: optional fields must be a trailing run — no required field may follow
  an optional one in a single `#[derive(Accounts)]` struct. Enforced at macro-expansion time as a
  compile error (mirrors the source's own account-list shape, and keeps the "how many accounts
  are actually present" inference unambiguous).
- **Presence inference**: matches the source's own convention exactly — an optional field is
  `Some` iff the account list is long enough to cover it (i.e. no explicit presence flag byte,
  just `accounts.len()` vs. the number of required-plus-declared-optional slots). This is what
  `require_n_accounts_with_optionals!` already does; replicate that exact rule rather than
  inventing a different wire convention naclac would then diverge from upstream on.
- **Constraint checking**: any `#[account(...)]` constraints (seeds, owner, init state) on an
  optional field only run when the field resolves to `Some` — absence is not itself an error
  unless application code later requires it (e.g. `undelegate`'s
  `OwnerProgram`-without-request-account check, which is business logic, not a macro-level
  constraint).

## What needs to change, concretely

1. `naclac-macros/src/accounts.rs` — field-type recognition (`Option<...>` unwrap), and the
   `n_declared_accounts`/bounds-check logic (currently a hard `NotEnoughAccountKeys` if
   `accounts.len() < n_declared_accounts`) needs a `n_required_accounts` vs.
   `n_declared_accounts` split, erroring only if the count is below the required floor or above
   the declared ceiling.
2. `naclac-macros/src/instruction/security.rs` — wrap the existing per-field constraint-check
   codegen in `if let Some(field) = &field { ... }` when the field is optional.
3. `naclac-idl` — needs a way to represent "optional trailing account" in the generated IDL
   schema (a boolean flag on the account entry, most likely) so client-gen can act on it.
4. `naclac-client-gen` — generated client builders need to accept `Option<Pubkey>` for optional
   account fields and omit them from the account-metas list when `None`, matching the same
   trailing-presence convention.

## Suggested build order

1. Macro-only support (`naclac-macros`) with a hand-written test program under
   `tests/accounts-constraints/` exercising a 0-or-1 optional trailing account, mirroring
   `undelegate`'s exact shape — get this compiling and passing before touching IDL/client-gen.
2. `naclac-idl` schema extension.
3. `naclac-client-gen` codegen for the TS/Rust client builders.
4. Only then port `undelegate` in the delegation-program example, using the new feature for real.

This keeps the framework feature independently testable (in naclac's own test suite) rather than
discovering bugs in it for the first time inside the delegation-program port.
