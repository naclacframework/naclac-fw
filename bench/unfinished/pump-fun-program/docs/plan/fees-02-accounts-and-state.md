# Pump Fees Program — Accounts and State

Source: `pump_fees.json` IDL `accounts` (discriminator list) + `types` (struct layouts) sections, both read in full;
cross-checked against `reference/pump-rust-client/src/state.rs`, `accounts.rs`, `account_wrapper.rs`.

All account discriminators below are the Anchor 8-byte sighash prefix (`sha256("account:<Name>")[0..8]`), taken
verbatim from the IDL's `accounts[].discriminator` arrays — not recomputed, not guessed.

Anchor/Borsh layout notes used throughout: `pubkey` = 32 bytes; `string` = 4-byte LE length prefix + UTF-8 bytes;
`Vec<T>` = 4-byte LE length prefix + elements; fixed `array` = element bytes with no prefix; `bool` = 1 byte;
enums (`ConfigStatus`) = 1-byte variant tag (Anchor default, variant order = declaration order) + variant payload
(none of the enum variants here carry payload data).

---

## 1. `FeeConfig`

Discriminator: `[143, 52, 146, 187, 219, 123, 76, 155]`

PDA seeds: `[FEE_CONFIG_SEED = b"fee_config", config_program_id]` where `config_program_id` is the pump-side caller's
own program ID (`pump`'s program ID when `pump` reads its own fee config; `pump_amm`'s program ID when the AMM reads
its own). One `FeeConfig` PDA exists per caller program, not per coin.

| Field | Type | Notes |
|---|---|---|
| `bump` | `u8` | PDA bump |
| `admin` | `pubkey` | Only signer allowed to mutate this `FeeConfig` (checked via `relations: ["fee_config"]` on the `admin` account in `update_fee_config`/`update_stable_fee_config`/`upsert_fee_tiers`/`upsert_stable_fee_tiers`/`update_admin`) |
| `flat_fees` | `Fees` | Used for non-tiered ("non-pump") pools — see `fees-04` |
| `fee_tiers` | `Vec<FeeTier>` | Tiered fees keyed by market cap, for canonical/pump-derived pools and all bonding curves |
| `stable_fee_tiers` | `Vec<FeeTier>` | A second tier table; selection condition vs `fee_tiers` not confirmed — see `fees-06-open-questions.md` |

Read by: `get_fees` (view), and implicitly by `pump`/`pump_amm` during `buy_v2`/`sell_v2`/AMM `buy`/`sell` (see
`fees-01-overview.md` for the CPI-vs-direct-read caveat).
Written by: `initialize_fee_config` (create), `update_fee_config` (replace `fee_tiers`+`flat_fees`),
`update_stable_fee_config` (replace `stable_fee_tiers`), `upsert_fee_tiers` / `upsert_stable_fee_tiers` (partial
in-place update at an `offset`), `extend_fee_config` (realloc only, no field changes).

### `Fees` (embedded type, not a standalone account)

| Field | Type |
|---|---|
| `lp_fee_bps` | `u64` |
| `protocol_fee_bps` | `u64` |
| `creator_fee_bps` | `u64` |

### `FeeTier` (embedded type)

| Field | Type |
|---|---|
| `market_cap_lamports_threshold` | `u128` |
| `fees` | `Fees` |

---

## 2. `FeeProgramGlobal`

Discriminator: `[162, 165, 245, 49, 29, 37, 55, 242]`

PDA seeds: `[FEE_PROGRAM_GLOBAL_SEED = b"fee-program-global"]` — a single global singleton, no per-mint/per-program
variant.

| Field | Type | Notes |
|---|---|---|
| `bump` | `u8` | |
| `authority` | `pubkey` | Global admin authority for this singleton; required signer (via `relations`) on `set_authority`, `set_claim_rate_limit`, `set_disable_flags`, `set_social_claim_authority` |
| `disable_flags` | `u8` | Bitflag(s) gating some feature set (exact bit meanings not enumerated anywhere in the IDL — see open questions); error `FeatureDeactivated` (6021) is presumably raised when a relevant bit is set |
| `social_claim_authority` | `pubkey` | Must co-sign (`relations: ["fee_program_global"]`) `claim_social_fee_pda`/`claim_social_fee_pda_v2` |
| `claim_rate_limit` | `u64` | Rate-limit parameter consulted by social-fee claims; unit/semantics not spelled out (likely a minimum-interval-between-claims value in seconds, given `ClaimRateLimitExceeded` error 6027, but not confirmed) |
| `_reserved` | `[u8; 256]` | Padding for future fields |

Read by: `claim_social_fee_pda(_v2)` (relation check on `social_claim_authority`).
Written by: `initialize_fee_program_global` (create; signer must equal `pump::Global.authority` via the
`relations: ["pump_global"]` constraint on the instruction's `authority` account), `set_authority`,
`set_claim_rate_limit`, `set_disable_flags`, `set_social_claim_authority`.

---

## 3. `SharingConfig`

Discriminator: `[216, 74, 9, 0, 56, 140, 93, 75]`

PDA seeds: `[SHARING_CONFIG_SEED = b"sharing-config", mint]` — one per base token mint.

| Field | Type | Notes |
|---|---|---|
| `bump` | `u8` | |
| `version` | `u8` | `reset_fee_sharing_config_v2` docs note V1 configs (`version == 1`) are treated differently from `update_fee_shares_v2`'s requirement of `version != 1` |
| `status` | `ConfigStatus` (enum: `Paused`, `Active`) | `distribute_creator_fees_v2` (on the `pump` program, per `CREATOR_FEE_SHARING.md`) requires `Active` |
| `mint` | `pubkey` | Base mint this config governs; also used as a `relations: ["sharing_config"]` check target for the `mint` account passed into `reset_fee_sharing_config(_v2)` / `update_fee_shares` / `update_fee_shares_v2` |
| `admin` | `pubkey` | Authority allowed to call `update_fee_shares_v2` (checked as transaction signer `authority` equal to this field, per `CREATOR_FEE_SHARING.md`) |
| `admin_revoked` | `bool` | Set `true` after the first successful `update_fee_shares_v2`, per `FeeSharesAlreadyUpdated`(6024)/`SharingConfigAdminRevoked`(6009) semantics — makes shareholder-list updates effectively one-shot |
| `shareholders` | `Vec<Shareholder>` | Current payout split; initial value on creation is `[(creator, 10_000)]` per `CREATOR_FEE_SHARING.md` |

Also functions as a **PDA seed itself**: `pump::creator_vault` seeds become `[b"creator-vault", sharing_config]` and
`pump_amm::coin_creator_vault_authority` seeds become `[b"creator_vault", sharing_config]` once a coin has been
migrated to sharing (i.e. `bonding_curve.creator` / `pool.coin_creator` is overwritten to hold the `sharing_config`
pubkey instead of a wallet pubkey — see `PUMP_CREATOR_FEE_README.md` / `PUMP_SWAP_CREATOR_FEE_README.md`).

### `Shareholder` (embedded type)

| Field | Type |
|---|---|
| `address` | `pubkey` |
| `share_bps` | `u16` |

Constraints (from `CREATOR_FEE_SHARING.md`, enforced by `update_fee_shares_v2`): non-empty, ≤ 10 entries, no
duplicate `address`, every `share_bps > 0`, `sum(share_bps) == 10_000`.

Read/written by: `create_fee_sharing_config` (create; CPIs into `pump::migrate_bonding_curve_creator` and, if
graduated, the AMM equivalent, to point `bonding_curve.creator`/`pool.coin_creator` at this PDA),
`reset_fee_sharing_config` / `reset_fee_sharing_config_v2` (admin transfer + fee flush), `update_fee_shares` /
`update_fee_shares_v2` (shareholder-list replace + admin revoke).

---

## 4. `SocialFeePda`

Discriminator: `[139, 96, 53, 17, 42, 169, 206, 150]`

PDA seeds: **not fully specified in the IDL** — `create_social_fee_pda`/`claim_social_fee_pda(_v2)` list
`social_fee_pda` as a plain (non-`pda`-typed) account in the JSON, meaning the client is expected to derive it
off-chain using `SOCIAL_FEE_PDA_SEED = b"social-fee-pda"` plus (presumably) the `user_id`/`platform` args, but the
exact seed composition (e.g. whether `platform` is included as a raw byte, whether `user_id` is length-prefixed or
raw) is not given anywhere in the IDL, docs, or reference client. **Flagged in `fees-06-open-questions.md`.**

| Field | Type | Notes |
|---|---|---|
| `bump` | `u8` | |
| `version` | `u8` | |
| `user_id` | `string` | Docs: "Max 20 characters to fit u64::MAX as a string. Actual storage: 4 bytes (length prefix) + 20 bytes (content) = 24 bytes." Enforced via `UserIdTooLong` (6022) |
| `platform` | `u8` | Docs: "Platform identifier: 0=pump, 1=twitter, etc." — only 0/1 confirmed, rest unspecified |
| `total_claimed` | `u64` | Lifetime claimed amount (native-quote / legacy path) |
| `last_claimed` | `u64` | Timestamp or slot of last claim (unit not specified; likely unix seconds given `claim_rate_limit` on `FeeProgramGlobal`) |
| `total_stable_claimed` | `u64` | Lifetime claimed amount for the "stable"/alternate-quote-mint claim path (`claim_social_fee_pda_v2`'s `associated_social_fee_pda`/`quote_mint` accounts) |
| `_reserved` | `[u8; 120]` | Padding |

Read/written by: `create_social_fee_pda` (create), `claim_social_fee_pda` (legacy, mutates `recipient`/`social_fee_pda`
directly — no quote-mint ATA plumbing), `claim_social_fee_pda_v2` (adds `quote_mint`/ATA support for non-native
claims).

---

## 5. `DonationFeePda`

Discriminator: `[246, 197, 96, 9, 193, 30, 93, 115]`

Doc comment (from IDL): *"Escrow PDA for donation relay: one per (mint, donation campaign `config_id`)."*

PDA seeds: `[DONATION_FEE_PDA_SEED = b"donation-fee-pda", base_mint, config_id]` (confirmed both in
`create_donation_fee_pda`'s account list, where seeds are given as literal `base_mint`/`config_id` account paths,
and in `crank_donation_fee_pda`'s account list, where the same seeds are re-derived via
`donation_fee_pda.base_mint` / `donation_fee_pda.config_id` account-data paths against the `DonationFeePda` account
type — i.e. the crank instruction re-derives the PDA from the account's own stored fields rather than trusting
caller-supplied seeds, which is a stronger validation pattern).

| Field | Type | Notes |
|---|---|---|
| `bump` | `u8` | |
| `version` | `u8` | |
| `config_id` | `pubkey` | Distinguishes multiple donation campaigns for the same `base_mint` (per the field's `docs` comment on `create_donation_fee_pda`'s `config_id` account: "stored on the PDA, so distinct `config_id`s for the same `base_mint` derive distinct addresses") |
| `base_mint` | `pubkey` | |
| `quote_mint` | `pubkey` | |
| `creator` | `pubkey` | |
| `total_donated` | `u64` | Running total |
| `last_crank_ts` | `i64` | Last time `crank_donation_fee_pda` ran (unix timestamp, signed) |
| `_reserved` | `[u8; 64]` | Padding |

The PDA also has an associated WSOL ATA, `donation_fee_pda_ata`, derived under the SPL Token program with seeds
`[donation_fee_pda, TOKEN_PROGRAM_ID, quote_mint]` (standard ATA derivation) — this is where donated funds actually
sit as token balance before being relayed.

Related, separately-named but **not independently declared as an `accounts[]` entry in this IDL** (referenced only
as opaque/unchecked accounts in `crank_donation_fee_pda`): `epoch_tracker` (seed constant `EPOCH_TRACKER_V1 =
b"epoch_tracker_v1"`), `debouncer` / `debouncer_ata` (seed constant `DEBOUNCER_V1 = b"debouncer_v1"`),
`mint_whitelist` (seed constant `MINT_WHITELIST_V1 = b"mint_whitelist_v1"`), `donation_relay_event_authority`. Their
exact PDA seed compositions beyond the named byte-string constants are not given — see open questions.

Read/written by: `create_donation_fee_pda` (create), `crank_donation_fee_pda` (drains `donation_fee_pda_ata` via CPI
into the external donation relay program `RLAYHr9TRFcKB2ubYQhspcnXiaGpaVzNQvHytt47RZu`, using instruction
discriminator constant `IX_DONATE_PUBKEY_CONFIG_ID_WITH_PAYER_V1 = [120,217,57,241,135,104,139,184]` presumably as
the relay's own instruction sighash).

---

## 6. `BuybackVault`

Discriminator: `[153, 166, 71, 144, 179, 189, 137, 251]`

PDA seeds: **not given as a `pda`-typed account anywhere** — `buyback_vault` is always passed as a plain writable
account in `initialize_buyback`/`sweep_buyback`/`update_buyback_authority`/`update_buyback_claim_rate_limit`. The
IDL does expose `BUYBACK_VAULT_SEED = b"buyback-vault"` as a named constant, and `initialize_buyback`/`sweep_buyback`
take an `index: u8` arg (bounded by `MAX_BUYBACK_INDEX = 8`, error `InvalidBuybackIndex` 6026), strongly implying
seeds `[BUYBACK_VAULT_SEED, index]` (or similar with `index` as a single byte / LE-encoded u8), but this composition
is inferred, not read verbatim from a `pda.seeds` block — see open questions.

| Field | Type | Notes |
|---|---|---|
| `authority` | `pubkey` | Signer required (via `relations: ["buyback_vault"]`) on `sweep_buyback` |
| `total_claimed` | `u64` | |
| `total_claimed_token1` | `u64` | |
| `total_claimed_token2` | `u64` | Three separate running-total counters; likely SOL + two token categories, exact semantics unconfirmed |
| `last_claimed` | `i64` | Unix timestamp of last sweep |
| `claim_rate_limit` | `i64` | Rate-limit parameter for sweeps (note: **signed** `i64` here, vs the unsigned `u64` `claim_rate_limit` on `FeeProgramGlobal`/`SocialFeePda` path — deliberate type difference, confirmed by `update_buyback_claim_rate_limit`'s arg type `i64`) |
| `_reserved` | `[u8; 128]` | Padding |

Each vault also has an associated token ATA, `buyback_vault_ata`, derived under the ATA program with seeds
`[buyback_vault, token_program, mint]`.

Read/written by: `initialize_buyback` (create, per `index`), `sweep_buyback` (drains `buyback_vault_ata` to
`destination_ata`, emits `SweepBuybackEvent`), `update_buyback_authority` (change `authority` for a given `index`),
`update_buyback_claim_rate_limit` (change `claim_rate_limit` for a given `index`).

---

## 7. `Global` (mirrored from the `pump` program)

Discriminator: `[167, 232, 232, 177, 200, 108, 114, 127]`

This is **not owned/written by `pump_fees`** — it is `pump`'s own `Global` singleton account, re-declared inside
`pump_fees`'s IDL `types` purely so `pump_fees` can typed-deserialize and read it (used at minimum by
`initialize_fee_program_global`, which requires the transaction's `authority` signer to equal `pump_global.authority`
via `relations: ["pump_global"]`). PDA seeds (from `pump`'s own program, confirmed via `pda.rs`):
`[PUMP_GLOBAL_SEED = b"global"]` under the `pump` program ID.

| Field | Type |
|---|---|
| `initialized` | `bool` |
| `authority` | `pubkey` |
| `fee_recipient` | `pubkey` |
| `initial_virtual_token_reserves` | `u64` |
| `initial_virtual_sol_reserves` | `u64` |
| `initial_real_token_reserves` | `u64` |
| `token_total_supply` | `u64` |
| `fee_basis_points` | `u64` |
| `withdraw_authority` | `pubkey` |
| `enable_migrate` | `bool` |
| `pool_migration_fee` | `u64` |
| `creator_fee_basis_points` | `u64` |
| `fee_recipients` | `[pubkey; 7]` |
| `set_creator_authority` | `pubkey` |
| `admin_set_creator_authority` | `pubkey` |
| `create_v2_enabled` | `bool` |
| `whitelist_pda` | `pubkey` |
| `reserved_fee_recipient` | `pubkey` |
| `mayhem_mode_enabled` | `bool` |
| `reserved_fee_recipients` | `[pubkey; 7]` |

`fee_basis_points`/`creator_fee_basis_points` are the **flat-fee fallback** used by `pump`'s bonding-curve trades
whenever no `FeeConfig` is present (see `fees-04-fee-math-and-formulas.md`).

## 8. `BondingCurve` (mirrored from the `pump` program)

Discriminator: `[23, 183, 248, 55, 96, 216, 172, 96]`

Also not owned by `pump_fees`; re-declared for typed reads. PDA seeds (under `pump`): `[b"bonding-curve", mint]`.

| Field | Type |
|---|---|
| `virtual_token_reserves` | `u64` |
| `virtual_quote_reserves` | `u64` |
| `real_token_reserves` | `u64` |
| `real_quote_reserves` | `u64` |
| `token_total_supply` | `u64` |
| `complete` | `bool` |
| `creator` | `pubkey` (may hold a `sharing_config` PDA address post-migration, not just a wallet) |
| `is_mayhem_mode` | `bool` |

Note: `reference/pump-rust-client/src/state.rs`'s `BondingCurveFromIdl` (from `pump`'s own IDL, not this one) also
carries `is_cashback_coin: bool` and `quote_mint: pubkey` fields not present in `pump_fees`'s mirrored copy above —
`pump_fees`'s IDL snapshot of `BondingCurve` is evidently a few fields behind `pump`'s canonical struct. When
implementing, trust `pump`'s own IDL/program for the authoritative `BondingCurve` layout; this file's version is
only what `pump_fees` itself declares/expects to read.

## 9. `Pool` (mirrored from the `pump_amm` program)

Discriminator: `[241, 154, 109, 4, 17, 177, 109, 188]`

Not owned by `pump_fees`; re-declared for typed reads. PDA seeds (under `pump_amm`): `[b"pool", index_le_u16,
creator, base_mint, quote_mint]`.

| Field | Type |
|---|---|
| `pool_bump` | `u8` |
| `index` | `u16` |
| `creator` | `pubkey` |
| `base_mint` | `pubkey` |
| `quote_mint` | `pubkey` |
| `lp_mint` | `pubkey` |
| `pool_base_token_account` | `pubkey` |
| `pool_quote_token_account` | `pubkey` |
| `lp_supply` | `u64` |
| `coin_creator` | `pubkey` (may hold a `sharing_config` PDA address post-migration) |
| `is_mayhem_mode` | `bool` |

`Pool::creator` is checked against `pump::pool_authority(base_mint)` (seeds `[b"pool-authority", base_mint]` under
the `pump` program) to determine canonical/"is_pump_pool" status — see `fees-04-fee-math-and-formulas.md`.

---

## Non-account embedded types referenced above (full list from IDL `types`)

| Type | Kind | Fields |
|---|---|---|
| `ConfigStatus` | enum | `Paused`, `Active` (declaration order = discriminant order: 0, 1) |
| `Fees` | struct | `lp_fee_bps: u64`, `protocol_fee_bps: u64`, `creator_fee_bps: u64` |
| `FeeTier` | struct | `market_cap_lamports_threshold: u128`, `fees: Fees` |
| `Shareholder` | struct | `address: pubkey`, `share_bps: u16` |
| `OptionBool` | struct (tuple, single unnamed `bool` field) | Anchor's workaround for `Option<bool>` args when `bool` alone isn't nullable-friendly in IDL codegen; used only as `get_fees`'s `is_new_quote_mint` arg |

## Events (declared, not "state" but relevant to observability / off-chain indexing)

`CreateFeeSharingConfigEvent`, `DonationFeePdaCranked`, `DonationFeePdaCreated`, `ExtendFeeConfigEvent`,
`InitializeFeeConfigEvent`, `InitializeFeeProgramGlobalEvent`, `ResetFeeSharingConfigEvent`, `SetAuthorityEvent`,
`SetClaimRateLimitEvent`, `SetDisableFlagsEvent`, `SetSocialClaimAuthorityEvent`, `SocialFeePdaClaimed`,
`SocialFeePdaCreated`, `SweepBuybackEvent`, `UpdateAdminEvent`, `UpdateFeeConfigEvent`, `UpdateFeeSharesEvent`,
`UpdateStableFeeConfigEvent`, `UpsertFeeTiersEvent`, `UpsertStableFeeTiersEvent`. Each event's field list mirrors
its corresponding instruction 1:1 (see IDL `types` for exact fields); emitted via the standard Anchor
`emit_cpi!`/self-CPI pattern (every instruction includes `event_authority` + `program` accounts for this purpose).
