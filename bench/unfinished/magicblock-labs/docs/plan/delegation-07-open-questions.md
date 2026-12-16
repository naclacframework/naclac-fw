# Open questions — decide before implementation starts

## Blocking / scope-defining

**Q1. Full 28-instruction port, or a scoped subset?**
The original motivation was stress-testing naclac and comparing CU against raw Pinocchio — that
goal is fully served by the fast-path core (delegate, delegate_with_actions, commit_state family,
commit_diff family, commit_finalize family, finalize, undelegate, undelegate_confined_account,
request_undelegation, undelegate_with_rollback_after_timeout — 15 instructions). The 13 slow-path
admin instructions (fee vaults, whitelist, call_handler[_v2]) are `solana-program`/`AccountInfo`
based already, not Pinocchio — porting them doesn't add to the Pinocchio-vs-naclac CU comparison,
though it does further stress-test naclac's non-Pinocchio/`solana-program` code path and its
"external, unrestricted CPI relay" pattern (`call_handler`), which is a different kind of useful
stress test (framework flexibility, not CU). Recommend: confirm whether both paths are in scope,
or fast-path only for now with admin instructions as a stretch phase.

**Q2. Implementation order within the chosen scope?**
Suggested order from the planning docs, if full scope: `commit_finalize` first (cleanest fit —
uses naclac's native hash-and-compare bump pattern with zero on-chain `find_program_address`
calls needed) → `delegate` → `commit_state`/`commit_diff` families → `finalize` → build+test the
optional-accounts naclac-macros feature (delegation-06) → `undelegate` →
`undelegate_confined_account` → `request_undelegation` → `undelegate_with_rollback_after_timeout`
→ `delegate_with_actions` (needs the variable-length signer-lookup pattern, already supported via
`remaining_accounts`) → admin instructions if in scope. Confirm or adjust.

## Design decisions (affect specific instructions, not overall scope)

**Q3. `call_handler`/`call_handler_v2`'s unrestricted-CPI-relay trust model (delegation-05 §1)** —
replicate exactly as upstream (any registered validator can CPI anywhere with any data, escrow
PDA is the only thing that can sign), or restrict further in the naclac version? Recommend:
replicate exactly for a faithful port/stress-test; this is upstream's actual production trust
model, not a bug.

**Q4. Unchecked-subtraction panics in `validator_claim_fees` (delegation-05 §3)** — preserve the
exact unchecked-subtraction behavior (matches upstream byte-for-byte, but retains a
theoretical panic path), or make it `checked_sub`/saturating in the naclac port (behaviorally
safer, but a deliberate divergence from upstream worth flagging explicitly in code if chosen)?
Recommend: preserve as-is for fidelity, since the panic path requires a vault balance below its
own rent-exempt minimum, which shouldn't be reachable given the vault's only creation/top-up
paths — but flag this as a known theoretical edge case in a comment if it can't otherwise be
inferred, per this repo's comment policy (durable invariant, not a narration).

**Q5. `DlpError::Overflow` vs. generic `ProgramError::ArithmeticOverflow` inconsistency
(delegation-05 §3, between `validator_claim_fees` and `protocol_claim_fees`)** — preserve
upstream's inconsistency, or normalize to one error type across the naclac port? Recommend:
normalize to `DlpError::Overflow` (or naclac's equivalent custom error type) throughout for
internal consistency, since this doesn't affect external interoperability (both are just
"overflow happened" from a caller's perspective) and a stress-test port doesn't need to
faithfully reproduce what looks like an unintentional inconsistency.

**Q9 — RESOLVED (2026-08-08): optional-account mechanism for `undelegate`'s
`undelegation_request_account`.** Use naclac's existing sentinel-based `Option<T>` field support
(`naclac-macros/src/accounts.rs`, general framework feature, not built for this port) rather than
replicating the source's trailing-omission convention (`require_n_accounts_with_optionals!`).
Accepted tradeoff: the naclac port's `undelegate` transaction shape (always 13 slots) doesn't
match the real MagicBlock program's (12-or-13, never sentinel-filled) — see
`delegation-06-naclac-gap-plan.md` for the full writeup. This narrows but doesn't fully resolve
Q6-original below (PDA seeds/error codes/discriminators still target byte parity; this one
account list does not).

**Q6 — RESOLVED:** naclac can't compile `solana` and `pinocchio` features together in one crate
(`naclac-core/src/prelude.rs` defines `AccountInfo` once per feature, mutually exclusive by
construction — see `delegation-01-overview.md`'s "Decided: Pinocchio-only" section). The whole
port, including all 13 admin instructions, targets naclac's `pinocchio` feature. PDA seeds, error
codes, and account discriminators still target byte-for-byte parity with upstream.

**Q6-original (superseded). Interoperability target — does the naclac port need to be wire-compatible with the real
MagicBlock delegation program** (same `EXTERNAL_UNDELEGATE_DISCRIMINATOR`, same PDA seed bytes,
same `DlpError` discriminant values, same `AccountDiscriminator` values), or is it a standalone
example that only needs internal self-consistency? This affects whether e.g. an off-chain
tool/validator built against the real MagicBlock program could interact with the naclac version
interchangeably. Recommend: keep wire-compatible (same seeds/discriminators/error codes) by
default — costs nothing extra to replicate exactly, and preserves the option of testing against
real MagicBlock tooling later, while diverging only where naclac's own conventions require it
(e.g. naclac's own 8-byte SHA256-derived account discriminators for the `#[component]`-based
Pod structs, which will differ from `dlp-api`'s hand-chosen `AccountDiscriminator` enum values
regardless — see delegation-01 §"Comment on discriminators").

**Q7. `DelegationMetadata`/`ProgramConfig` as raw `AccountInfo` + manual Borsh (delegation-01,
delegation-02)** — confirmed approach (not a framework gap), but worth confirming before writing
code: these two account types skip naclac's `#[component]`/typed-`Account<T>` convenience layer
entirely and are handled with hand-rolled Borsh (de)serialization directly on the account's byte
buffer, same as `dlp-api` itself does. No open question here beyond "does this match your
expectation" — flagging so it's not a surprise mid-implementation.

## Testing strategy (not blocking, but worth deciding early)

**Q8.** The source has `cargo test-sbf --features unit_test_config` unit tests
(`delegation-program/tests/test_*.rs`) plus a Bolt/Anchor integration test suite
(`tests/integration/`). What's the naclac-side testing target — mirror the same test names/cases
1:1 against the source's own test suite (useful for a literal correctness comparison), or write
naclac-idiomatic tests covering the same security checks without a 1:1 mapping? Recommend:
mirror 1:1 where the source's tests are testing *behavior* (state transitions, error codes), skip
mirroring where they're testing Pinocchio-specific internals naclac abstracts away.
