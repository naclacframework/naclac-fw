# Pump Fees Program — Overview

Source: `pump-public-docs/idl/pump_fees.json` (Anchor IDL, ~7100 lines, fully read), `pump_fees.ts`,
`pump-public-docs/docs/FEE_PROGRAM_README.md`, `FEE_RECIPIENTS.md`, `BREAKING_FEE_RECIPIENT.md`,
`PUMP_CREATOR_FEE_README.md`, `PUMP_SWAP_CREATOR_FEE_README.md`, `PUMP_CASHBACK_README.md`, `CPI_README.md`,
`docs/instructions/*.md`, and `reference/pump-rust-client/src/{math/fees.rs,pda.rs,constants.rs,state.rs,accounts.rs,account_wrapper.rs}`.

## Identity

| Field | Value |
|---|---|
| Program name (IDL `metadata.name`) | `pump_fees` |
| Program address | `pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ` |
| Anchor spec/version | `0.1.0` |
| Pump (bonding curve) program address | `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` |
| Pump AMM (PumpSwap) program address | `pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA` |
| Donation relay program address | `RLAYHr9TRFcKB2ubYQhspcnXiaGpaVzNQvHytt47RZu` |
| Hardcoded `initialize_fee_config` admin | `8LWu7QM2dGR1G8nKDHthckea57bkCzXyBTAKPJUBDHo8` |

These four program IDs (`pump`, `pump_amm`, `pump_fees`, donation relay) recur throughout the IDL as `const`-seeded
"program" fields on several PDAs (e.g. `bonding_curve`, `pool`-derived ATAs), which is how we can positively
identify them even though the IDL never labels them by name outside of `address` fields.

## What the fees program IS

`pump_fees` is a **standalone, third on-chain Solana program** (distinct deployment, distinct program ID) that
centralizes:

1. **Fee-rate configuration** for both `pump` (bonding curve) and `pump-amm` trades — `FeeConfig` (tiered market-cap
   based bps) and the legacy `Global`/`GlobalConfig` flat bps fields.
2. **Creator-fee multi-recipient sharing** — `SharingConfig`, letting a coin's creator fee be split among up to a
   fixed number of shareholders by basis points, instead of going to a single creator wallet.
3. **Social-fee claiming** — `SocialFeePda`, a rate-limited, admin-gated claim mechanism apparently used for
   platform/influencer/social-attribution rewards (`user_id` + `platform` keyed), independent of any specific coin.
4. **Donation relay bookkeeping** — `DonationFeePda`, an escrow-style PDA per `(base_mint, config_id)` pair that
   cranks funds through an external "donation relay" program (`RLAYHr9TRFcKB2ubYQhspcnXiaGpaVzNQvHytt47RZu`).
5. **Buyback vault bookkeeping** — `BuybackVault`, sweepable token vaults (indexed 0..8) used for a token-buyback
   program, unrelated to per-trade protocol/creator fees.

## What the fees program is NOT

Despite the name, **`pump_fees` does not itself hold trading fee balances for individual coins, and it does not
contain the `collect_creator_fee_v2`, `collect_coin_creator_fee`, `distribute_creator_fees(_v2)`, or
`transfer_creator_fees_to_pump(_v2)` instructions.** Those six instructions — which actually move accrued
creator-fee lamports/tokens out of a `creator_vault` — are instructions **on the `pump` and `pump_amm` programs
themselves**
(confirmed by `docs/instructions/COLLECT_CREATOR_FEE.md`, `docs/instructions/CREATOR_FEE_SHARING.md`, and the
`pump-rust-client` SDK, which builds these as `pump`/`pump_amm` program instructions, not `pump_fees` instructions).
`pump_fees`'s role in that lifecycle is narrower: it owns the `SharingConfig` PDA that `pump`/`pump_amm` read (and
CPI into `pump_fees` to create/manage), and it is the account whose relations gate who may reconfigure a coin's
shareholder list. See `fees-03-instructions.md` for the exact `create_fee_sharing_config` / `update_fee_shares_v2`
instructions that *do* live in `pump_fees`, and `fees-04/05` for the mechanics of the sweep/distribute instructions
that live in `pump`/`pump_amm` but are documented here because they are fee-program-adjacent.

**Scope correction (2026-07-31): `reset_fee_sharing_config(_v2)` and `update_fee_shares(_v2)` all need BOTH `pump`
and `pump_amm`, not just `pump`.** An earlier pass wrongly concluded these four instructions were blocked only by
`pump` lacking a `distribute_creator_fees` CPI target. Diffing their real account lists in `pump_fees.json` byte-
for-byte shows each one unconditionally requires `pump_amm_program` (never `optional: true` — the one `optional`
occurrence of that field, in `create_fee_sharing_config`, is a different instruction) plus the AMM-side
`coin_creator_vault_authority`/`coin_creator_vault_ata` pair. So all four stay blocked until **both**
`pump::distribute_creator_fees(_v2)` and `pump_amm::transfer_creator_fees_to_pump(_v2)` exist — see
`bonding-curve-01-overview.md`'s and the new `amm-01-overview.md`'s scope sections for the resulting build plan.

## Relationship to `pump` and `pump-amm`: CPI vs plain account reference

Both `buy_v2`/`sell_v2` (bonding curve) and the AMM's `buy`/`sell` pass **two `pump_fees`-related accounts**:

- `fee_config` — a `pump_fees`-owned PDA, seeds `[b"fee_config", <caller_program_id>]` (i.e. `pump`'s buy/sell derive
  it with `pump`'s own program ID as the second seed; `pump_amm`'s buy/sell derive it with `pump_amm`'s program ID).
  This is exactly the `fee_config` account used by `pump_fees`'s own `initialize_fee_config` / `update_fee_config` /
  `get_fees` instructions (see `fees-03-instructions.md`), where the second seed is named `config_program_id`.
- `fee_program` — the `pump_fees` program address itself, included as a plain `UncheckedAccount`/`Program<T>` account.

**RESOLVED (empirically confirmed 2026-07-21):** `pump` issues a genuine on-chain CPI into `pump_fees::get_fees`
during every trade. Verified against real mainnet transaction
`2YEw9feRfWCiZ6gJShsMWtUJfyPD6tEg1KrCmH9isbPFRMSqbtQ7sWgKg6S7aa46aG9vATBQwf1rTNYEk2zTAbfv` (fetched live via
`getTransaction` against `api.mainnet-beta.solana.com`), whose program logs show:

```
Program 6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P invoke [2]      <- pump
Program log: Instruction: SellV2
Program pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ invoke [3]      <- pump_fees, CPI'd BY pump
Program log: Instruction: GetFees
Program pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ consumed 3302 of 194327 compute units
Program return: pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ AAAAAAAAAABfAAAAAAAAAB4AAAAAAAAA
Program pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ success
```

The base64 return data decodes (as 3x little-endian `u64`, matching `Fees`'s declared field order) to
`Fees { lp_fee_bps: 0, protocol_fee_bps: 95, creator_fee_bps: 30 }` — a real observed fee tier (125 bps / 1.25%
total) for this trade's market cap at the time. This is a live, in-process CPI (`invoke`/`invoke_signed` at depth
3, nested inside `pump`'s `SellV2` at depth 2), not a client-side/off-chain simulation read and not a same-binary
inlined math routine — `pump_fees` is a **separate loaded program** at that call site.

**Implication for the naclac reimplementation**: the `pump` program's `buy_v2`/`sell_v2` (and by extension
`buy`/`sell`/`buy_exact_sol_in`/`buy_exact_quote_in_v2`, which all include `fee_config`+`fee_program` in their
account list per `fees-01`'s account table above) must perform a real CPI into `pump_fees::get_fees`, passing
`fee_config`+`config_program_id` and receiving a `Fees` struct via return-data, exactly mirroring this trace —
not a local reimplementation of the tier-search math. This also explains error 6000 `UnauthorizedProgram` cleanly:
it is pump_fees's own caller-identity check on `get_fees` itself (checking the CPI's calling program ID is `pump`
or `pump_amm`), not (only) a check on the sharing-config lifecycle instructions as previously hypothesized.

## High-level fee model

From `FeeConfig` / `Fees` / `FeeTier` (see `fees-02-accounts-and-state.md` for full field layout) and
`FEE_PROGRAM_README.md`'s worked formulas, the fee categories that exist are:

| Category | Field | Applies to | Notes |
|---|---|---|---|
| **Protocol fee** | `Fees::protocol_fee_bps` | Both bonding-curve and AMM trades | Goes to one of the 24 `feeRecipient`/`buybackFeeRecipient` addresses (`FEE_RECIPIENTS.md`) |
| **Creator fee** | `Fees::creator_fee_bps` | Both bonding-curve and AMM trades | Accrues to `creator_vault` (bonding curve) / `coin_creator_vault_authority` (AMM); `0` if creator is `Pubkey::default()` (see `fees-04`) |
| **LP fee** | `Fees::lp_fee_bps` | AMM trades only | Not applicable to the bonding curve — bonding-curve `Fees` values leave `lp_fee_bps` unused/zero conceptually, since `math/fees.rs::BondingCurveFeeBps` only carries `protocol_fee_bps`/`creator_fee_bps` |
| **Buyback fee** | *(not a `Fees` bps field)* | Both, via `buybackFeeRecipient` account in `buy_v2`/`sell_v2` | A distinct fee-recipient slot from `feeRecipient`; the collected amount is later sweepable via `sweep_buyback`/`BuybackVault`. The IDL does not expose a `buyback_fee_bps` field — the split between protocol and buyback recipient amounts is **not visible from the fee program alone** (see open questions) |
| **Social fee** | n/a (separate mechanism) | Off-trade, `SocialFeePda`-tracked | Claimed via `claim_social_fee_pda(_v2)`, gated by `FeeProgramGlobal.social_claim_authority` and `claim_rate_limit`; not a per-trade bps, appears to be an out-of-band reward/attribution ledger credited by an off-chain/admin process |
| **Donation fee** | n/a (separate mechanism) | Off-trade, `DonationFeePda`-tracked | Escrowed WSOL per `(base_mint, config_id)`, drained via `crank_donation_fee_pda` through the external donation-relay program |

There are also two parallel tier tables inside `FeeConfig`: `fee_tiers` (used when `is_pump_pool == true`, i.e.
canonical bonding-curve-derived pools) and `stable_fee_tiers` (a second tier table whose exact selection condition
could not be confirmed from available sources — see `fees-06-open-questions.md`). Non-canonical/third-party AMM
pools use `flat_fees` instead of any tier table (`fees-04-fee-math-and-formulas.md`).

## naclac mapping (TODO, not yet verified)

- PDA derivations throughout (`fee_config`, `sharing_config`, `social_fee_pda`, `donation_fee_pda`, `buyback_vault`,
  `fee_program_global`, `event_authority`, `creator_vault`/`creator_vault_authority`) should map to naclac's PDA
  derivation macro/attribute (exact syntax TBD — see `naclac-macros/src/accounts.rs`).
- Cross-program reads of `pump`'s `Global`/`BondingCurve` and `pump-amm`'s `GlobalConfig`/`Pool` (the fees program
  IDL re-declares these types itself, at lines under `types` — see `fees-02`) should map to naclac's non-owned
  account wrappers (`naclac-core/src/wrappers/account.rs`) rather than an owned/`init` account type. Note: the
  repo's git status shows `naclac-core/src/wrappers/keyed_ref.rs` was recently deleted from the framework, so do
  not reference that module in the eventual implementation — confirm the current non-owned-account wrapper API in
  `naclac-core/src/wrappers/mod.rs` at implementation time.
- The apparent CPI surface (`pump`/`pump_amm` → `pump_fees` for sharing-config bookkeeping) should map to naclac's
  CPI wrapper (`naclac-core/src/cpi.rs`, `naclac-core/src/wrappers/cpi_handle.rs`); exact call shape TBD pending the
  `pump`/`pump_amm` program docs (out of scope for this fees-only pass).
