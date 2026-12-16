# Slow-path instructions — fee vaults, whitelist, call handlers

Source: `src/processor/*.rs` (not `fast/`), dispatched from `slow_process_instruction` in
`src/lib.rs`, where they run on plain `solana_program::AccountInfo`. **naclac port note:** per
`delegation-01-overview.md`'s "Pinocchio-only" decision, these are ported onto naclac's
`pinocchio` feature like everything else, not mirrored onto naclac's `solana` feature — naclac
can't compile both in one crate anyway. The one adjustment this requires: `load_program_upgrade_authority`
(used by §2, §5, §10, §11 below) relies on `solana_program`'s bincode-deserialized
`UpgradeableLoaderState`, which isn't available under Pinocchio. Replace it with the manual
Loader-v3 byte-layout parse that the source itself already uses in the fast-path
`undelegate_confined_account` admin check (byte 0 = variant tag, offset 12 = `Option::Some` tag,
next 32 bytes = upgrade-authority pubkey) — same logic, just reused across all five
authority-checking instructions instead of written once.

Shared helpers (`src/processor/utils/loaders.rs`, `utils/pda.rs`), described here as they behave
in the source (naclac port implements equivalent behavior on `pinocchio::AccountView` instead of
`solana_program::AccountInfo`):

- `load_signer(info)` → `MissingRequiredSignature` if not signer.
- `load_program(info,id)` → `IncorrectProgramId` / `InvalidAccountData` (not executable).
- `load_pda(info,seeds,program_id,writable,label)` → seed check (`InvalidSeeds`) + writable check
  (`Immutable`). **Does not check owner/init state.**
- `load_uninitialized_pda` = `load_pda` + owner must be System (`InvalidAccountOwner`) + data
  empty (`AccountAlreadyInitialized`).
- `load_initialized_pda` = `load_pda` + owner must equal `program_id` (`InvalidAccountOwner`).
- `load_initialized_protocol_fees_vault(vault,writable)` = `load_initialized_pda` on
  `[b"fees-vault"]`.
- `load_initialized_validator_fees_vault(validator,vault,writable)`: re-derives the PDA and
  compares (else `DlpError::InvalidAuthority`), then `load_initialized_pda` on
  `[b"v-fees-vault", validator]`. **Does not itself require `validator` to be a signer** —
  callers must add that separately.
- `load_program_upgrade_authority(program,program_data)`: derives the BPF-Upgradeable
  `ProgramData` PDA for `program`, verifies the passed account matches, deserializes it
  (bincode), returns `Option<Pubkey>` (`None` if the program has no upgrade authority, i.e. is
  frozen). Under `unit_test_config`, short-circuits to a fixed test identity when
  `program == crate::ID`.
- `create_pda`: if 0 lamports, `create_account` CPI signed with seeds; else transfers the rent
  shortfall then `allocate`+`assign`, both signed.
- `resize_pda(payer,pda,system_program,new_size)`: unsigned `transfer` for the rent shortfall,
  then `pda.resize(new_size)`.
- `close_pda(target,destination)`: moves all lamports, zeroes, assigns to System, resizes to 0.

Only `PROTOCOL_FEES_PERCENTAGE` (10%) from `consts.rs` is used by this group; the others
(`RENT_FEES_PERCENTAGE`, `COMMIT_FEE_LAMPORTS`, `SESSION_FEE_LAMPORTS`) belong to the fast-path
undelegate-cleanup flow only.

---

## 1. `init_magic_fee_vault` (disc 24)

**Accounts (5):** `payer(signer)`, `validator(signer)`, `validator_fees_vault(readonly, must be
initialized — proves validator is registered)`, `magic_fee_vault(writable, uninit PDA
[b"magic-fee-vault", validator])`, `system_program`.

**Args:** none.

**Checks:** both signers; system program valid; `validator_fees_vault` initialized (registration
proof); `magic_fee_vault` uninitialized PDA.

**State mutation:** `create_pda(magic_fee_vault, owner=crate::id(), space=8, seeds, payer)` —
8 zero bytes, no struct, purely a lamport container.

**Business logic:** the "magic fee vault" is a per-validator PDA, separate from the validator
fees vault, that later gets *delegated* (§8) into the ephemeral rollup as an in-session
fee-debitable escrow. Anyone may pay (`payer` ≠ `validator` allowed); gate is just "validator
must already be registered."

---

## 2. `init_validator_fees_vault` (disc 6)

**Accounts (6):** `payer(signer)`, `admin(signer)`, `delegation_program_data`,
`validator_identity`, `validator_fees_vault(writable, uninit PDA [b"v-fees-vault",
validator_identity])`, `system_program`.
(Doc comment in source lists a different order than the actual destructuring — code is ground
truth: `[payer, admin, delegation_program_data, validator_identity, validator_fees_vault,
system_program]`.)

**Checks:** both signers; `delegation_program_data` resolves the delegation program's own
upgrade authority (`Unauthorized` if none); `admin == that authority` else `Unauthorized`;
`validator_fees_vault` uninitialized PDA.

**State mutation:** `create_pda(validator_fees_vault, owner=crate::id(), space=8, ..., payer)`.

**Business logic — the global validator registry gate:** only the delegation program's own
upgrade authority (MagicBlock's admin) can register a validator. The vault's mere existence is
used everywhere else (`load_initialized_validator_fees_vault`) as "is this validator
registered." This is distinct from per-program whitelisting (§5) — this is the **global** gate,
that's the **per-consumer-program** gate.

---

## 3. `init_protocol_fees_vault` (disc 5)

**Accounts (3):** `payer(signer, permissionless — anyone may call)`,
`protocol_fees_vault(writable, uninit PDA [b"fees-vault"], global singleton)`, `system_program`.

**Checks:** signer, system program, uninitialized PDA.

**State mutation:** `create_pda(protocol_fees_vault, owner=crate::id(), space=8, ..., payer)`.

**Business logic:** intentionally permissionless (source comment confirms) since it holds no
privileged state — just accumulates the protocol's 10% cut from every `validator_claim_fees`
call (§4).

---

## 4. `validator_claim_fees` (disc 7)

**Accounts (3):** `validator(signer)`, `fees_vault(writable, protocol, initialized)`,
`validator_fees_vault(writable, initialized — also re-verifies PDA-for-validator, else
`InvalidAuthority`)`.

**Args** `ValidatorClaimFeesArgs`: `amount: Option<u64>` — `None` claims everything above the
8-byte rent-exempt minimum.

**Checks:**
1. Signer; both vaults initialized.
2. `min_rent = Rent::minimum_balance(8)`.
3. `amount = args.amount.unwrap_or(validator_fees_vault.lamports() - min_rent)` — **unchecked
   subtraction; underflows/panics if `args.amount` is `None` and the vault somehow holds less
   than `min_rent`** (shouldn't happen in practice but not a saturating op — naclac port should
   decide whether to make this checked/saturating explicitly, see open-questions doc).
4. `validator_fees_vault.lamports() - min_rent < amount` → `InsufficientFunds` (same unchecked
   subtraction caveat).

**State mutation / fee split (direct lamport manipulation, no CPI):**
- `protocol_fees = amount * 10 / 100` (integer division, truncates).
- `remaining = amount.saturating_sub(protocol_fees)`.
- `fees_vault += protocol_fees` (checked_add, `DlpError::Overflow`).
- `validator_fees_vault -= amount` (checked_sub, `InsufficientFunds`).
- `validator += remaining` (checked_add, `DlpError::Overflow`).

Net: `amount` leaves the validator vault, 10% to the protocol vault, 90% straight to the
validator's own lamport balance (not a separate reimbursement account).

---

## 5. `whitelist_validator_for_program` (disc 8)

**Accounts (7):** `authority(signer)`, `validator_identity`, `program`, `program_data` (`program`'s
own `ProgramData` PDA), `delegation_program_data` (delegation program's own), `program_config_account
(writable, PDA [b"p-conf", program] — may be uninitialized or already delegation-owned)`,
`system_program`.

**Args** `WhitelistValidatorForProgramArgs`: `insert: bool`.

**Checks:**
1. `authority` signer.
2. **Authority validation** — passes if `authority` equals *either* the delegation program's
   global admin *or* `program`'s own upgrade authority (short-circuit `||`, so if the global-admin
   check succeeds, `program`'s upgrade authority is never separately validated beyond the
   `program_data` account's own PDA-derivation check performed inside
   `load_program_upgrade_authority`). Else `Unauthorized`.
3. `program_config_account`: seed+writable check only (`load_pda`, not `load_initialized_pda`) —
   deliberately no owner/init requirement, since this account may legitimately be uninitialized
   on first use.

**State mutation:**
- If currently System-owned: create it at `space=0` with an empty `ProgramConfig::default()`.
  Else: deserialize the existing `ProgramConfig` (discriminator-checked).
- `insert=true` → add `validator_identity` to `approved_validators`; `false` → remove.
- `resize_pda(authority, program_config_account, system_program, new_size)` where
  `new_size = 8 + 4 + 32*len` — `authority` pays any rent shortfall (there's no separate `payer`
  account in this instruction; `authority` doubles as payer for both creation and resize).
- Re-serialize and write back.

**Business logic:** `ProgramConfig` (`BTreeSet<Pubkey>` for deterministic ordering) is the
**per-consumer-program** validator whitelist consulted by the fast-path commit checks (§3 in the
core-instructions doc, step 8). Editable by either the global admin or the target program's own
upgrade authority — self-service governance with an admin override.

---

## 6. `top_up_ephemeral_balance` (disc 9)

**Accounts (4):** `payer(signer,writable)`, `pubkey` (arbitrary, seeds the balance PDA — need not
sign or equal payer), `ephemeral_balance_account(writable, PDA [b"balance", pubkey, [index]],
may be uninitialized)`, `system_program`.

**Args** `TopUpEphemeralBalanceArgs`: `amount: u64`, `index: u8`.

**Checks:** signer, system program, seed+writable check on the balance PDA (no owner
requirement — may be re-topped after creation).

**State mutation:**
- If System-owned: `create_pda(ephemeral_balance_account, owner=SYSTEM_PROGRAM (not
  crate::id()!), space=0, ..., payer)` — stays System-owned, this call just brings it into
  existence with a nonzero rent-exempt balance.
- If `amount > 0`: plain (unsigned) `system::transfer(payer → ephemeral_balance_account, amount)`.

**Business logic:** an "ephemeral balance" is a per-`(pubkey, index)` prepaid-SOL PDA (up to 256
per pubkey via `index`), meant to later be delegated (§7) into the ephemeral rollup as a
spendable escrow, and eventually closed to reclaim unused lamports (§9).

---

## 7. `delegate_ephemeral_balance` (disc 10)

**Accounts (8):** `payer(signer,writable)` — **note: the doc comment says non-signer, but the
code actually requires `payer` to sign too; code is ground truth**, `pubkey(signer)` (the
"delegatee" the balance PDA is derived from), `ephemeral_balance_account(writable, manually
re-derived and compared, `InvalidSeeds` on mismatch)`, `delegate_buffer(writable, forwarded)`,
`delegation_record(writable, forwarded)`, `delegation_metadata(writable, forwarded)`,
`system_program`, `delegation_program(must equal crate::id(), executable)`.

**Args** `DelegateEphemeralBalanceArgs`: `delegate_args: DelegateArgs` (caller-supplied, but its
`seeds` field is **overwritten** by the handler, so the caller cannot spoof a different
delegation), `index: u8`.

**Logic:**
1. `args.delegate_args.seeds = [b"balance", pubkey, [index]]` (forced, not caller's value).
2. Self-CPI #1: `system::assign(ephemeral_balance_account, crate::id())`, signed with the
   ephemeral-balance PDA's own seeds — reassigns it from System to the delegation program.
3. Self-CPI #2: builds an inner `Delegate` instruction (8-byte discriminator + Borsh args),
   invoked via `invoke_signed` targeting `crate::id()` itself, signed by the ephemeral-balance
   PDA's derived authority (so that PDA appears as a "signer" in the inner call despite having no
   real keypair) — this is exactly the generic fast-path `delegate` instruction (§1 in the core
   doc), just invoked reflexively.

**Business logic:** wraps generic `Delegate` specifically for ephemeral-balance PDAs — forces
the delegation seeds to match the balance's own derivation (can't delegate "as" something else),
reassigns ownership, then invokes the standard flow via self-CPI.

---

## 8. `delegate_magic_fee_vault` (disc 25)

**Accounts (9):** `payer(signer,writable)`, `validator(signer)`, `validator_fees_vault(readonly,
initialized)`, `magic_fee_vault(writable, manually re-derived+compared, then must be initialized
i.e. owned by delegation program)`, `delegate_buffer`, `delegation_record`, `delegation_metadata`
(all writable, forwarded), `system_program`, `delegation_program`.

**Args:** none — the delegate args are built internally.

**Logic:**
1. Constructs `DelegateArgs{commit_frequency_ms:0, seeds:[[b"magic-fee-vault", validator]],
   validator: Some(validator)}` — **unlike the ephemeral-balance flow, `validator` is pinned to
   the caller**, so a magic fee vault can only ever be delegated to its own owning validator, not
   "any validator" or a different one.
2. Self-CPI to the delegation program's own `Delegate` instruction, signed by the magic-fee-vault
   PDA's own seeds, with the "owner program" slot in the inner instruction filled by
   `crate::id()` itself (since the magic fee vault's true owner-of-record is the delegation
   program).

**Business logic:** activates the magic fee vault for in-session fee debits by its validator,
`commit_frequency_ms=0` (no periodic auto-commit).

---

## 9. `close_ephemeral_balance` (disc 11)

**Accounts (3):** `payer(signer)`, `ephemeral_balance_account(writable, PDA [b"balance", payer,
[index]], must currently be System-owned — i.e. never delegated, or already undelegated)`,
`system_program` (forwarded but **not** validated with `load_program` here, unlike other
handlers).

**Args:** just the raw first byte of instruction data as `index: u8` (`InvalidInstructionData`
if data is empty) — **not** a Borsh struct.

**Checks:** signer, seed+writable, and manually `owner != System` → `InvalidAccountOwner` (must
not be delegated).

**State mutation:** if `amount == 0`, no-op return. Else `invoke_signed` `system::transfer(
ephemeral_balance_account → payer, full amount)`, signed with the PDA's own seeds — drains to
zero (no explicit `assign`/`resize`, draining to 0 lamports is the entire "close" here since it's
a System-owned account).

---

## 10. `protocol_claim_fees` (disc 12)

**Accounts (3):** `admin(signer)`, `fees_vault(writable, protocol, initialized)`,
`delegation_program_data`.

**Checks:** signer; `admin == delegation program's upgrade authority` (via
`load_program_upgrade_authority`), else `Unauthorized`; `fees_vault.lamports() >=
min_rent(8 bytes)` else `InsufficientFunds`.

**State mutation (direct lamport manipulation, no CPI):** `amount = fees_vault.lamports() -
min_rent` (claims everything above rent-exempt floor, no partial-amount arg unlike
`validator_claim_fees`); `fees_vault -= amount` (checked_sub); `admin += amount` (checked_add,
**note: uses the generic `ProgramError::ArithmeticOverflow`, not `DlpError::Overflow`** —
inconsistent with `validator_claim_fees`, worth normalizing in the naclac port or flagging as a
deliberate 1:1 replication choice — see open-questions doc).

**Business logic:** admin sweeps the entire accumulated protocol fee pool down to the rent floor.

---

## 11. `close_validator_fees_vault` (disc 14)

**Accounts (5):** `payer(signer, unused beyond being a signer)`, `admin(signer)`,
`delegation_program_data`, `validator_identity`, `validator_fees_vault(writable, initialized PDA
[b"v-fees-vault", validator_identity])`.

**Checks:** both signers; `admin == delegation program's upgrade authority` else `Unauthorized`;
vault initialized.

**State mutation:** `close_pda(validator_fees_vault, destination=validator_identity)` — **all
lamports, including any un-swept fee balance, go to the validator identity itself**, not to
`admin` or `payer`.

**Business logic:** de-whitelists a validator globally by destroying the vault whose mere
existence is the registration proof used everywhere. After this, the validator can no longer
init/delegate a magic fee vault, call `call_handler[_v2]`, or claim fees.

---

## 12. `call_handler` (disc 15)

**Accounts:** 5 fixed + variable-length `other_accounts` tail: `validator(signer)`,
`validator_fees_vault(writable, initialized — registration proof)`, `destination_program`
(**arbitrary, caller-controlled CPI target**), `escrow_authority_account` (arbitrary, seeds the
escrow), `escrow_account(writable, PDA [b"balance", escrow_authority_account, [escrow_index]],
must be System-owned — i.e. not currently delegated)`, then `other_accounts[5..]` forwarded to
the CPI.

**Args** `CallHandlerArgs`: `escrow_index: u8`, `data: Vec<u8>` — **`data` becomes the entire
instruction data sent to `destination_program`, fully caller-controlled, no whitelisting of
allowed inner instructions.**

**Checks:** signer; `validator_fees_vault` initialized (writable); escrow PDA seed-derived
correctly and confirmed System-owned (not delegated).

**CPI construction (the actual security-relevant logic):**
1. Take `other_accounts`, append `[escrow_authority_account, escrow_account]`, **filter out any
   account whose key equals `validator`'s** (silent dedup, not an error).
2. Build `AccountMeta` for each: `is_writable` taken verbatim from the account's outer-transaction
   writable flag (caller-controlled per account); `is_signer` forced `true` **only** for the
   escrow account, `false` for everything else regardless of their actual outer-transaction
   signer status — so a real signer among `other_accounts` does *not* propagate signer status
   into the inner CPI; only the escrow PDA can sign, via its derived authority.
3. `invoke_signed` to `destination_program` with the caller-supplied `data`, signed only by the
   escrow PDA's seeds.

**Business logic — this is an intentionally generic, largely unrestricted CPI relay.** The only
gates are "caller is a registered validator" and "the escrow PDA is correctly derived and not
already delegated." There is **no check on `destination_program`'s identity, no check on `data`
content, no restriction on which other accounts can be included.** Trust model: only a
whitelisted validator can trigger it, and only the escrow PDA (never the validator itself, never
an arbitrary outer-transaction signer) gets signing authority inside the relayed call. **This is
the single largest attack-surface instruction in the program and needs explicit sign-off in the
naclac security-considerations doc before porting — see delegation-05.**

---

## 13. `call_handler_v2` (disc 20)

Identical to `call_handler` (§12) with one addition: an extra `source_program` account (index 3,
shifting `escrow_authority_account`/`escrow_account` down by one), which is **read but never
validated** — no `load_program`, no relation check to anything. It's injected into the forwarded
CPI account list (after `other_accounts`, before `escrow_authority_account`/`escrow_account`),
same filter/signer rules as v1 (never treated as a signer). Purely contextual/informational for
the destination program (e.g. identifying a cross-program/multi-hop call origin) — adds no new
authorization.

---

## State/structs referenced here

- `ProgramConfig` (`dlp-api/src/state/program_config.rs`) — see `delegation-02-accounts-and-state.md`.
- **No dedicated state struct exists** for protocol fees vault, validator fees vault, magic fee
  vault, or ephemeral balance — confirmed empirically: all are created with `space=8` (fee
  vaults) or `space=0` (ephemeral balance), no discriminator, no struct ever read from their
  bytes. They are pure lamport containers whose PDA *address* (and, for validator/magic vaults,
  ownership by the delegation program) is the entire "state." Naclac plan: these should be
  `AccountInfo`-only, never `#[component]`.
