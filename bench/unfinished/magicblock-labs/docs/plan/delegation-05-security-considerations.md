# Cross-cutting security considerations

Findings that don't belong to a single instruction — invariants the naclac port must preserve,
attack-surface notes, and inconsistencies found in the source worth a deliberate decision rather
than silent replication.

## 1. `call_handler` / `call_handler_v2` are the largest attack surface in the program

Both are effectively unrestricted CPI relays: any registered validator (gate = owns a
`validator_fees_vault`) can make the delegation program CPI into **any** program, with
**any** caller-supplied instruction data, signing only as a caller-chosen escrow PDA (which must
be correctly derived and not currently delegated). There is no whitelist on `destination_program`,
no validation of `data` content, and `other_accounts`' writable flags are trusted verbatim from
the outer transaction. The only structural protections are: (a) the escrow is the *only* account
that can carry signer authority into the CPI — real outer-transaction signers among
`other_accounts` do not propagate signer status in, and (b) the validator's own key is filtered
out of the forwarded account list. **This needs explicit user sign-off before porting** — either
replicate as-is (trusting "only registered validators can call this" as the entire security
model, matching upstream exactly) or flag as a design question for the naclac version. Default
recommendation: replicate as-is for fidelity, call it out prominently in code comments/tests as
the intentionally broad trust boundary it is.

## 2. Signer/doc-comment mismatch found in the source

`delegate_ephemeral_balance`'s doc comment marks `payer` (account 0) as non-signer, but the
actual code (`load_signer(payer, "payer")`) requires it to sign. The inventory used the code as
ground truth per this repo's own rule (comments go stale, code doesn't). **When porting, verify
account signer/writable flags against the processor's actual checks, not the source's doc
comments** — this mismatch is proof the comments in the original aren't fully trustworthy either.

## 3. Unchecked/inconsistent arithmetic in the admin instructions

- `validator_claim_fees`: `args.amount.unwrap_or(validator_fees_vault.lamports() - min_rent)` and
  the following `< amount` comparison both use **unchecked** subtraction — would panic on
  underflow if the vault ever held less than the 8-byte rent-exempt minimum (shouldn't happen
  given the vault is only ever created/topped via controlled paths, but it's not a `checked_sub`
  either).
- `protocol_claim_fees`'s overflow check on `admin.lamports += amount` uses the generic
  `ProgramError::ArithmeticOverflow`, while the structurally identical `validator_claim_fees`
  uses `DlpError::Overflow` for its own overflow checks. Inconsistent, not a bug, but a
  replication choice: decide whether the naclac port normalizes to one error type or preserves
  the exact (inconsistent) original for auditability against upstream. Default recommendation:
  preserve as-is for a faithful port; note the inconsistency in a comment only if it's not
  self-evident from the diff against upstream.

## 4. Lamport-accounting invariants that must round-trip exactly

These are the checks that make the delegate → commit → finalize / undelegate cycle
trust-minimized. Any naclac port must preserve them bit-for-bit, not just "similar" logic:

- **Commit-time collateral**: if committed lamports increase vs. the delegation record, the
  validator must front the difference into `commit_state_account` *at commit time*, not finalize
  time. Finalize then either pays that collateral back out (increase case) or sweeps the
  delegated account's surplus into the validator fees vault (decrease case) — never a CPI, always
  same-transaction lamport-field manipulation on program-owned accounts.
- **Undelegate CPI handshake**: post-CPI, the validator's lamport balance must have decreased by
  *exactly* the new rent-exempt minimum for the account's post-CPI data length — not
  approximately, not "at least." And the reopened account's bytes must equal the buffer's bytes
  *exactly*. Both are hard equality checks (`InvalidValidatorBalanceAfterCPI`,
  `InvalidAccountDataAfterCPI`), not bounds checks — this is what prevents a malicious/buggy owner
  program from skimming lamports or substituting different state during the handback.
- **Fee-cleanup capping**: `process_delegation_cleanup`'s fee total is always capped at
  `min(total_fee_requested, total_lamports_in_record_and_metadata)` — never errors on
  under-funding, silently takes what's available. Preserve this "never fail on insufficient fee
  balance" behavior; a stricter naclac reimplementation that errors instead would be a behavioral
  regression vs. upstream.

## 5. Sequencing/idempotency invariants

- **Commit nonce**: strictly `last_commit_id + 1`, checked identically in all three commit paths
  (`commit_state`/`commit_diff` family, and `commit_finalize` family) — no gaps, no replay.
- **`request_undelegation` is fully idempotent** — second and later calls are no-ops (don't even
  refresh the timeout), gated purely on whether the request PDA already exists. A naive port that
  "helpfully" re-validates or refreshes on repeat calls would diverge from upstream.
- **Owner-program undelegation requests silently override validator-set ones** — calling
  `request_undelegation` after a validator already set `undelegation_requester = Validator` (via
  a commit with `allow_undelegation = true`) unconditionally overwrites it to `OwnerProgram`. Not
  a bug, but a precedence rule that must be preserved exactly, not "merged" or rejected.
- **`finalize`'s bundling no-op rule** only fires when *both* `commit_state_account` and
  `commit_record_account` are simultaneously uninitialized-with-wrong-owner; any asymmetric state
  (one initialized, one not) is a hard error, not a partial no-op. This distinction matters for
  transaction-bundling safety and must be replicated exactly, not approximated as "skip if either
  looks wrong."

## 6. `undelegate_with_rollback_after_timeout` is a deliberate data-loss path

Unlike every other undelegate variant, this one does **not** attempt to preserve or restore any
account bytes — `resize(0)` unconditionally, no CPI back to the owner program (the owner program
is expected to be the caller and handle preservation itself around the call). It also explicitly
refuses to apply any pending validator commit even if the commit's rent/collateral is refunded —
this is intentional anti-abuse behavior (a non-responsive validator's last-second commit must not
be force-accepted just because the timeout window closed). Any naclac port must not "fix" this
into a state-preserving path — data loss here is by design, not an oversight.

## 7. Authorization patterns to replicate precisely, not generalize

Two distinct "admin" concepts exist and must not be conflated:
- **Global admin** = the delegation program's own BPF-Upgradeable-Loader upgrade authority
  (`load_program_upgrade_authority(&crate::ID, delegation_program_data)`). Gates: validator
  registration (`init_validator_fees_vault`), validator de-registration
  (`close_validator_fees_vault`), protocol fee sweeps (`protocol_claim_fees`), confined-account
  undelegation (`undelegate_confined_account`), and (as one of two valid authorities) program
  whitelist edits.
- **Per-program admin** = a *consumer* program's own upgrade authority, used only for that
  program's `ProgramConfig` whitelist (`whitelist_validator_for_program`) — checked via a
  short-circuit `||` after the global-admin check, meaning the target program's `program_data`
  content is only actually validated when the global-admin branch fails first.

These two authority sources are structurally identical in mechanism (read an upgrade authority
off a `ProgramData` account) but scoped completely differently — don't merge them into one
"is_admin" helper in the naclac port; keep them as distinct checks with distinct target programs,
matching the source's `validate_authority` structure.

## 8. Two account types have no on-chain data layout at all

Protocol/validator/magic fee vaults and ephemeral balances are pure lamport containers (8 or 0
bytes, no discriminator, nothing ever deserialized from them) — their entire "state" is their PDA
address plus, for validator/magic vaults, current ownership by the delegation program. Do not
introduce a struct/discriminator for these in the naclac port where upstream has none — that
would be a divergence, not an improvement (extra rent cost, extra CU for a discriminator check
that provides no information upstream doesn't already get for free from the ownership check).
