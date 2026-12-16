# Pump Fees Program — Fee Math and Formulas

Source: `reference/pump-rust-client/src/math/fees.rs` (read in full — this is the authoritative reference
implementation), `pump-public-docs/docs/FEE_PROGRAM_README.md` (TS formulas with explicit "rust reference:
pump-fees-math::..." comments tying them to the same logic), `BREAKING_FEE_RECIPIENT.md`'s `Global`/`GlobalConfig`
field additions.

All bps (basis points) values are out of `10_000` (confirmed by `InvalidFeeTotal`/`InvalidShareTotal` errors, both
of which check totals against `10_000`).

## 1. Basic fee-amount formula

```rust
fn ceil_div(a: u128, b: u128) -> u128 { a.div_ceil(b) }          // ceiling division
fn fee_amount(amount: u128, basis_points: u64) -> u128 {
    ceil_div(amount * basis_points as u128, 10_000)
}
```

`fee_amount = ceil(amount * bps / 10_000)`. **Rounding direction is always up (ceiling), never down**, and the
multiply happens in `u128` before the division to avoid overflow for large `amount` (this is `amount * bps`, both
promoted to `u128` — `amount` up to `u64::MAX` times `bps` up to `10_000` safely fits in `u128`). This is the single
fee-amount primitive used for protocol fee, creator fee, and (by extension) LP fee — each is computed independently
by calling `fee_amount` with the appropriate bps value on the same base trade amount, not derived from each other.

### Creator-fee special case: "no creator" sentinel

```rust
fn creator_fee_amount(creator: &Pubkey, amount: u128, basis_points: u64) -> u128 {
    if *creator == Pubkey::default() { 0 } else { fee_amount(amount, basis_points) }
}
```

If the coin's `creator` field (or, once migrated, `sharing_config` PDA acting as the creator slot) equals
`Pubkey::default()` (the all-zero pubkey), the creator fee is **hard-coded to zero regardless of the configured
bps** — this is the documented convention for "no creator fee applies to this trade" (e.g. legacy pre-creator-fee
coins that were never backfilled with a `BondingCurve::creator`, per `PUMP_CREATOR_FEE_README.md`).

## 2. Market cap formulas

```rust
// Bonding curve:
fn bonding_curve_market_cap(mint_supply: u64, virtual_quote_reserves: u64, virtual_token_reserves: u64) -> u128 {
    (virtual_quote_reserves as u128) * (mint_supply as u128) / (virtual_token_reserves as u128)
}
// AMM pool:
fn pool_market_cap(base_mint_supply: u64, base_reserve: u64, quote_reserve: u64) -> u128 {
    (quote_reserve as u128) * (base_mint_supply as u128) / (base_reserve as u128)
}
```

Both are **floor division** (plain `u128 / u128`, no `ceil_div`) — market cap is truncated, not rounded up. Both
`debug_assert!` that the divisor (`virtual_token_reserves` / `base_reserve`) is non-zero; in a release build this
assertion is compiled out, so **a production implementation must explicitly guard against division by zero** (see
`fees-05-security-considerations.md`). This matches the TS reference in `FEE_PROGRAM_README.md`, which throws an
explicit `Error("Division by zero: ...")` rather than relying on a debug assertion — i.e. the TS client is stricter
than the Rust reference client here, and the on-chain program's actual behavior on a zero divisor is unconfirmed
(panic vs explicit error vs UB) — flagged in `fees-06-open-questions.md`.

## 3. Tier lookup — `calculate_fee_tier` / `calculate_pump_fee_tier` / `calculate_amm_fee_tier`

```rust
fn calculate_pump_fee_tier(tiers: &[FeeTier], market_cap: u128) -> &Fees {
    let first = &tiers[0].fees;
    if market_cap < tiers[0].market_cap_lamports_threshold {
        return first;
    }
    for tier in tiers.iter().rev() {
        if market_cap >= tier.market_cap_lamports_threshold {
            return &tier.fees;
        }
    }
    first
}
```

(`calculate_amm_fee_tier` in the reference client is byte-identical logic to `calculate_pump_fee_tier` — both exist
as separately named functions but do the same thing; the TS `FEE_PROGRAM_README.md` version is a single shared
`calculateFeeTier` used for both bonding-curve and AMM call sites, confirming this is genuinely one algorithm, not
two different ones despite the Rust client's naming.)

**Algorithm** (assumes `tiers` is sorted ascending by `market_cap_lamports_threshold`, which `update_fee_config` /
`upsert_fee_tiers` enforce on write via `FeeTiersNotSorted`):

1. If `market_cap < tiers[0].threshold`, return `tiers[0].fees` (the lowest tier is also the floor/fallback for
   markets below even the first threshold).
2. Otherwise scan tiers **from highest to lowest** (`.iter().rev()`), and return the `fees` of the **first** (i.e.
   highest-threshold) tier whose `threshold <= market_cap`. This is equivalent to "pick the highest tier whose
   threshold the market cap has reached or exceeded."
3. Fallback to `tiers[0].fees` if the loop somehow finds nothing (defensive; unreachable if step 1's precondition
   holds and the array is non-empty, which `NoFeeTiers` enforces at config-write time).

This is a **step function keyed on market cap**, not a continuous interpolation — crossing a threshold produces a
fee-bps discontinuity (e.g. token market cap ticking from `threshold - 1` to `threshold` lamports can change the
fee rate on the very next trade).

## 4. Which tier table, and tiered-vs-flat selection

### Bonding curve (`compute_bonding_curve_fee_bps`)

```rust
if let Some(cfg) = fee_config {
    let market_cap = bonding_curve_market_cap(mint_supply, virtual_quote_reserves, virtual_token_reserves);
    let fees = calculate_pump_fee_tier(&cfg.fee_tiers, market_cap);
    BondingCurveFeeBps { protocol_fee_bps: fees.protocol_fee_bps, creator_fee_bps: fees.creator_fee_bps }
} else {
    BondingCurveFeeBps { protocol_fee_bps: global.fee_basis_points, creator_fee_bps: global.creator_fee_basis_points }
}
```

- If a `FeeConfig` account exists (i.e. `pump`'s own `FeeConfig` PDA at `[b"fee_config", pump_program_id]` is
  present/deserializable), **always** use the tiered `fee_tiers` table (bonding curves have no notion of
  "non-pump-pool" — every bonding curve is inherently pump-native). `lp_fee_bps` is not consulted at all for
  bonding-curve trades (no LP concept pre-graduation).
- If no `FeeConfig` exists, fall back to the flat `Global.fee_basis_points` / `Global.creator_fee_basis_points`
  fields (the pre-`FeeConfig` legacy fee model documented in `BREAKING_FEE_RECIPIENT.md`).
- **`stable_fee_tiers` is never referenced by this function** — the reference client's bonding-curve path always
  uses `fee_tiers`, never `stable_fee_tiers`. Whether the real on-chain `pump` program ever selects
  `stable_fee_tiers` for some bonding-curve quote-mint configuration is unconfirmed — see open questions.

### AMM (`compute_amm_fee_bps`)

```rust
if let Some(cfg) = fee_config {
    let market_cap = pool_market_cap(base_mint_supply, base_reserve, quote_reserve);
    let fees = if is_pump_pool(base_mint, pool_creator) {
        calculate_amm_fee_tier(&cfg.fee_tiers, market_cap)
    } else {
        &cfg.flat_fees
    };
    AmmFeeBps { lp_fee_bps: fees.lp_fee_bps, protocol_fee_bps: fees.protocol_fee_bps, creator_fee_bps: fees.creator_fee_bps }
} else {
    AmmFeeBps {
        lp_fee_bps: global_config.lp_fee_basis_points,
        protocol_fee_bps: global_config.protocol_fee_basis_points,
        creator_fee_bps: global_config.coin_creator_fee_basis_points,
    }
}
```

- AMM pools **do** distinguish canonical/"pump" pools from third-party pools:
  ```rust
  fn is_pump_pool(base_mint: &Pubkey, pool_creator: &Pubkey) -> bool {
      pda::pump::pool_authority(base_mint).0 == *pool_creator
  }
  ```
  i.e. `pool.creator` (**not** `pool.coin_creator` — a different field, per `BREAKING_FEE_RECIPIENT.md`'s explicit
  warning: *"a canonical pool is defined as a pool whose `pool.creator` (NOT `pool.coinCreator`) is..."*) must equal
  the PDA `[b"pool-authority", base_mint]` derived under the `pump` program. Only canonical pools (created by
  `pump`'s own `migrate` instruction) get tiered fees from `fee_tiers`; every other pool (independently created via
  `pump_amm::create_pool`) gets the flat `flat_fees` regardless of market cap.
- If no `FeeConfig` exists at all, fall back to `pump_amm`'s own `GlobalConfig.lp_fee_basis_points` /
  `protocol_fee_basis_points` / `coin_creator_fee_basis_points`.
- Again, **`stable_fee_tiers` is never referenced** by this function.

## 5. `stable_fee_tiers` / `get_fees(is_new_quote_mint)` selection — RESOLVED

**Resolved 2026-07-23 via direct on-chain execution** (`reference/fee-tier-probe/src/bin/probe5.rs` — full trace in
`fees-06-open-questions.md` #2). `get_fees`'s own internal branching, confirmed against the real deployed bytecode:

```rust
fn get_fees(cfg: &FeeConfig, is_pump_pool: bool, market_cap: u128, is_new_quote_mint: bool) -> Fees {
    if is_pump_pool {
        let table = if is_new_quote_mint { &cfg.stable_fee_tiers } else { &cfg.fee_tiers };
        calculate_fee_tier(table, market_cap)
    } else {
        cfg.flat_fees
    }
}
```

`is_new_quote_mint` only has any effect when `is_pump_pool` is true; `stable_fee_tiers` is used exactly when both
`is_pump_pool && is_new_quote_mint`, confirming "stable" does mean stablecoin-quoted pools as hypothesized. When
`is_pump_pool` is false, `get_fees` always returns `flat_fees` regardless of `is_new_quote_mint` — this is `get_fees`'s
own selection, independent of (and simpler than) `compute_amm_fee_bps`'s client-side `is_pump_pool` derivation in §4
above, which decides whether to CPI into `get_fees` at all in the first place.

## 6. Interaction with `buy`/`sell` slippage (informational, not owned by this program)

Per `BREAKING_FEE_RECIPIENT.md` (dated April 28 update): *"These functions do not include slippage in their
calculations, but the slippage needs to be applied to sol amount for both buy and sell instructions."* — i.e. the
fee math documented above computes the *fee component* only; slippage bounds (`max_sol_cost` / `min_sol_output`
etc.) are enforced by `pump`/`pump_amm` themselves around the fee-inclusive total, not by `pump_fees`. Fully
out of scope for this fee-program-only pass, noted for context when the `pump`/`pump_amm` phases are done.

## 7. Buyback fee — no visible bps

`buy_v2`/`sell_v2` require both a `fee_recipient` (protocol fee target, from 16 possible normal/reserved addresses)
and a `buybackFeeRecipient` (from 8 possible buyback addresses, per `FEE_RECIPIENTS.md`) — two **separate**
destination accounts. Nothing in `Fees`/`FeeConfig`/`Global` exposes a distinct "buyback bps" field split out from
`protocol_fee_bps`. **How the total protocol-fee amount computed via `fee_amount(amount, protocol_fee_bps)` is
divided between `fee_recipient` and `buybackFeeRecipient` (e.g. a fixed sub-split, an entirely separate flat/extra
fee added on top, or something else) cannot be determined from the fees-program source material examined in this
pass** — it may in fact be governed entirely by `pump`/`pump_amm`-side logic outside `pump_fees`'s scope. Flagged in
`fees-06-open-questions.md`; must be resolved when the `pump` program (bonding curve) phase is investigated.

## 8. Summary formula reference (for implementers)

For a bonding-curve trade of `amount` (u64, lamports/base-token-units of the traded side, per the caller's context):

```
fee_bps            = compute_bonding_curve_fee_bps(global, fee_config, mint_supply, virtual_quote_reserves, virtual_token_reserves)
protocol_fee       = fee_amount(amount, fee_bps.protocol_fee_bps)          // ceil(amount * bps / 10_000)
creator_fee        = creator_fee_amount(bonding_curve.creator, amount, fee_bps.creator_fee_bps)  // 0 if creator == default
```

For an AMM trade of `amount`:

```
fee_bps            = compute_amm_fee_bps(global_config, fee_config, base_mint, pool.creator, base_mint_supply, base_reserve, quote_reserve)
lp_fee             = fee_amount(amount, fee_bps.lp_fee_bps)
protocol_fee       = fee_amount(amount, fee_bps.protocol_fee_bps)
creator_fee        = creator_fee_amount(pool.coin_creator, amount, fee_bps.creator_fee_bps)
```

All three fee legs are computed **independently against the same base `amount`** via the shared `fee_amount`
ceiling-division primitive — they are not sequentially deducted from a shrinking remainder (i.e. this is not
"fee-on-fee" compounding; each leg's bps applies to the same underlying trade amount).
