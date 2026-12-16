# Accounts, state, constants, errors

Source: `dlp-api/src/{consts.rs,pda.rs,error.rs,state/*.rs}`.

## PDA seed tags (`dlp-api/src/pda.rs`)

All seeded off the delegated account's key unless noted. Each has a
`*_seeds_from_*!` macro in the source producing the seed array.

| Tag constant | Bytes | Seeds | Derived against |
|---|---|---|---|
| `DELEGATION_RECORD_TAG` | `"delegation"` | `[tag, delegated_account]` | delegation program |
| `DELEGATION_METADATA_TAG` | `"delegation-metadata"` | `[tag, delegated_account]` | delegation program |
| `COMMIT_STATE_TAG` | `"state-diff"` | `[tag, delegated_account]` | delegation program |
| `COMMIT_RECORD_TAG` | `"commit-state-record"` | `[tag, delegated_account]` | delegation program |
| `DELEGATE_BUFFER_TAG` | `"buffer"` | `[tag, delegated_account]` | **owner_program** (not the delegation program — see delegate.rs) |
| `UNDELEGATE_BUFFER_TAG` | `"undelegate-buffer"` | `[tag, delegated_account]` | delegation program |
| `UNDELEGATION_REQUEST_TAG` | `"undelegation-request"` | `[tag, delegated_account]` | delegation program |
| `VALIDATOR_FEES_VAULT_TAG` | `"v-fees-vault"` | `[tag, validator]` | delegation program |
| `PROGRAM_CONFIG_TAG` | `"p-conf"` | `[tag, program_id]` | delegation program |
| `MAGIC_FEE_VAULT_TAG` | `"magic-fee-vault"` | `[tag, validator]` | delegation program |
| `EPHEMERAL_BALANCE_TAG` | `"balance"` | `[tag, payer, [index: u8]]` | delegation program |
| fees vault (no named const, literal in macro) | `"fees-vault"` | `[tag]` (global singleton, no discriminant) | delegation program |

## Constants (`dlp-api/src/consts.rs`)

| Constant | Value | Used by |
|---|---|---|
| `RENT_FEES_PERCENTAGE` | `10` (%) | fast-path delegation-rent fee split (see instructions-core doc) |
| `PROTOCOL_FEES_PERCENTAGE` | `10` (%) | `validator_claim_fees` — protocol's cut of validator fee claims |
| `COMMIT_FEE_LAMPORTS` | `100_000` | per-commit fee charged on undelegation cleanup (after the first commit) |
| `SESSION_FEE_LAMPORTS` | `300_000` | flat per-delegation-session fee charged on undelegation cleanup |
| `DEFAULT_UNDELEGATION_REQUEST_TIMEOUT_SLOTS` | `9000` (~60 min at 400ms/slot) | minimum timeout for `request_undelegation` |
| `EXTERNAL_UNDELEGATE_DISCRIMINATOR` | `[196,28,41,206,48,37,51,167]` | 8-byte discriminator the delegation program uses when CPI-ing into the owner program's "give me the account back" handler during undelegate |
| `DELEGATION_PROGRAM_ID` | `crate::id()` | self-reference |
| `DEFAULT_VALIDATOR_IDENTITY` | fixed pubkey (test build uses a different fixed pubkey under `unit_test_config`) | fallback `authority` when `delegate` is called with `validator: None` |
| `BROADCAST_IDENTITY` | `"Broadcast1111111111111111111111111111111111"` | marks an account as always-delegatable/undelegatable to validators (safety note in source: such accounts can't be committed or delegated, so treating it as always-delegatable is safe) |
| `RENT_EXCEPTION_ZERO_BYTES_LAMPORTS` | `890880` | lamports transferred to make a zero-data delegated account rent-exempt |
| `BPF_LOADER_UPGRADEABLE_ID`, `DELEGATION_PROGRAM_DATA_ID` | derived constants | used to read the delegation program's own upgrade authority (admin gate) for slow-path admin instructions |

## State structs (`dlp-api/src/state/`)

Discriminator: all state accounts are prefixed with an 8-byte `AccountDiscriminator`
(`state/utils/discriminator.rs`) before the struct payload.

### Zero-copy / `#[repr(C)] Pod` (fixed-size — maps cleanly to naclac `#[component]` under `pinocchio`)

**`DelegationRecord`** (`state/delegation_record.rs`) — the source of truth for who owns/controls
a delegation.
| Field | Type | Meaning |
|---|---|---|
| `authority` | `Pubkey` | the validator allowed to commit/finalize/undelegate |
| `owner` | `Pubkey` | the original owning program of the delegated account |
| `delegation_slot` | `u64` | slot at which delegation was created |
| `lamports` | `u64` | lamports at time of delegation / last finalize (tracked separately since the account can receive lamports while delegated) |
| `commit_frequency_ms` | `u64` | expected state-update cadence |

**`CommitRecord`** (`state/commit_record.rs`) — transient, one per pending commit.
| Field | Type | Meaning |
|---|---|---|
| `identity` | `Pubkey` | validator that made the commit |
| `account` | `Pubkey` | the delegated account this commit is for |
| `nonce` | `u64` | sequential commit id (must be `last_commit_id + 1`) |
| `lamports` | `u64` | committed lamports snapshot |

**`UndelegationRequest`** (`state/undelegation_request.rs`) — optional, owner-program-initiated
undelegation request.
| Field | Type | Meaning |
|---|---|---|
| `delegated_account` | `Pubkey` | which account this request is for (informational — validated by PDA seeds, not this field) |
| `expires_at_slot` | `u64` | first slot at which timeout rollback is allowed |

### Hand-written variable-length Borsh (NOT naclac `#[component]`-compatible under `pinocchio` — plan as raw `AccountInfo` + manual Borsh)

**`DelegationMetadata`** (`state/delegation_metadata.rs`)
| Field | Type | Meaning |
|---|---|---|
| `last_commit_id` | `u64` | latest finalized commit id |
| `undelegation_requester` | `UndelegationRequester` enum (`None`/`Validator`/`OwnerProgram`, `#[repr(u8)]`) | who has requested undelegation, if anyone |
| `seeds` | `Vec<Vec<u8>>` | the delegated account's original PDA seeds — needed to reopen it under the owner program on undelegate |
| `rent_payer` | `Pubkey` | who paid for the delegation record/metadata rent, and who gets reimbursed on close |

Note: `DelegationMetadataFast` (same file) is a raw-pointer accessor for `last_commit_id` and
`undelegation_requester` only (fixed-offset fields at the front of the struct) — an optimization
to avoid full Borsh deserialization when only those two fields are needed. `seeds` and
`rent_payer` are NOT accessible via the fast accessor. Worth replicating this split in naclac if
we care about matching CU, otherwise a plain manual Borsh load is simpler and should be the
default; only add the fast accessor if profiling shows it matters.

**`ProgramConfig`** (`state/program_config.rs`)
| Field | Type | Meaning |
|---|---|---|
| `approved_validators` | `BTreeSet<Pubkey>` | per-consumer-program validator whitelist |

`size_with_discriminator() = 8 + 4 + 32 * len(approved_validators)`.

### No dedicated state struct at all (plain lamport-holding accounts)

Confirmed empirically (slow-path inventory) — these are created with a small fixed `space` (8 or
0 bytes) that is never read as a struct, no discriminator, pure lamport containers:

- **Protocol fees vault** (`"fees-vault"`, global singleton, 8 bytes)
- **Validator fees vault** (`"v-fees-vault", validator`, 8 bytes) — its mere *existence*, owned
  by the delegation program, is used everywhere as the "is this a registered/whitelisted
  validator" flag (`load_initialized_validator_fees_vault`)
- **Magic fee vault** (`"magic-fee-vault", validator`, 8 bytes) — later delegated into the
  ephemeral rollup as a validator-owned fee escrow
- **Ephemeral balance** (`"balance", payer, [index]`, 0 bytes initially) — a prepaid-SOL PDA,
  System-Program-owned until delegated

## Errors (`dlp-api/src/error.rs`)

56 variants in `DlpError` (`#[repr(u32)]`, values 0–55, plus `InfallibleError = 100`), converted
to `ProgramError::Custom(e as u32)`. Full enum should be ported verbatim (values matter if any
off-chain tooling matches on numeric codes) — see the source file directly, not reproduced in
full here since it's a straight 1:1 enum port with no logic attached. Groups, by naming pattern:

- Delegation/commit/undelegate flow control: `InvalidAuthority`, `NotUndelegatable`,
  `InvalidDelegatedAccount`, `InvalidDelegatedState`, `AlreadyUndelegated`, `NonceOutOfOrder`,
  `OwnerRequestedUndelegation`, `MissingUndelegationRequest`.
- Per-PDA-type "invalid seeds / invalid owner / already initialized / immutable" quadruplets for
  each of: commit state, commit record, delegation record, delegation metadata, undelegate
  buffer, undelegation request (24 variants, mechanical).
- CPI/settlement integrity: `InvalidAccountDataAfterCPI`, `InvalidValidatorBalanceAfterCPI`,
  `InvalidReimbursementAccount`, `InvalidReimbursementAddressForDelegationRent`.
- Whitelisting: `InvalidWhitelistProgramConfig`, `Unauthorized`, `InvalidAuthorityForProgram`.
- Undelegation-request/rollback flow: `InvalidUndelegationRequest`,
  `RequestUndelegationOnCurveAccount`, `UndelegationRequestTimeoutTooShort`,
  `UndelegationRequestNotExpired`, `InvalidPendingCommitState`, `RollbackCommitIdMismatch`.
- Arithmetic/diff/misc: `Overflow`, `TooManySeeds`, `InvalidDiff`, `InvalidDiffAlignment`,
  `MergeDiffError`, `InvalidDataLength`, `InvalidDiscriminator`, `InvalidDelegationRecordData`,
  `TooManyAccountKeys`, `DelegationToSystemProgramNotAllowed`, `InsufficientRent`.
- Two string constants (`INVALID_ESCROW_PDA`, `INVALID_ESCROW_OWNER`) used only as log messages
  in `call_handler`/`call_handler_v2`, not as distinct error codes — they wrap generic
  `ProgramError::InvalidSeeds`/`InvalidAccountOwner`.

Naclac port: reproduce every variant and its exact discriminant value; do not renumber or drop
unused-looking ones (auditability against the original matters more than tidiness here).
