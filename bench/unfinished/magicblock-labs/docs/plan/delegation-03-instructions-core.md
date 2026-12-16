# Fast-path (Pinocchio) instructions — delegate / commit / finalize / undelegate family

Source: `src/processor/fast/*.rs`, dispatched from `fast_process_instruction` in `src/lib.rs`.
Shared helpers: `create_pda`/`close_pda`/`close_pda_with_fees` (`src/processor/fast/utils/pda.rs`),
`require_*` macros/functions (`dlp-api/src/requires.rs`), diff format (`dlp-api/src/diff/`).

`close_pda_with_fees(target, rent_reimbursement, protocol_fees_vault, validator_fees_vault, &mut fee_remaining)`:
takes `fee_taken = min(*fee_remaining, target.lamports())`; splits `protocol_fee = fee_taken*10/100`
to the protocol vault, remainder to the validator vault; whatever's left of `target`'s lamports
goes to `rent_reimbursement`; decrements `*fee_remaining`; then closes `target` (assign to System,
resize 0).

---

## 1. `delegate` (disc 0) / `delegate_with_any_validator` (disc 19)

Both routed through `process_delegate_inner`; only delta is whether
`args.validator == Some(SystemProgram::ID)` is rejected (`delegate` rejects it as
`DlpError::DelegationToSystemProgramNotAllowed`; `delegate_with_any_validator` allows it).

**Accounts** (7, fixed): `payer(signer)`, `delegated_account(signer, owned by fast::ID already)`,
`owner_program`, `delegate_buffer_account(writable, PDA [b"buffer", delegated_account] under
owner_program — NOT the delegation program)`, `delegation_record_account(writable, uninit PDA
[b"delegation", delegated_account] under fast::ID)`, `delegation_metadata_account(writable,
uninit PDA [b"delegation-metadata", delegated_account])`, `_system_program(unchecked)`.

**Args** `DelegateArgs`: `commit_frequency_ms: u32`, `seeds: Vec<Vec<u8>>`, `validator: Option<Pubkey>`.

**Checks, in order:**
1. `delegated_account` owned by `fast::ID` → else `InvalidAccountOwner`.
2. `payer` signer, `delegated_account` signer (the latter is what proves this is a CPI from the
   owner program — the owner program signs for its own PDA via CPI signer-extension).
3. `delegate_buffer_account` PDA-checked against **`owner_program`** as the seeding program (not
   the delegation program) — this is the naclac `seeds::program = <runtime expr>` case.
4. `delegation_record_account`/`delegation_metadata_account` must be uninitialized PDAs under
   `fast::ID`.
5. If not `allow_system_program_validator` and `args.validator == Some(SystemProgram::ID)` →
   `DelegationToSystemProgramNotAllowed`.
6. If `delegated_account` is **not** on curve (a PDA): the seeding program for re-derivation is
   `fast::ID` if `owner_program == SystemProgram::ID` else `owner_program`; rebuild
   `args.seeds` (1–8 entries, else `TooManySeeds`), `find_program_address` must equal
   `delegated_account` else `InvalidSeeds`. **On-curve accounts skip seed validation entirely.**

**State mutations:**
- Create `delegation_record_account`, write `DelegationRecord{owner:owner_program,
  authority:args.validator.unwrap_or(DEFAULT_VALIDATOR_IDENTITY), commit_frequency_ms,
  delegation_slot:Clock.slot, lamports:delegated_account.lamports()}` — **lamports snapshotted
  before** the buffer copy / rent-exception transfer below.
- Create `delegation_metadata_account`, write `DelegationMetadata{seeds:args.seeds,
  last_commit_id:0, undelegation_requester:None, rent_payer:payer}`.
- If buffer non-empty: copy buffer bytes into `delegated_account` verbatim (sizes must already
  match — no resize here).
- If `delegated_account.lamports()==0 && data_len()==0`: transfer `RENT_EXCEPTION_ZERO_BYTES_LAMPORTS`
  (890880) from payer.

**CPI:** conditional `system::Transfer` only (payer → delegated_account, rent exception case).

---

## 2. `delegate_with_actions` (disc 23)

Same core flow as `delegate` (checks 1–4 above, but `DelegationToSystemProgramNotAllowed` is
**always** enforced, no bypass variant), plus a "post-delegation actions" payload appended
directly after `DelegationRecord` in the same account.

**Accounts:** same 7 fixed as `delegate`, plus a variable-length `remaining_accounts` tail (any
length ≥ 0) used only to verify the signer-ness of pubkeys declared in `args.actions.signers`.

**Args** `DelegateWithActionsArgs`: `delegate: DelegateArgs` + `actions: PostDelegationActions {
inserted_signers: u8, inserted_non_signers: u8, signers: Vec<[u8;32]>,
non_signers: Vec<MaybeEncryptedPubkey>, instructions: Vec<MaybeEncryptedInstruction> }`.
Validated on parse: `inserted_signers <= signers.len()`, `inserted_non_signers <=
non_signers.len()`, total inserted/total keys both `<= 64` (`MAX_PUBKEYS`).

**Extra checks beyond `delegate`'s:**
- Each cleartext instruction account-meta's index must be `< total_keys()`, and its declared
  `is_signer` bit must match `actions.is_signer(index)`.
- Every pubkey in `args.actions.signers` must be found among `remaining_accounts` (byte
  comparison) **and** that account must actually be a signer in this transaction, else
  `NotEnoughAccountKeys` / `MissingRequiredSignature`.

**State mutations:**
- `action_data = borsh(args.actions)`.
- `delegation_record_account` is sized to `DelegationRecord::size_with_discriminator() +
  action_data.len()` — the actions blob is raw-appended after the record struct, no separate
  discriminator on it.
- `delegation_metadata_account`, buffer copy, rent-exception transfer — identical to `delegate`.

**Naclac planning note:** `PostDelegationActions` doubling as both instruction args *and*
persisted account state (appended bytes, not a typed field) is the same variable-length-payload
shape as `DelegationMetadata`/`ProgramConfig` — plan this account as raw `AccountInfo` +
manual Borsh, sized dynamically.

---

## 3. `commit_state` (disc 1) / `commit_state_from_buffer` (disc 13)

Both call the shared `process_commit_state_internal`. `commit_state_from_buffer` is identical
except it takes an extra `state_buffer_account` (read-only) instead of an inline `data: Vec<u8>`
arg.

**Accounts (`commit_state`, 9 fixed):** `validator(signer)`, `delegated_account`,
`commit_state_account(writable, uninit PDA [b"state-diff", delegated_account])`,
`commit_record_account(writable, uninit PDA [b"commit-state-record", delegated_account])`,
`delegation_record_account(readonly, init PDA)`, `delegation_metadata_account(writable, init PDA)`,
`validator_fees_vault(readonly, init PDA [b"v-fees-vault", validator])`,
`program_config_account(PDA [b"p-conf", delegation_record.owner], may not exist)`, `_system_program`.
(`commit_state_from_buffer`: same list with `state_buffer_account` inserted before
`validator_fees_vault`.)

**Args** `CommitStateArgs`: `{nonce:u64, lamports:u64, allow_undelegation:bool, data:Vec<u8>}`
(`CommitStateFromBufferArgs` omits `data`).

**Checks, in order** (this is the core "commit" security gate — read carefully, it's reused by
`commit_diff`/`commit_diff_from_buffer` too):
1. `delegated_account` owned by `fast::ID`; `validator` signer.
2. `delegation_record_account`/`delegation_metadata_account` initialized; `validator_fees_vault`
   initialized (independently re-derives the PDA against `validator`, else `InvalidAuthority`).
3. **Nonce**: `args.nonce != delegation_metadata.last_commit_id + 1` → `NonceOutOfOrder`
   (strictly sequential commits).
4. **Undelegation-requester state machine**, evaluated and *written back immediately regardless
   of branch*:
   - `Validator` (already set by a prior validator-driven commit) → `AlreadyUndelegated`.
   - `OwnerProgram` and `!args.allow_undelegation` → `OwnerRequestedUndelegation`.
   - `OwnerProgram` and `args.allow_undelegation` → proceed unchanged.
   - `None` → set to `Validator` if `args.allow_undelegation` else stays `None`.
5. `delegation_record.authority == validator.address()` else `InvalidAuthority`.
6. `delegated_account.lamports() >= delegation_record.lamports` else `InvalidDelegatedState`
   (defensive — "should never happen").
7. **Collateral rule**: if `args.lamports > delegation_record.lamports`, transfer the delta from
   `validator` into `commit_state_account` (System CPI) — validator posts collateral for
   increases now; decreases are settled later at `finalize`.
8. If `program_config_account` exists (owned by delegation program, not System): deserialize
   `ProgramConfig`, require `validator ∈ approved_validators` else `InvalidWhitelistProgramConfig`.
   Absence of the PDA means "no whitelist restriction" — not an error.
9. `commit_state_account`/`commit_record_account` must be uninitialized PDAs.

**State mutations:** create both PDAs; write `CommitRecord{identity:validator,
account:delegated_account, nonce:args.nonce, lamports:args.lamports}`; copy new state into
`commit_state_account` (straight bytes, or `merge_diff_copy` against the delegated account's
*current* on-chain bytes for the diff variants below). `DelegationRecord` itself is **not**
touched here — only `delegation_metadata.undelegation_requester` may change.

**CPI:** conditional `system::Transfer` (collateral) only.

---

## 4. `commit_diff` (disc 16) / `commit_diff_from_buffer` (disc 17)

Same as §3 (`process_commit_state_internal` with `NewState::Diff` instead of `FullBytes`); the
only difference is how the diff bytes are extracted from instruction data / a buffer account.

- `commit_diff`: **not** a plain Borsh struct. Data must be `>= 17` bytes (8+8+1 for
  nonce/lamports/allow_undelegation). Split from the **end**: last 17 bytes deserialize as
  `{nonce, lamports, allow_undelegation}`; everything before that is the Borsh-encoded
  `Vec<u8>` diff payload (works because Borsh serializes the `diff: Vec<u8>` field first, so
  removing the fixed-size suffix leaves exactly the length-prefixed diff vector at the front).
  Empty diff (`segments_count()==0`) is a **warning, not an error** — proceeds as a no-op-content
  commit.
- `commit_diff_from_buffer`: 10 accounts (adds `diff_buffer_account`, read-only, holding the raw
  diff bytes with no length prefix — `DiffSet::try_new` instead of `try_new_from_borsh_vec`).
  Args are the plain `{nonce, lamports, allow_undelegation}` struct.

All security checks are identical to §3's `process_commit_state_internal` list.

---

## 5. `commit_finalize` (disc 21) / `commit_finalize_from_buffer` (disc 22)

**Different shape from §3/§6** — this is a fused single-instruction commit+finalize that writes
directly to the delegated account, with **no** intermediate `commit_state`/`commit_record` PDAs.
Uses zero-copy/bytemuck views throughout (not Borsh), and caller-supplied PDA bumps validated by
hash-and-compare rather than derived on-chain — this is the naclac-native pattern (`bump = <expr>`)
and should be the direct model for the naclac port of this instruction.

**Accounts (`commit_finalize`, 6 fixed):** `validator(signer)`, `delegated_account(writable)`,
`delegation_record_account(writable)`, `delegation_metadata_account(writable)`,
`validator_fees_vault(writable)`, `_system_program`.
(`commit_finalize_from_buffer`, 7: inserts `data_account` at index 4, holding the full/diff
payload; `validator_fees_vault` shifts to index 5.)

**Args** `CommitFinalizeArgs` (`#[repr(C)]` Pod, read via `try_view_from`, not Borsh):
```
commit_id: u64
lamports: u64
allow_undelegation: Boolean       // u8, nonzero = true
data_is_diff: Boolean             // u8
bumps: { delegation_record: u8, delegation_metadata: u8, validator_fees_vault: u8 }
reserved_padding: [u8; 3]
```
`commit_finalize` reads this as a fixed header followed by a trailing state/diff buffer in the
same instruction data; `commit_finalize_from_buffer` reads only the fixed header and takes the
payload from `data_account`.

**Checks, in order:**
1. `delegated_account` owned by `fast::ID`; `validator` signer.
2. PDA checks via **caller-supplied bumps**, hash-and-compare only (no `find_program_address`):
   `delegation_record_account` from `[b"delegation", delegated_account, bumps.delegation_record]`,
   similarly for metadata and validator_fees_vault.
3. `metadata.last_commit_id() + 1 == commit_id` else `NonceOutOfOrder`.
4. Same undelegation-requester state machine as §3, but `metadata.set_last_commit_id(commit_id)`
   is applied **unconditionally right after the match** — before the authority/lamport checks
   below.
5. `delegation_record.authority == validator.address()` else `InvalidAuthority`.
6. `delegated_account.lamports() >= delegation_record.lamports` else `InvalidDelegatedState`.
7. `check_minimum_balance = new_state.data_len() > delegated_account.data_len()` (flag: is this
   an expansion).
8. `delegated_account.resize(new_state.data_len())` — always resizes, grow or shrink,
   unconditionally.
9. Lamport settlement, 3-way compare of `commit_lamports` vs `delegation_record.lamports`:
   - **Greater**: require `validator.is_writable()` else `Immutable`; transfer delta
     `validator → delegated_account` via System CPI.
   - **Less**: `amount = record.lamports - commit_lamports`; direct `set_lamports`
     `delegated_account -= amount`, `validator_fees_vault += amount`; also sets
     `check_minimum_balance = true`.
   - **Equal**: no-op.
10. `delegation_record.lamports = commit_lamports` (write-through).
11. If `check_minimum_balance`: require `delegated_account.lamports() >=
    Rent::minimum_balance(new_data_len)` else `InsufficientRent`.
12. Copy new state in: full bytes → straight copy; diff → `apply_diff_in_place` (requires
    diff's `changed_len()` == post-resize data length).

**CPI:** conditional `system::Transfer` only (the "Greater" lamport branch).

**Naclac gap-plan relevance:** this instruction is the cleanest fit for naclac's existing
hash-and-compare `bump = <expr>` mechanism — no `find_program_address` needed anywhere, exactly
the pattern naclac already forces. Good first target to port once the account/state layer is in
place.

---

## 6. `finalize` (disc 2)

Applies state previously staged by `commit_state`/`commit_diff` (or their `_from_buffer`
variants) onto the delegated account, and closes the staging PDAs.

**Accounts (8 fixed):** `validator(signer)`, `delegated_account(writable)`,
`commit_state_account(writable)`, `commit_record_account(writable)`,
`delegation_record_account(writable)`, `delegation_metadata_account(writable)`,
`validator_fees_vault(writable)`, `_system_program`.

**Args:** none.

**Checks, in order:**
1. `validator` signer; `delegated_account` owned by `fast::ID`.
2. `delegation_record_account`/`delegation_metadata_account`/`validator_fees_vault` initialized
   (all writable).
3. Compute (but don't yet propagate) `require_initialized_commit_state`/`require_initialized_commit_record`
   results.
4. **Bundling no-op rule**: if *both* results failed with exactly `InvalidAccountOwner` **and**
   both PDAs are actually uninitialized (System-owned, empty) → log and `return Ok(())`
   **silently** — lets multiple `finalize` calls be bundled in one transaction without failing
   the whole transaction when a particular account had nothing pending. Any other failure mode
   on either check is a hard error.
5. Load `commit_record`; `commit_record.account == delegated_account` else
   `InvalidDelegatedAccount`; `commit_record.identity == validator` else
   `InvalidReimbursementAccount`.

**State mutations:**
- `settle_lamports_balance` (direct lamport manipulation, no CPI): if
  `delegation_record.lamports > commit_record.lamports`, move the delta
  `delegated_account → validator_fees_vault`; if less, move the delta
  `commit_state_account → delegated_account` (this is where the collateral posted at commit
  time gets consumed); equal is a no-op.
- `delegation_metadata.last_commit_id = commit_record.nonce`.
- `delegation_record.lamports = commit_record.lamports`.
- `delegated_account.resize(commit_state_data.len())` then full overwrite from
  `commit_state_account`'s bytes (diff resolution already happened at commit time —
  `finalize` never applies a diff itself, always a straight copy).
- `close_pda(commit_state_account, validator)`, `close_pda(commit_record_account, validator)` —
  any leftover collateral lamports go to the validator.

**CPI:** none — all lamport moves are direct same-transaction manipulation.

---

## 7. `undelegate` (disc 3)

Reverses delegation, handing the account back to `owner_program` via a CPI handshake.

**Accounts:** 12 fixed + 0-or-1 optional (`require_n_accounts_with_optionals!`):
`validator(signer)`, `delegated_account(writable)`, `owner_program`,
`undelegate_buffer_account(writable)`, `commit_state_account(readonly, must be uninitialized)`,
`commit_record_account(readonly, must be uninitialized)`, `delegation_record_account(writable)`,
`delegation_metadata_account(writable)`, `delegation_rent_payer(writable)`,
`fees_vault(writable, protocol)`, `validator_fees_vault(writable)`, `system_program`,
**optional** `undelegation_request_account` (present only when 13 accounts total).

**Args:** none, but presence of the optional account gates an extra check.

**Checks, in order:**
1. If the optional request account is present: it must be an initialized `[b"undelegation-request",
   delegated_account]` PDA holding a valid `UndelegationRequest`.
2. `validator` signer; `delegated_account` owned by `fast::ID`.
3. `delegation_record_account`/`delegation_metadata_account` initialized (writable);
   `fees_vault` (protocol, `[b"fees-vault"]`) initialized (writable); `validator_fees_vault`
   initialized (writable).
4. `commit_state_account`/`commit_record_account` must be **uninitialized** — no pending
   unfinalized commit may exist before undelegating.
5. `delegation_record.authority == validator` else `InvalidAuthority`.
6. `delegation_record.owner == owner_program` else `InvalidAccountOwner`.
7. `undelegation_requester == None` → `NotUndelegatable` (must have been requested somehow).
8. `undelegation_requester == OwnerProgram && request_account.is_none()` →
   `MissingUndelegationRequest`.
9. `delegation_metadata.rent_payer == delegation_rent_payer` else
   `InvalidReimbursementAddressForDelegationRent`.

**Branch A — `delegated_account.is_data_empty()`:** directly `assign(owner_program)` (no CPI),
run cleanup (below), close the optional request PDA if present. Return.

**Branch B — non-empty data:** create `undelegate_buffer_account` sized to
`delegated_account.data_len()`, copy data in, then the shared handshake
`process_undelegation_with_cpi` (below), close the buffer, run cleanup, close the optional
request PDA if present.

**`process_undelegation_with_cpi`** (shared with `undelegate_confined_account`):
1. Snapshot `delegated_account`'s lamports, `close_pda(delegated_account, validator)` (all
   lamports → validator, reassign to System, resize 0).
2. Snapshot `validator`'s lamports.
3. Build an `InstructionView` targeting `owner_program`: data = 8-byte
   `EXTERNAL_UNDELEGATE_DISCRIMINATOR` + Borsh-encoded `delegation_metadata.seeds`; accounts =
   `[delegated_account(signer,readonly), undelegate_buffer_account(signer,writable),
   validator(signer,writable), system_program(readonly)]`. `invoke_signed`, **signed with the
   `undelegate_buffer` PDA's own seeds** — this is the caller program's cryptographic proof of
   origin for the owner program to trust.
4. Post-CPI: require `validator_lamports_before == validator_lamports_after +
   delegated_account_min_rent(at the *new* post-CPI data_len)` else
   `InvalidValidatorBalanceAfterCPI` — the owner program must have spent from the validator
   *exactly* the new rent-exempt minimum during its own `create_account` inside the CPI.
5. Require `delegated_account`'s bytes == `undelegate_buffer_account`'s bytes byte-for-byte else
   `InvalidAccountDataAfterCPI` — the owner program must restore exactly what it was handed.
6. Transfer the pre-close surplus (`lamports_before_close - min_rent`) back into the reopened
   `delegated_account` (System CPI from `validator`).

**`process_delegation_cleanup`** (shared): `commit_count = last_commit_id.saturating_sub(1)`
(first commit is free); `commit_fee = COMMIT_FEE_LAMPORTS * commit_count`; `total_fee =
commit_fee + SESSION_FEE_LAMPORTS`; capped at whatever's actually in `delegation_record_account
+ delegation_metadata_account`'s lamports; taken via `close_pda_with_fees` on the record account
first, then the metadata account absorbs any remaining fee — 90%/10% validator/protocol split,
remainder to `delegation_rent_payer`.

**CPI:** `invoke_signed` to `owner_program` (external/unknown program, signed by undelegate-buffer
PDA); `system::Transfer` (surplus lamports back).

---

## 8. `undelegate_confined_account` (disc 18)

Admin-only escape hatch for accounts delegated with `authority == SystemProgram::ID`
("confined"/no active validator). Reuses `process_undelegation_with_cpi` from §7 with `admin` in
the validator role.

**Accounts (8 fixed):** `admin(signer)`, `delegated_account(writable)`, `owner_program`,
`undelegate_buffer_account(writable)`, `delegation_record_account(writable)`,
`delegation_metadata_account(writable)`, `system_program`, `delegation_program_data` (this
program's own BPF-Upgradeable `ProgramData` account).

**Checks, in order:**
1. `admin` signer.
2. Authorization: production build parses the raw Loader-v3 `ProgramData` bytes by hand
   (`byte[0]==3`, offset 12 `Option::Some` tag, next 32 bytes = upgrade authority) and requires
   it equal `admin`; `unit_test_config` build instead just checks against a fixed test identity.
3. `delegated_account` owned by `fast::ID`; delegation record/metadata initialized.
4. `delegation_record.authority == SystemProgram::ID` else `InvalidAuthority` — **only works for
   confined delegations**, not normal validator-owned ones.
5. `delegation_record.owner == owner_program` else `InvalidAccountOwner`.

**Branch A (empty data):** `assign(owner_program)`; close record+metadata to `admin` — **no fee
split**, unlike normal `undelegate`.
**Branch B (non-empty):** buffer + `process_undelegation_with_cpi(admin, ...)` (admin plays the
"validator" role, pays for the CPI and surplus transfer) + close buffer + close record+metadata
to `admin`.

**Non-obvious:** no check that `commit_state`/`commit_record` are absent — this path doesn't
guard against a pending unfinalized commit the way `undelegate` does.

---

## 9. `request_undelegation` (disc 26)

Lets the **owner program** (not the validator) asynchronously request undelegation.

**Accounts (7 fixed):** `payer(signer,writable)`, `delegated_account(signer)`, `owner_program`,
`undelegation_request_account(writable)`, `delegation_record_account(readonly)`,
`delegation_metadata_account(writable)`, `_system_program`.

**Args:** none — instruction data must be empty.

**Checks:**
1. `payer` signer, `delegated_account` signer (CPI-authorization proof).
2. `delegated_account` owned by `fast::ID`.
3. `!is_on_curve_fast(delegated_account)` else `RequestUndelegationOnCurveAccount` — **only
   PDA-derived accounts can use this path**, not wallet-owned on-curve accounts.
4. `delegation_record_account`/`delegation_metadata_account` initialized.
5. `delegation_record.owner == owner_program` else `InvalidAccountOwner`.
6. `delegation_metadata.rent_payer == payer` else `InvalidReimbursementAddressForDelegationRent`.

**State mutation — idempotent:** the entire body is a no-op (returns `Ok(())` silently) if
`undelegation_request_account` is already initialized — safe to call repeatedly. If uninitialized:
create it with `expires_at_slot = Clock.slot + DEFAULT_UNDELEGATION_REQUEST_TIMEOUT_SLOTS (9000)`,
write `UndelegationRequest{delegated_account, expires_at_slot}`, and **unconditionally overwrite**
`delegation_metadata.undelegation_requester = OwnerProgram` — this silently overrides/downgrades
any prior `Validator`-set marker from a commit's `allow_undelegation=true`.

**CPI:** none.

---

## 10. `undelegate_with_rollback_after_timeout` (disc 27)

Owner-program-authorized escape hatch when a validator never responds to `request_undelegation`
within the timeout. **No CPI back to the owner program** — this instruction is itself invoked as
a nested CPI *from* the owner program (evidenced by `delegated_account` being a signer via
CPI-extension), which is expected to snapshot/restore any data it cares about around the call.

**Accounts (9 fixed):** `delegated_account(signer,writable)`, `owner_program`,
`undelegation_request_account(writable)`, `delegation_record_account(writable)`,
`delegation_metadata_account(writable)`, `delegation_rent_payer(writable)`,
`commit_state_account(writable)`, `commit_record_account(writable)`,
`commit_reimbursement(writable)`.

**Checks, in order:**
1. `delegated_account` signer, owned by `fast::ID`.
2. `undelegation_request_account` initialized and valid; `Clock.slot >= request.expires_at_slot`
   else `UndelegationRequestNotExpired`.
3. `delegation_record_account`/`delegation_metadata_account` initialized.
4. `delegation_record.owner == owner_program` else `InvalidAccountOwner`.
5. `delegation_metadata.rent_payer == delegation_rent_payer` else
   `InvalidReimbursementAddressForDelegationRent`.
6. `cleanup_pending_commit`: `commit_state_account`/`commit_record_account` PDA-seed-checked
   (not init-state-checked) first; if both are uninitialized, nothing to clean up. If exactly one
   is initialized → `InvalidPendingCommitState` (inconsistency). If both initialized: load
   `CommitRecord`, require `commit_record.account == delegated_account` and
   `commit_record.identity == commit_reimbursement` (both else `InvalidPendingCommitState`) — the
   caller must pass the correct validator identity matching the pending commit. **The pending
   commit's state is deliberately never applied** (explicit anti-abuse rationale: a late/malicious
   validator commit must not be force-accepted through the timeout escape hatch) — the PDAs are
   simply closed, refunding rent/collateral to `commit_reimbursement` without accepting the
   content.

**State mutations:** `delegated_account.resize(0)` (all data discarded — this is a data-loss
path, not a "restore last finalized state" path: nothing is copied back in) then
`assign(owner_program)`; close `undelegation_request_account`,
`delegation_record_account`, `delegation_metadata_account`, all to `delegation_rent_payer`.
**No commit/session fees charged** in this path.

**CPI:** none.
