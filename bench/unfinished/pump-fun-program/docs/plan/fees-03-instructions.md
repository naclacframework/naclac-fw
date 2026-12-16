# Pump Fees Program — Instructions

Source: `pump_fees.json` IDL `instructions` array, read in full (all 29 instructions). Discriminators are the
Anchor 8-byte sighash exactly as given in the IDL (decimal byte arrays, shown here also in the order given — no
recomputation). Account tables list every account **in IDL order** (order matters for raw `AccountMeta` construction).
`W`=writable, `S`=signer, `PDA`=derived (seeds shown), `Rel`=`relations` constraint (must equal the named sibling
account's field of the same name), `Opt`=optional account (IDL `"optional": true`).

Event-authority/self-CPI plumbing (`event_authority` PDA seeds `[b"__event_authority"]`, plus a trailing `program`
account) appears on almost every instruction; it is Anchor's standard `emit_cpi!` boilerplate and is called out
once here rather than re-explained per instruction.

---

## `claim_social_fee_pda`

Discriminator: `[225, 21, 251, 133, 161, 30, 199, 226]` — **legacy / SOL-only variant**, superseded by `_v2` below
for non-native quote mints (still present and presumably still callable; not marked deprecated in the IDL, though
error 6023 `DeprecatedInstruction` exists in the error table and may apply here — see open questions).

| # | Account | W | S | PDA / Rel |
|---|---|---|---|---|
| 1 | `recipient` | W | | Claim destination |
| 2 | `social_fee_pda` | W | | Target `SocialFeePda` (seed composition not given in IDL — see `fees-02`) |
| 3 | `fee_program_global` | | | PDA `[b"fee-program-global"]` |
| 4 | `social_claim_authority` | | S | Rel: must equal `fee_program_global.social_claim_authority` |
| 5 | `event_authority` | | | PDA `[b"__event_authority"]` |
| 6 | `program` | | | self |

Args: `user_id: string`, `platform: u8`. Returns: `Option<SocialFeePdaClaimed>`.

Description: pays out accrued social-fee balance (native/legacy quote) from `social_fee_pda` to `recipient`.
Requires the admin-controlled `social_claim_authority` to co-sign — i.e. **not** permissionless; a centralized party
authorizes every claim. `[inferred]` Likely enforces `FeeProgramGlobal.claim_rate_limit` between successive claims
per the `ClaimRateLimitExceeded` error, though the exact interval logic is not shown.

---

## `claim_social_fee_pda_v2`

Discriminator: `[17, 77, 240, 134, 58, 188, 53, 149]`

| # | Account | W | S | PDA / Rel |
|---|---|---|---|---|
| 1 | `recipient` | W | | |
| 2 | `social_fee_pda` | W | | |
| 3 | `quote_mint` | W | | docs: "Quote mint for claim" |
| 4 | `associated_social_fee_pda` | W | | ATA: owner=`social_fee_pda`, mint=`quote_mint`, program=`quote_token_program` |
| 5 | `associated_recipient` | W | | ATA: owner=`recipient`, mint=`quote_mint`, program=`quote_token_program` |
| 6 | `quote_token_program` | | | |
| 7 | `associated_token_program` | | | `= ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL` |
| 8 | `fee_program_global` | | | PDA `[b"fee-program-global"]` |
| 9 | `social_claim_authority` | | S | Rel: `fee_program_global.social_claim_authority` |
| 10 | `system_program` | | | `= 11111111111111111111111111111111` |
| 11 | `event_authority` | | | |
| 12 | `program` | | | |

Args: `user_id: string`, `platform: u8`. Returns: `Option<SocialFeePdaClaimed>`.

Description: same as v1 but generalized to any SPL token quote mint (not just native SOL) via explicit ATA
plumbing, and adds `system_program` (needed if an ATA must be created). Both variants require
`social_claim_authority` co-signature — permissioned claim.

---

## `crank_donation_fee_pda`

Discriminator: `[220, 10, 189, 167, 169, 17, 25, 69]`

| # | Account | W | S | PDA / Rel |
|---|---|---|---|---|
| 1 | `event_authority` | | | |
| 2 | `program` | | | `address = pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ` |
| 3 | `payer` | W | S | "Pays rent when [temp_wsol_token_account] is created (init_if_needed); receives rent when it is closed after the relay CPI" |
| 4 | `system_program` | | | |
| 5 | `token_program` | | | `= TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA` |
| 6 | `associated_token_program` | | | |
| 7 | `rent` | | | `= SysvarRent111111111111111111111111111111111` |
| 8 | `fee_program_global` | | | |
| 9 | `donation_fee_pda` | W | | PDA `[b"donation-fee-pda", donation_fee_pda.base_mint, donation_fee_pda.config_id]` — **re-derived from the account's own stored data**, not from caller-supplied `base_mint`/`config_id` args |
| 10 | `quote_mint` | W | | docs: "Quote mint from donation fee pda" |
| 11 | `donation_fee_pda_ata` | W | | ATA: owner=`donation_fee_pda`, mint=`quote_mint`, program=SPL Token — "WSOL ATA owned by donation_fee_pda" |
| 12 | `donation_relay_program` | | | `= RLAYHr9TRFcKB2ubYQhspcnXiaGpaVzNQvHytt47RZu` |
| 13 | `donation_relay_event_authority` | | | opaque/unchecked in IDL |
| 14 | `mint_whitelist` | | | opaque/unchecked in IDL; seed constant `MINT_WHITELIST_V1 = b"mint_whitelist_v1"` |
| 15 | `epoch_tracker` | W | | opaque/unchecked in IDL; seed constant `EPOCH_TRACKER_V1 = b"epoch_tracker_v1"` |
| 16 | `debouncer` | W | | opaque/unchecked in IDL; seed constant `DEBOUNCER_V1 = b"debouncer_v1"` |
| 17 | `debouncer_ata` | W | | opaque/unchecked in IDL |

Args: none.

Description: `[inferred]` drains `donation_fee_pda_ata` by CPI-ing into the external donation relay program (using
instruction-discriminator constant `IX_DONATE_PUBKEY_CONFIG_ID_WITH_PAYER_V1`), gated by a "mint whitelist" account
and rate-limited/debounced via `epoch_tracker`/`debouncer` (a "crank" = permissionless, callable by any `payer`, but
throttled so it cannot be spammed). Likely creates a `temp_wsol_token_account` on the fly (per the `payer` doc
comment) as an intermediate hop for the relay CPI, then closes it, refunding rent to `payer`.

---

## `create_donation_fee_pda`

Discriminator: `[244, 139, 16, 88, 14, 255, 122, 26]`

| # | Account | W | S | PDA / Rel |
|---|---|---|---|---|
| 1 | `event_authority` | | | |
| 2 | `program` | | | `address = pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ` |
| 3 | `payer` | W | S | |
| 4 | `system_program` | | | |
| 5 | `fee_program_global` | | | |
| 6 | `donation_fee_pda` | W | | PDA `[b"donation-fee-pda", base_mint, config_id]` |
| 7 | `config_id` | | | caller-supplied account whose pubkey becomes the stored `config_id` (distinguishes campaigns per `base_mint`) |
| 8 | `base_mint` | | | |
| 9 | `bonding_curve` | | | PDA `[b"bonding-curve", base_mint]` under `pump` program (`6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P`) |
| 10 | `pool` | | | plain account, not `pda`-typed in IDL (likely the AMM pool if graduated; passed unchecked/optional-by-convention) |
| 11 | `sharing_config` | | | PDA `[b"sharing-config", base_mint]`; docs note: "(derived from `[SHARING_CONFIG_SEED, base_mint]`)" |

Args: none.

Description: `[inferred]` creates a new `DonationFeePda` escrow for a `(base_mint, config_id)` pair. Reads
`bonding_curve`, `pool`, and `sharing_config` presumably to validate the mint is a real pump coin and/or to
determine its current creator, but no explicit validation logic is visible from the IDL alone.

---

## `create_fee_sharing_config`

Discriminator: `[195, 78, 86, 76, 111, 52, 251, 213]`. IDL doc: "Create Fee Sharing Config".

| # | Account | W | S | PDA / Rel |
|---|---|---|---|---|
| 1 | `event_authority` | | | |
| 2 | `program` | | | |
| 3 | `payer` | W | S | Per `CREATOR_FEE_SHARING.md`: must be `global.admin_set_creator_authority` or the coin creator |
| 4 | `global` | | | PDA `[b"global"]` under `pump` program |
| 5 | `mint` | | | Base token mint |
| 6 | `sharing_config` | W | | PDA `[b"sharing-config", mint]`; allocates up to `SharingConfig::MAX_SIZE` (1024 bytes per docs); "calling twice is a no-op" |
| 7 | `system_program` | | | |
| 8 | `bonding_curve` | W | | PDA `[b"bonding-curve", mint]` under `pump`; mutated via CPI into `pump::migrate_bonding_curve_creator` |
| 9 | `pump_program` | | | `address = 6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` |
| 10 | `pump_event_authority` | | | PDA `[b"__event_authority"]` under `pump` |
| 11 | `pool` | W | | **Optional**; required if the coin has graduated |
| 12 | `pump_amm_program` | | | **Optional**; `address = pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA`; required if `pool` set |
| 13 | `pump_amm_event_authority` | | | **Optional**; PDA `[b"__event_authority"]` under `pump_amm`; required if `pool` set |

Args: none.

Description: opts a coin into multi-recipient fee sharing. Creates `sharing_config` with initial shareholder
`[(creator, 10_000)]`, then CPIs into `pump` (and `pump_amm` if graduated) to repoint the creator-fee-vault authority
seed (`bonding_curve.creator` / `pool.coin_creator`) at the `sharing_config` PDA instead of a wallet. Callable by
either the global `admin_set_creator_authority` or the current coin creator.

---

## `create_social_fee_pda`

Discriminator: `[144, 224, 59, 211, 78, 248, 202, 220]`

| # | Account | W | S | PDA / Rel |
|---|---|---|---|---|
| 1 | `payer` | W | S | |
| 2 | `social_fee_pda` | W | | plain account (seed composition not shown — see open questions) |
| 3 | `system_program` | | | |
| 4 | `fee_program_global` | | | |
| 5 | `event_authority` | | | |
| 6 | `program` | | | |

Args: `user_id: string`, `platform: u8`.

Description: initializes a new `SocialFeePda` for a given `(user_id, platform)` pair, paid for by `payer`
(permissionless creation — no authority check visible in the account list).

---

## `extend_fee_config`

Discriminator: `[68, 179, 244, 90, 173, 56, 17, 217]`. IDL doc: "Realloc the fee_config PDA to
`[FeeConfig::CURRENT_SIZE]` (signer pays rent delta)."

| # | Account | W | S | PDA / Rel |
|---|---|---|---|---|
| 1 | `fee_config` | W | | PDA `[b"fee_config", config_program_id]` |
| 2 | `user` | | S | Pays the rent delta; no relation/ownership check shown, so **any signer** may pay to extend the account |
| 3 | `config_program_id` | | | Caller-supplied program id used as PDA seed |
| 4 | `system_program` | | | |
| 5 | `event_authority` | | | |
| 6 | `program` | | | |

Args: none. Emits `ExtendFeeConfigEvent { fee_config, user, current_size, new_size, timestamp }`.

Description: reallocates `fee_config` up to its current expected on-chain size, permissionlessly, funded by
whichever signer submits the transaction — a standard "grow this account so new fields deserialize with defaults"
migration instruction (mirrors the bonding-curve/pool `extendAccount` pattern documented in
`PUMP_CREATOR_FEE_README.md`/`PUMP_SWAP_CREATOR_FEE_README.md`).

**Not implemented in the naclac reimplementation.** This instruction only exists because the real `FeeConfig` is a
Borsh `Vec<FeeTier>`-backed account that occupies space for only its current length, needing periodic realloc as
tiers are added. Our `FeeConfig` is a fixed-size zero-copy `#[component]` (`[FeeTier; MAX_FEE_TIERS]`, always 50
slots) that's already full-size the moment `initialize_fee_config` creates it — there is never anything to grow.
Decision (2026-07-23): skip this instruction entirely rather than implement a no-op stub.

---

## `get_fees`

Discriminator: `[231, 37, 126, 85, 207, 91, 63, 52]`. IDL doc: "Get Fees".

| # | Account | W | S | PDA / Rel |
|---|---|---|---|---|
| 1 | `fee_config` | | | PDA `[b"fee_config", config_program_id]` |
| 2 | `config_program_id` | | | |

Args: `is_pump_pool: bool`, `market_cap_lamports: u128`, `trade_size_lamports: u64`,
`is_new_quote_mint: OptionBool`. Returns: `Fees`.

Description: pure "view"-style instruction (only two accounts, no signer, no mutation) that computes and returns
the applicable `Fees` (lp/protocol/creator bps) for a given market cap / pool-canonicality / quote-mint-novelty
combination, by reading `fee_config` and running the same tier-search logic documented in
`fees-04-fee-math-and-formulas.md`. See `fees-01-overview.md` for the open question of whether `pump`/`pump_amm`
actually CPI into this instruction during live trades or merely replicate its logic. `trade_size_lamports` and
`is_new_quote_mint` are accepted as args but **no source material shows how they affect the returned `Fees`** — the
client-side reference implementation (`math/fees.rs`) does not use either parameter. Flagged in
`fees-06-open-questions.md`.

---

## `initialize_buyback`

Discriminator: `[250, 129, 236, 160, 227, 36, 103, 134]`

| # | Account | W | S | PDA / Rel |
|---|---|---|---|---|
| 1 | `payer` | W | S | |
| 2 | `buyback_vault` | W | | plain account (seed not given as `pda` type; inferred `[BUYBACK_VAULT_SEED, index]`) |
| 3 | `buyback_vault_ata` | W | | ATA: owner=`buyback_vault`, mint=`mint`, program=`token_program` |
| 4 | `system_program` | | | |
| 5 | `associated_token_program` | | | |
| 6 | `mint` | | | |
| 7 | `token_program` | | | |
| 8 | `event_authority` | | | |
| 9 | `program` | | | |

Args: `index: u8` (bounded 0..`MAX_BUYBACK_INDEX`=8, error `InvalidBuybackIndex` if out of range).

Description: creates one of up to 8 `BuybackVault` slots (per-mint, since `mint`/`buyback_vault_ata` are
mint-specific) plus its token ATA. No admin/authority check visible in the account list — permissionless creation,
same pattern as `create_social_fee_pda`.

---

## `initialize_fee_config`

Discriminator: `[62, 162, 20, 133, 121, 65, 145, 27]`. IDL doc: "Initialize FeeConfig admin".

| # | Account | W | S | PDA / Rel |
|---|---|---|---|---|
| 1 | `admin` | W | S | **Hardcoded address**: `8LWu7QM2dGR1G8nKDHthckea57bkCzXyBTAKPJUBDHo8` |
| 2 | `fee_config` | W | | PDA `[b"fee_config", config_program_id]` |
| 3 | `system_program` | | | |
| 4 | `config_program_id` | | | |
| 5 | `event_authority` | | | |
| 6 | `program` | | | |

Args: none. Emits `InitializeFeeConfigEvent { timestamp, admin, fee_config }`.

Description: one-time creation of a `FeeConfig` PDA for a given `config_program_id` (i.e. once for `pump`, once for
`pump_amm`), only callable by the single hardcoded admin pubkey baked into the IDL's `address` constraint on
`admin` — this is an Anchor-level static constraint the on-chain program itself enforces (`InvalidAdmin` error 6001
almost certainly backs this).

---

## `initialize_fee_program_global`

Discriminator: `[35, 215, 130, 84, 233, 56, 124, 167]`

| # | Account | W | S | PDA / Rel |
|---|---|---|---|---|
| 1 | `authority` | W | S | Rel: must equal `pump_global.authority` |
| 2 | `pump_global` | | | PDA `[b"global"]` under `pump` program |
| 3 | `fee_program_global` | W | | PDA `[b"fee-program-global"]` |
| 4 | `system_program` | | | |
| 5 | `event_authority` | | | |
| 6 | `program` | | | |

Args: `social_claim_authority: pubkey`, `disable_flags: u8`, `claim_rate_limit: u64`.

Description: one-time creation of the `FeeProgramGlobal` singleton. Gated by requiring the signer to be `pump`'s own
`Global.authority` — i.e. control of the fees-program's global config is bootstrapped from control of the bonding
curve program's global authority, not an independent hardcoded key (unlike `initialize_fee_config`).

---

## `reset_fee_sharing_config`

Discriminator: `[10, 2, 182, 95, 16, 127, 129, 186]`. IDL doc: "Reset Fee Sharing Config and distribute pending fees
first".

| # | Account | W | S | PDA / Rel |
|---|---|---|---|---|
| 1 | `new_admin` | | | |
| 2 | `event_authority` | | | |
| 3 | `program` | | | |
| 4 | `authority` | | S | Must equal `global.admin_set_creator_authority` — confirmed empirically (real `AnchorError NotAuthorized`), **not** `sharing_config.admin`; no `relations` array in the raw IDL because the check reads a field, not another account's key directly |
| 5 | `global` | | | PDA `[b"global"]` under `pump` |
| 6 | `mint` | | | Rel: `sharing_config` (must match `sharing_config.mint`) |
| 7 | `sharing_config` | W | | PDA `[b"sharing-config", mint]` |
| 8 | `bonding_curve` | | | PDA `[b"bonding-curve", mint]` under `pump` |
| 9 | `pump_creator_vault` | W | | PDA `[b"creator-vault", sharing_config]` under `pump` |
| 10 | `system_program` | | | |
| 11 | `pump_program` | | | |
| 12 | `pump_event_authority` | | | |
| 13 | `pump_amm_program` | | | `address = pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA` (**not marked optional** in this legacy variant, unlike `create_fee_sharing_config`) |
| 14 | `amm_event_authority` | | | PDA `[b"__event_authority"]` under `pump_amm` |
| 15 | `wsol_mint` | | | `= So11111111111111111111111111111111111111112` (hardcoded — **native-SOL-only**, no generic `quote_mint` account, unlike v2) |
| 16 | `token_program` | | | `= TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA` |
| 17 | `associated_token_program` | | | |
| 18 | `coin_creator_vault_authority` | W | | PDA `[b"creator_vault", sharing_config]` under `pump_amm` |
| 19 | `coin_creator_vault_ata` | W | | ATA: owner=`coin_creator_vault_authority`, mint=`wsol_mint`, program=`associated_token_program` |

Args: none. **Also requires `remaining_accounts`**: one entry per account in `sharing_config`'s *current*
shareholder list, in order, bare pubkeys only (WSOL path) — confirmed via real `AnchorError
NotEnoughRemainingAccounts (6013)` when omitted; the panic log leaked the real source path
`programs/pump-fees/src/instructions/fee_sharing/update_fee_shares.rs:177`, proving this instruction and
`update_fee_shares` share one handler for the payout logic below.

**Confirmed end-to-end behavior** (real bytecode, via `reference/fee-tier-probe/src/bin/probe11.rs` — see
`fees-06-open-questions.md` #15, not inferred):

1. CPIs into `pump_amm::transfer_creator_fees_to_pump`, sweeping `coin_creator_vault_ata` into `pump_creator_vault`.
2. CPIs into `pump::distribute_creator_fees`, paying `pump_creator_vault`'s full balance pro-rata to
   `remaining_accounts` (must match the *current* shareholder list).
3. Overwrites `sharing_config.admin = new_admin`, `sharing_config.shareholders = [(new_admin, 10_000)]` (single
   100%-share entry, discarding the prior list), leaves `admin_revoked` at `false`, and **bumps `version` from `1`
   to `2`** (undocumented anywhere prior to this probe — this is how a legacy v1 config becomes eligible for
   `update_fee_shares_v2`'s `version != 1` gate).
4. Emits `ResetFeeSharingConfigEvent { timestamp, mint, sharing_config, old_admin, old_shareholders, new_admin, new_shareholders, old_version, new_version }`.

Superseded by `reset_fee_sharing_config_v2` for non-native quote mints.

---

## `reset_fee_sharing_config_v2`

Discriminator: `[169, 245, 17, 209, 94, 91, 248, 128]`. Same IDL doc as v1.

Same overall shape as v1, with these differences:
- `authority` is `writable`; same `global.admin_set_creator_authority` authorization source as v1 (not
  independently re-probed for v2 specifically, but the shared-handler finding above makes it certain).
- Adds `pump_creator_vault_ata` (ATA: owner=`pump_creator_vault`, mint=`quote_mint`, program=`token_program`) between
  `pump_creator_vault` and `system_program`.
- Replaces the hardcoded `wsol_mint` account with a generic `quote_mint` account (any SPL mint, not just native SOL).
- `token_program` here has **no hardcoded `address` constraint** (generic, matches whatever `quote_mint` uses),
  unlike v1's hardcoded legacy-SPL-Token-only constraint.
- CPIs into `pump_amm::transfer_creator_fees_to_pump_v2` / `pump::distribute_creator_fees_v2` instead of the v1
  siblings; same `remaining_accounts` requirement, plus per-shareholder ATAs for non-native quotes (see
  `amm-02-instructions.md`).

Args: none. Same `remaining_accounts` requirement as v1.

Description: generalized (any-quote-mint) version of `reset_fee_sharing_config`, same confirmed mechanics.

---

## `revoke_fee_sharing_authority`

Discriminator: `[18, 233, 158, 39, 185, 207, 58, 104]`. IDL doc: "Revoke Fee Sharing Authority". **Accounts: `[]`,
Args: `[]`** — the instruction is declared in the IDL with a completely empty account list and no arguments.

Description: `[inferred]` Given the empty accounts/args, this instruction as declared in the IDL is either (a) a stub
never actually wired up / a placeholder reserved for a future release, or (b) implemented in the on-chain program to
operate purely on accounts passed via a mechanism this IDL snapshot doesn't capture (e.g. `remaining_accounts` with
no `#[derive(Accounts)]` struct at all, unusual for Anchor). Cannot be implemented faithfully from this IDL alone —
flagged in `fees-06-open-questions.md`. Likely functionally related to `SharingConfig.admin_revoked` /
`SharingConfigAdminRevoked` error (6009), i.e. an admin-side manual revoke rather than the automatic revoke that
`update_fee_shares_v2` performs.

---

## `set_authority`

Discriminator: `[133, 250, 37, 21, 110, 163, 26, 121]`

| # | Account | W | S | PDA / Rel |
|---|---|---|---|---|
| 1 | `authority` | W | S | Rel: `fee_program_global.authority` |
| 2 | `fee_program_global` | W | | |
| 3 | `event_authority` | | | |
| 4 | `program` | | | |

Args: `new_authority: pubkey`. Emits `SetAuthorityEvent { timestamp, old_authority, new_authority }`.

Description: transfers `FeeProgramGlobal.authority` to a new pubkey; only the current authority may call it.

---

## `set_claim_rate_limit`

Discriminator: `[185, 211, 159, 174, 212, 49, 88, 4]`

Accounts identical shape to `set_authority` (`authority` W+S+Rel, `fee_program_global` W, `event_authority`,
`program`). Args: `claim_rate_limit: u64`. Emits `SetClaimRateLimitEvent { timestamp, claim_rate_limit }`.

Description: updates the global social-fee claim rate limit.

---

## `set_disable_flags`

Discriminator: `[194, 217, 112, 35, 114, 222, 51, 190]`

Same account shape as `set_authority`. Args: `disable_flags: u8`. Emits `SetDisableFlagsEvent { timestamp,
disable_flags }`.

Description: updates `FeeProgramGlobal.disable_flags` bitmask (exact bit meanings not documented — see open
questions), gating features behind `FeatureDeactivated` (6021) checks elsewhere.

---

## `set_social_claim_authority`

Discriminator: `[147, 54, 184, 154, 136, 237, 185, 153]`

Same account shape as `set_authority`. Args: `social_claim_authority: pubkey`. Emits
`SetSocialClaimAuthorityEvent { timestamp, social_claim_authority }`.

Description: updates who must co-sign `claim_social_fee_pda(_v2)`.

---

## `sweep_buyback`

Discriminator: `[138, 33, 204, 38, 207, 161, 159, 226]`

| # | Account | W | S | PDA / Rel |
|---|---|---|---|---|
| 1 | `destination` | W | | Payout target |
| 2 | `authority` | W | S | Rel: `buyback_vault.authority` |
| 3 | `buyback_vault` | W | | |
| 4 | `buyback_vault_ata` | W | | ATA: owner=`buyback_vault`, mint=`mint`, program=`token_program` |
| 5 | `destination_ata` | W | | ATA: owner=`destination`, mint=`mint`, program=`token_program` |
| 6 | `system_program` | | | |
| 7 | `associated_token_program` | | | |
| 8 | `mint` | | | |
| 9 | `token_program` | | | |
| 10 | `event_authority` | | | |
| 11 | `program` | | | |

Args: `index: u8`. Emits `SweepBuybackEvent { index, sol_amount, token_amount, destination, buyback_vault, mint }`.

Description: drains `buyback_vault_ata` (and possibly native lamports, per the event's `sol_amount` field, even
though no explicit lamport-source account beyond `buyback_vault` itself is listed) to `destination_ata`, gated by
`buyback_vault.authority` co-signature.

---

## `transfer_fee_sharing_authority`

Discriminator: `[202, 10, 75, 200, 164, 34, 210, 96]`. IDL doc: "Transfer Fee Sharing Authority". **Accounts: `[]`,
Args: `[]`** — same empty-declaration situation as `revoke_fee_sharing_authority`. Same caveat applies: cannot be
implemented faithfully from this IDL alone. `[inferred]` Likely intended to let a `sharing_config.admin` hand off
admin rights to a new pubkey before `admin_revoked` is set (analogous to `update_admin` for `FeeConfig`), but the
mechanism is unspecified.

---

## `update_admin`

Discriminator: `[161, 176, 40, 213, 60, 184, 179, 228]`. IDL doc: "Update admin (only callable by admin)".

| # | Account | W | S | PDA / Rel |
|---|---|---|---|---|
| 1 | `admin` | | S | Rel: `fee_config.admin` |
| 2 | `fee_config` | W | | PDA `[b"fee_config", config_program_id]` |
| 3 | `new_admin` | | | |
| 4 | `config_program_id` | | | |
| 5 | `event_authority` | | | |
| 6 | `program` | | | |

Args: none (new admin is passed as an account, not instruction data). Emits `UpdateAdminEvent { timestamp,
old_admin, new_admin }`.

Description: transfers `FeeConfig.admin` to `new_admin`; only the current admin may call it.

---

## `update_buyback_authority`

Discriminator: `[66, 98, 113, 202, 121, 37, 219, 107]`

| # | Account | W | S | PDA / Rel |
|---|---|---|---|---|
| 1 | `authority` | W | S | Rel: `fee_program_global.authority` |
| 2 | `fee_program_global` | W | | |
| 3 | `buyback_vault` | W | | |
| 4 | `event_authority` | | | |
| 5 | `program` | | | |

Args: `index: u8`, `new_authority: pubkey`.

Description: **note the relation target** — unlike `sweep_buyback` (gated by `buyback_vault.authority`), this
instruction is gated by the *global* `fee_program_global.authority`, i.e. the global fee-program admin (not the
per-vault authority) can reassign any individual `BuybackVault`'s authority. This is an intentional
admin-override design, not a bug, but is a meaningful centralization point to note in `fees-05-security`.

---

## `update_buyback_claim_rate_limit`

Discriminator: `[186, 95, 135, 190, 255, 199, 137, 170]`

Same account shape as `update_buyback_authority`. Args: `index: u8`, `claim_rate_limit: i64`.

Description: updates a specific `BuybackVault`'s `claim_rate_limit`, gated by the global authority.

---

## `update_fee_config`

Discriminator: `[104, 184, 103, 242, 88, 151, 107, 20]`. IDL doc: "Set/Replace fee parameters entirely (only
callable by admin)".

| # | Account | W | S | PDA / Rel |
|---|---|---|---|---|
| 1 | `fee_config` | W | | |
| 2 | `admin` | | S | Rel: `fee_config.admin` |
| 3 | `config_program_id` | | | |
| 4 | `event_authority` | | | |
| 5 | `program` | | | |

Args: `fee_tiers: Vec<FeeTier>`, `flat_fees: Fees`. Emits `UpdateFeeConfigEvent { timestamp, admin, fee_config,
fee_tiers, flat_fees }`.

Description: full replace of `FeeConfig.fee_tiers` and `FeeConfig.flat_fees` (does **not** touch
`stable_fee_tiers` — see `update_stable_fee_config` below). Validation per error table: `NoFeeTiers` (6002) if
empty, `TooManyFeeTiers` (6003) if over some max, `FeeTiersNotSorted` (6005) if not ascending by
`market_cap_lamports_threshold`, `InvalidFeeTotal` (6006) if any tier's `lp_fee_bps + protocol_fee_bps +
creator_fee_bps > 10_000`.

---

## `update_fee_shares`

Discriminator: `[189, 13, 136, 99, 187, 164, 237, 35]`. IDL doc: "Update Fee Shares, make sure to distribute all the
fees before calling this".

Legacy/WSOL-only sibling of `update_fee_shares_v2` (analogous relationship to `reset_fee_sharing_config` vs `_v2`):
identical account shape to `update_fee_shares_v2` below except it hardcodes `wsol_mint =
So11111111111111111111111111111111111111112` and `token_program = TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA`
instead of accepting a generic `quote_mint`/`token_program`, and the final `coin_creator_vault_ata` account has no
`pda` derivation block (passed as a plain writable account rather than re-derived).

Args: `shareholders: Vec<Shareholder>`. Same `remaining_accounts` requirement as `reset_fee_sharing_config`
(one entry per *current* shareholder) — confirmed shared handler at
`programs/pump-fees/src/instructions/fee_sharing/update_fee_shares.rs`, per the real panic log
`reset_fee_sharing_config` produced when its `remaining_accounts` were omitted (see that section above and
`fees-06-open-questions.md` #15).

---

## `update_fee_shares_v2`

Discriminator: `[111, 251, 49, 6, 78, 78, 106, 18]`. Same IDL doc as v1.

| # | Account | W | S | PDA / Rel |
|---|---|---|---|---|
| 1 | `event_authority` | | | |
| 2 | `program` | | | |
| 3 | `authority` | W | S | Must equal `sharing_config.admin` — **confirmed empirically** via `reference/fee-tier-probe/src/bin/probe12.rs` against the real `pump_fees.so`. Signing with `sharing_config.admin` (and a deliberately different `global.admin_set_creator_authority`) passes the authority check and proceeds through the full CPI chain; signing with `global.admin_set_creator_authority` instead fails immediately at `fee_sharing/mod.rs:41` with `NotAuthorized` (6016), before any CPI runs. So despite sharing `reset_fee_sharing_config`'s payout handler (per the panic-log-leaked source path above), `update_fee_shares(_v2)` does **not** share its authorization source — `reset_fee_sharing_config(_v2)` checks `global.admin_set_creator_authority` (probe11), `update_fee_shares(_v2)` checks `sharing_config.admin` (probe12) |
| 4 | `global` | | | PDA `[b"global"]` under `pump` |
| 5 | `mint` | | | Rel: `sharing_config.mint` |
| 6 | `sharing_config` | W | | PDA `[b"sharing-config", mint]`; must have `version != 1` per docs |
| 7 | `bonding_curve` | | | PDA `[b"bonding-curve", mint]` under `pump` |
| 8 | `pump_creator_vault` | W | | PDA `[b"creator-vault", sharing_config]` under `pump` |
| 9 | `pump_creator_vault_ata` | W | | ATA: owner=`pump_creator_vault`, mint=`quote_mint`, program=`token_program` |
| 10 | `system_program` | | | |
| 11 | `pump_program` | | | |
| 12 | `pump_event_authority` | | | |
| 13 | `pump_amm_program` | | | |
| 14 | `amm_event_authority` | | | |
| 15 | `quote_mint` | | | |
| 16 | `token_program` | | | |
| 17 | `associated_token_program` | | | |
| 18 | `coin_creator_vault_authority` | W | | PDA `[b"creator_vault", sharing_config]` under `pump_amm` |
| 19 | `coin_creator_vault_ata` | W | | ATA: owner=`coin_creator_vault_authority`, mint=`quote_mint`, program=`token_program` |
| + | **remaining accounts** | | | `[shareholder_1..N]` (WSOL) or `[shareholder_1..N, ata_1..N]` (non-native), order must match `sharing_config.shareholders` |

Args: `shareholders: Vec<Shareholder>` — validated: non-empty, ≤10, no duplicates, every `share_bps > 0`,
`sum == 10_000` (per `CREATOR_FEE_SHARING.md`; errors `NoShareholders` 6010, `TooManyShareholders` 6011,
`DuplicateShareholder` 6012, `ZeroShareNotAllowed` 6017, `InvalidShareTotal` 6014).

Description: sets the **final, one-shot** shareholder list on `sharing_config`. Before applying it: (1) CPIs into
`pump_amm` to sweep any AMM-side coin-creator fees into the bonding-curve vault if the coin graduated, (2) CPIs into
`pump::distribute_creator_fees_v2` to pay out any *currently pending* bonding-curve creator fees to the **current**
(pre-update) shareholder list, then (3) overwrites `sharing_config.shareholders` and sets `admin_revoked = true`
(error `SharingConfigAdminRevoked` / `FeeSharesAlreadyUpdated` block any further calls). Only `sharing_config.admin`
may call it.

---

## `update_stable_fee_config`

Discriminator: `[107, 169, 100, 179, 134, 155, 146, 221]`. IDL doc: "Set/Replace fee parameters entirely (only
callable by admin)".

Identical account shape to `update_fee_config`. Args: `fee_tiers: Vec<FeeTier>` (this single arg populates
`FeeConfig.stable_fee_tiers`, per the field name and per the sibling `UpdateStableFeeConfigEvent`'s
`stable_fee_tiers` field — note the IDL confusingly names the arg `fee_tiers` even though it targets the
`stable_fee_tiers` storage field; **do not conflate with `update_fee_config`'s `fee_tiers` arg**, which targets a
different storage field on the same account). No `flat_fees` arg — `flat_fees` is shared/untouched by this
instruction.

---

## `upsert_fee_tiers`

Discriminator: `[227, 23, 150, 12, 77, 86, 94, 4]`. IDL doc: "Update or expand fee tiers (only callable by admin)".

Identical account shape to `update_fee_config`. Args: `fee_tiers: Vec<FeeTier>`, `offset: u8`.

Description: partial in-place update of `FeeConfig.fee_tiers` starting at index `offset` (as opposed to
`update_fee_config`'s full replace) — lets the admin patch/extend specific tiers without resubmitting the whole
table. `offset` must be `<= fee_config.fee_tiers.len()` (error `OffsetNotContinuous` 6004), and the resulting table
must remain sorted ascending (`FeeTiersNotSorted` 6005).

---

## `upsert_stable_fee_tiers`

Discriminator: `[181, 160, 162, 252, 74, 76, 224, 221]`. Same IDL doc, same shape as `upsert_fee_tiers` but targets
`FeeConfig.stable_fee_tiers` instead.

Args: `fee_tiers: Vec<FeeTier>`, `offset: u8`.

---

## Instructions that live in `pump`/`pump_amm` but were documented alongside fees (NOT part of this IDL)

Per `fees-01-overview.md`, these four are **not** `pump_fees` instructions — they're on `pump`/`pump_amm` and are
listed here only for cross-reference completeness, since they consume `pump_fees`-owned state (`SharingConfig`):
`collect_creator_fee_v2` (pump), `collect_coin_creator_fee` (pump_amm), `distribute_creator_fees_v2` (pump),
`transfer_creator_fees_to_pump_v2` (pump_amm). Full account tables for these are in
`pump-public-docs/docs/instructions/COLLECT_CREATOR_FEE.md` and `CREATOR_FEE_SHARING.md`, not reproduced here since
they belong to a different program's benchmark scope.
