# Pump Bonding Curve — Batch 1 (v2 / variant instructions) progress

Tracks implementation of the 6 real `pump` instructions in batch 1:
`buy_exact_sol_in`, `sell_v2`, `buy_v2`, `buy_exact_quote_in_v2`, `migrate_v2`,
`create_v2`. Source: `pump-public-docs/idl/pump.json` `instructions[]`, read in
full for each of the 6 below. Update this file as state changes, per this
project's CLAUDE.md progress-continuity rule.

Real `pump` has 40 instructions total; we implement 9 real + 1 custom
(`set_buyback_fee_recipients`, deliberately added — the real program has a
`buyback_fee_recipients: [pubkey; 8]` `Global` field but no instruction that
sets it, presumably intentionally admin-only/off-chain; we need one). This
batch adds 6 more toward the remaining 31.

## Status: `buy_exact_quote_in_v2` implemented (2026-08-13)

`instructions/buy_exact_quote_in_v2.rs` written, wired into `lib.rs`/
`instructions/mod.rs`. Combines `buy_exact_sol_in`'s confirmed 4-step
quote-in formula with `buy_v2`'s dual native/SPL fund-flow structure.
Confirmed via `reference/fee-tier-probe/src/bin/probe44.rs`: shares
`buy_v2.rs` as its real source file (panic site
`programs/pump/src/buy_v2.rs:719` when testing `min_tokens_out = 0`),
`market_cap_lamports = 0` (matches `buy_v2`, not `buy_exact_sol_in`),
`trade_size_lamports = spendable_quote_in`, `min_tokens_out` must be `> 0`
(same `BuyZeroAmount` error as `buy_exact_sol_in`). Not yet built/tested.

Batch 1 status: 4 of 6 done (`buy_exact_sol_in`, `buy_v2`, `sell_v2`,
`buy_exact_quote_in_v2`). Remaining: `migrate_v2`, `create_v2`.

## Status: `pump-amm` boost subsystem implemented (2026-08-13)

`migrate_v2`'s real scope was fully settled (`amm-03-boost-mechanism.md`) and
its prerequisite — `pump_amm::init_boost`/`boost_buy_and_burn`/`toggle_boost`/
`set_boost_authority`, `GlobalConfig` fields, `boost_vault` PDA infra — is now
fully implemented and tested in `pump-amm` (`naclac build`/`naclac test` both
pass, 6/6 tests including a real `init_boost` -> `boost_buy_and_burn`
end-to-end run). `migrate_v2` itself in `pump-bonding-curve` is next: real
27-account shape + `remaining_accounts = [boost_vault_authority, boost_vault]`
both already confirmed with certainty (see below), CPIs into `pump_amm::create_pool`
then `pump_amm::init_boost` in sequence, `pool_authority`'s creation rent
funded by `user` directly (not `bonding_curve`'s lamports).

## Status: `sell_v2` implemented (2026-08-13)

`instructions/sell_v2.rs` written, wired into `lib.rs`/`instructions/mod.rs`.
Mirrors `sell.rs`'s native-lamport path (raw `add_lamports`/`sub_lamports` —
correct here, unlike `buy_v2`'s bug, since `bonding_curve`/`creator_vault`/
`user_volume_accumulator` are all this program's own accounts being debited/
credited, not the System-owned `user`) plus the real non-SOL SPL-transfer
path (signed by `bonding_curve`, confirmed via `probe43.rs`). New
`PumpError::SellZeroAmount` added (real name/message, code 6022). Not yet
built/tested.

## Error-naming decision (2026-08-13)

User confirmed: don't chase full real-error-taxonomy parity across the
existing codebase (`buy.rs`/`sell.rs`/etc.'s pre-existing generic
`PumpError` variants like `SlippageExceeded`/`MathOverflow` stay as-is) —
we can't see the real program's source, so guessing where else real error
codes apply isn't productive. Going forward: use the real IDL's confirmed
error name/message where we happen to already know it precisely for a
**newly added** check (as done for `BuyZeroAmount`, `SellZeroAmount`,
`QuoteMintNotWhitelisted`), otherwise keep our own reasonable custom error
(as done for `QuoteMintMismatch`, which has no obvious real equivalent).

## Quote-mint whitelist — confirmed and now enforced (2026-08-13)

Real errors confirm the mechanism precisely: `QuoteMintNotWhitelisted`
(6068), `QuoteMintNotEligibleForWhitelist` (6069, "cannot be added or
removed via whitelist (default or native SOL mint)"), `QuoteMintWhitelistFull`
(6066), `QuoteMintAlreadyWhitelisted` (6067). SOL/WSOL is never stored in
`Global.whitelisted_quote_mints` — hardcoded exclusion, always allowed via
direct address comparison. The array is a genuine fixed `[Address; 1]` in
the real IDL (not a `Vec`) — structurally one non-SOL quote mint at a time,
currently USDC (confirmed live). Governed by real `add_quote_mint`/
`remove_quote_mint(quote_mint: pubkey)` instructions (`authority`-gated,
mutate `Global` directly) — not implemented here, not in batch 1's scope.
**Fixed a real gap**: `buy_v2` initially had no whitelist enforcement at
all — added `require!(is_sol_quote || quote_mint == global.whitelisted_quote_mints[0], QuoteMintNotWhitelisted)`
to both `buy_v2` and `sell_v2`.

## Bonding-curve formula for v2 — confirmed exact (2026-08-13)

Precise arithmetic check (not estimation) against `probe42.rs`/`probe43.rs`'s
real observed `trade_size_lamports`, using the exact real reserve/amount
inputs from those runs:
- `buy_v2`: `ceil(amount * virtual_sol_reserves / (virtual_token_reserves - amount))`
  = 1,398,015 — exact match. Same formula + rounding (`up`) as classic `buy`'s
  `gross_sol_for_tokens_buy`.
- `sell_v2`: `floor(amount * virtual_sol_reserves / (virtual_token_reserves + amount))`
  = 279,587 — exact match. Same formula + rounding (`down`) as classic
  `sell`'s `gross_sol_for_tokens_sell`.
- `sell_v2`'s fee-deduction arithmetic also confirmed exact: gross 279,587 −
  protocol fee 2,657 (1,329 fee-recipient + 1,328 buyback) − creator fee 839
  = 276,091, exactly matching the real observed post-trade USDC balance.

Also confirmed via `probe43.rs` (two cases, both fully successful on the
first run — no debugging needed since `buy_v2`'s lessons already applied):
`sell_v2` follows the identical non-SOL-quote pattern already confirmed for
`buy_v2` (`market_cap_lamports = 0`, cashback routes to
`associated_user_volume_accumulator` when enabled / `associated_creator_vault`
otherwise, `associated_quote_buyback_fee_recipient` needs pre-creating).

## Status: `buy_v2` implemented (2026-08-13)

`instructions/buy_v2.rs` written, wired into `lib.rs`/`instructions/mod.rs`.
Handles both the native-SOL path (mirrors `buy.rs` exactly, including the
`system_program.transfer` fix — raw `add_lamports`/`sub_lamports` on `user`
would fail since `user` isn't owned by this program) and the real
non-SOL SPL-transfer path (confirmed via `probe42.rs`). New
`PumpError::QuoteMintMismatch` added (`UnsupportedQuoteMint`'s doc comment
also corrected — it was stale/blanket-wrong once non-native quote mints
became genuinely supported here; narrowed to describe only its actual
remaining use in `distribute_creator_fees_v2.rs`). Not yet built/tested.

## Status: `buy_exact_sol_in` implemented (2026-08-12)

`instructions/buy_exact_sol_in.rs` written, wired into `lib.rs`/`instructions/mod.rs`.
New `systems::bonding_curve_market_cap_lamports`/`tokens_out_for_net_sol_exact_in`
helpers added to `swap_math.rs`. Two new errors added: `ZeroMinTokensOut`,
`BuyZeroAmount`. Not yet built/tested in WSL — next step.

## Order of attack (decided, not yet started)

1. `buy_exact_sol_in` — smallest new-surface lift, establishes the fee-tier
   CPI pattern already used by `buy`/`sell`.
2. `sell_v2` / `buy_v2` / `buy_exact_quote_in_v2` — share the same new
   accounts once the `buy_exact_sol_in` pattern exists.
3. `migrate_v2` — mostly reuses existing `migrate.rs` logic.
4. `create_v2` — mayhem-mode subsystem, most self-contained/novel, saved for
   last.

## Already-confirmed groundwork (from earlier sessions, re-verified this pass)

- `pump-bonding-curve`'s existing `buy.rs`/`sell.rs` are **not** plain
  SOL-only ports — they already implement `fee_config`/`fee_program` CPI
  (`get_fees_via_cpi` → `pump_fees::get_fees`), `buyback_fee_recipient`
  distribution, `GlobalVolumeAccumulator`/`UserVolumeAccumulator`,
  `is_cashback_coin` cashback routing, and `is_mayhem_mode` event field.
  Batch 1 largely extends this existing pattern rather than building it from
  scratch.
- `pump_fees::FeeConfig`/`get_fees` CPI plumbing (`systems::get_fees_via_cpi`,
  `GetFeesParams`) is already built and proven at runtime (`buy`/`sell` tests
  pass). Batch 1 instructions reuse this unchanged.
- `components::SharingConfig` already exists in `pump-bonding-curve`,
  byte-identical to `pump_fees`'s own `SharingConfig` mirror (`bump, version,
  status: u8 (real is an enum, can't derive bytemuck::Pod for it — documented
  in `pump_fees`'s own file), mint, admin, admin_revoked, shareholders:
  [Shareholder; MAX_SHAREHOLDERS], shareholders_len: u32` — a deliberate,
  already-established Vec→fixed-array translation, not a bug). Currently
  unused by any instruction; batch 1's `sharing_config` account (in
  `buy_v2`/`sell_v2`/`buy_exact_quote_in_v2`) will be the first real use.
- `components::GlobalVolumeAccumulator`/`UserVolumeAccumulator` already exist
  with real IDL-matching fields.

## Fixes applied this pass (framework + field-completeness, not batch-1-specific)

- **`naclac-macros` framework fix**: the `#[derive(Accounts)]` mut-zero-copy
  bump-writeback (`accounts.rs`) unconditionally required any `mut` +
  literal-seed PDA account to carry its own stored `.bump` field, even though
  such a PDA's bump is already a compile-time constant. Added
  `security::is_pda_precomputable` (shared with the existing compile-time PDA
  precompute path) and gated the writeback on it; generalized the writeback
  itself to also cover genuine Borsh `Account<T>` (`.data.bump`), not just
  zero-copy (`.bump`) — parity across all three of naclac's account-storage
  modes. Full workspace (`pump-bonding-curve`, `pump-amm`, `pump-fees`)
  rebuilt/retested clean after this change.
- `pump-bonding-curve::Global`: removed erroneous trailing `bump: u8` (real
  struct has 25 fields, ends at `whitelisted_quote_mints`; the literal
  `[GLOBAL_SEED]` PDA no longer needs a stored bump after the macro fix
  above). `initialize.rs`/`buy.rs`/`sell.rs`/`set_params.rs`/
  `set_buyback_fee_recipients.rs`/`migrate.rs` all switched to bare `bump`.
  `pump_fees`'s own `Global` mirror had the same field added earlier this
  session (to match this file, before the real gap was found) — reverted too.
- `pump-bonding-curve::GlobalVolumeAccumulator`: same erroneous trailing
  `bump: u8` removed (its `[GLOBAL_VOLUME_ACCUMULATOR_SEED]` seed is also
  fully literal — singleton account, no per-mint variance). **Also** added a
  `_reserved_trailing: [u8; 56]` field — this was already probe-confirmed in
  an earlier session (`fees-07-donation-relay-progress.md`: real on-chain
  size is 600 bytes vs. 544 from the documented fields alone) but never
  actually applied to the component; applied now since batch 1 makes this
  account load-bearing.
- `UserVolumeAccumulator`'s `bump: u8` and `_reserved_trailing: [u8; 31]`
  fields were re-checked and are correct as-is: its seed
  (`[USER_VOLUME_ACCUMULATOR_SEED, user.address()]`) has a genuine runtime
  component, so it is NOT compile-time-precomputable — the stored bump is
  still required by the macro. The 31-byte reserved tail is real-size
  probe-confirmed (137 bytes total), already correct.

## `buy_exact_sol_in` — real IDL read in full

**Accounts** (16, in order): `global`, `fee_recipient` (mut), `mint`,
`bonding_curve` (mut), `associated_bonding_curve` (mut), `associated_user`
(mut), `user` (signer, mut), `system_program`, `token_program`,
`creator_vault` (mut), `event_authority`, `program` (= pump's own declared
address, confirmed `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` matches
`pump.json`'s top-level `address`), `global_volume_accumulator`,
`user_volume_accumulator` (mut), `fee_config`, `fee_program`.

**Confirmed real behavioral fact (not guessed)**: no `buyback_fee_recipient`
account anywhere in this instruction's account list. This entry point does
**not** do buyback fee splitting at all — the full `protocol_fee` goes to
`fee_recipient`, unlike `buy`/`buy_v2`. Also no `sharing_config`,
`bonding_curve_v2`, or `pump_authority`-equivalent account — consistent with
this being SOL-only (no quote-mint generalization) and not needing the
CPI-signer account since real Anchor programs derive self-signing PDAs
on-chain (naclac still needs `pump_authority` passed in explicitly for the
`get_fees` CPI, same as `buy`/`sell` already do — this is a naclac-only
divergence already established, not something to match away).

**Args**: `spendable_sol_in: u64`, `min_tokens_out: u64`, `track_volume:
OptionBool`.

**Real quote formula, verbatim from the IDL's own doc comment** (no probing
needed — this is directly authoritative):

```
Given total_fee_bps = protocol_fee_bps + creator_fee_bps (creator_fee_bps
is 0 if no creator), floor(a/b) = integer division, ceil(a/b) = (a+b-1)/b:

1. net_sol = floor(spendable_sol_in * 10_000 / (10_000 + total_fee_bps))
2. fees = ceil(net_sol * protocol_fee_bps / 10_000)
         + ceil(net_sol * creator_fee_bps / 10_000)
3. if net_sol + fees > spendable_sol_in:
       net_sol = net_sol - (net_sol + fees - spendable_sol_in)
4. tokens_out = floor((net_sol - 1) * virtual_token_reserves
                       / (virtual_sol_reserves + net_sol - 1))
```

Also documented: rent for `creator_vault` (`rent.minimum_balance(0)`) and
`user_volume_accumulator` (`rent.minimum_balance(UserVolumeAccumulator::LEN)`)
must be covered by the payer separately — informational, not a new
constraint beyond what `init_if_needed` already requires.

### Fee-CPI circularity — RESOLVED (2026-08-12), confirmed via real mainnet transaction

Settled with certainty via `reference/donation-fee-pda-probe/src/bin/inspect_buy_exact_sol_in_tx.rs`
(RPC-fetched, real, successful mainnet transaction — signature
`jN5iP8CqyrQ7wSNiGBAeD6R9XzbzWP8Hixvg9Qka9XAGu5pzQ7E4MWHcxUEdGsboe4H6zJKkBJ42qAbsEt2THM5`),
decoding the nested `get_fees` CPI's raw instruction data directly (base58
`6E5CZKNB2G93HZWUv91Biqgv8ZoAPJDRnPz5LBEKxskK83H`, decoded: discriminator
`[231,37,126,85,207,91,63,52]` confirmed, `is_pump_pool=true`,
`market_cap_lamports=40,260,950,605`, **`trade_size_lamports=300,000,000`**,
`is_new_quote_mint=false`) against the top-level instruction's own
`spendable_sol_in=300,000,000` (decoded from the same tx's raw instruction
data) — **exact match, not inference**.

**Confirmed formula**: `pump.so`'s real `buy_exact_sol_in` calls `get_fees`
with `trade_size_lamports = spendable_sol_in` (the caller's declared budget),
not `net_sol` or any other derived value. Cross-checked further: the same
tx's emitted `TradeEvent`'s `sol_amount` (net_sol) decoded to `296,296,296`,
which exactly equals `floor(300,000,000 * 10000 / 10125)` using the same
tx's `get_fees` return value (`protocol_fee_bps=95`, `creator_fee_bps=30`,
total=125bps) — confirms the full 4-step formula end-to-end, not just the
CPI input.

**Implementation directive**: `buy_exact_sol_in` should call `get_fees_via_cpi`
with `trade_size_lamports = args.spendable_sol_in`, then apply the
documented 4-step formula using the returned `total_fee_bps` to compute
`net_sol`/`tokens_out`.

Also found along the way (both required to even get a successful real
transaction, useful precedent for `sell_v2`/`buy_v2`/`buy_exact_quote_in_v2`
too): real `buy_exact_sol_in` needs `bonding_curve_v2` (readonly) then
`buyback_fee_recipient` (writable) appended as **undocumented remaining
accounts** beyond the IDL's own 16-account list — same pattern already
established for classic `buy`/`sell`. 18 real accounts total, confirmed via
this same transaction.

**Full litesvm end-to-end replay also now confirmed successful** (not just
the real-transaction decode) — `reference/fee-tier-probe/src/bin/probe41.rs`,
cloning real `global`/`fee_config`/`bonding_curve`/`mint`/
`associated_bonding_curve` bytes from mainnet for the exact mint above,
succeeds with `get_fees` CPI showing `trade_size_lamports == spendable_sol_in`
again, `tokens_out` credited correctly. The root cause of every earlier
failure (both the hand-fixtured `probe40.rs` and the first several real-data
`probe41.rs` attempts) turned out to be trivial and unrelated to the formula
entirely: **`min_tokens_out` must be `> 0`** — real `buy_exact_sol_in` has a
`require_gt!(min_tokens_out, 0)` check (thrown as the same `BuyZeroAmount`
error, misleadingly suggesting the trade *amount* was zero), and every probe
attempt had it hardcoded to `0`. **Implementation directive**: our own
`buy_exact_sol_in` must reject `min_tokens_out == 0` outright — real callers
cannot request "no slippage protection."

## `sell_v2` / `buy_v2` / `buy_exact_quote_in_v2` — real accounts (26-27 each)

All three share the same account shape: `global`, `base_mint`, `quote_mint`,
`base_token_program`, `quote_token_program`, `associated_token_program`,
`fee_recipient`, `associated_quote_fee_recipient`, `buyback_fee_recipient`,
`associated_quote_buyback_fee_recipient`, `bonding_curve`,
`associated_base_bonding_curve`, `associated_quote_bonding_curve`, `user`,
`associated_base_user`, `associated_quote_user`, `creator_vault`,
`associated_creator_vault`, `sharing_config`, `global_volume_accumulator`
(buy variants only, not `sell_v2`), `user_volume_accumulator`,
`associated_user_volume_accumulator`, `fee_config`, `fee_program`,
`system_program`, `event_authority`, `program`.

Args: `buy_v2` → `amount: u64, max_sol_cost: u64` (token-amount-exact, like
existing `buy` but quote-mint-generalized); `buy_exact_quote_in_v2` →
`spendable_quote_in: u64, min_tokens_out: u64` (quote-mint-generalized
sibling of `buy_exact_sol_in`, same formula shape expected); `sell_v2` →
`amount: u64, min_sol_output: u64`.

## `buy_v2` non-SOL-quote mechanics — RESOLVED (2026-08-13), verified via probe42.rs

**Important correction**: `BUY.md`/`SELL.md`/`CREATOR_FEE_SHARING.md` in
`pump-public-docs` ARE genuinely the v2 docs (their own titles say "Buy V2"/
"Sell V2") — but they don't resolve every real behavioral question (notably
cashback routing and `sharing_config`'s actual necessity), so everything
below was verified independently via `reference/fee-tier-probe/src/bin/probe42.rs`,
not assumed from the docs.

Real `Global.whitelisted_quote_mints[0]` fetched fresh from mainnet (not
guessed) = `EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v` — real USDC. Only
one non-SOL quote mint is whitelisted at a time (`[Address; 1]`).

`probe42.rs` builds a synthetic bonding curve with `quote_mint = USDC` and
calls the REAL deployed `pump.so` + `pump_fees.so` bytecode directly in
litesvm — since it's the real bytecode executing, results are genuine
program behavior, not simulation of assumptions. Two cases run
(`is_cashback_coin` false/true), both fully successful end-to-end.

**Confirmed real facts**:
- **`sharing_config` is genuinely NOT required/read** for a coin that hasn't
  opted into fee-sharing — left nonexistent throughout both test cases, no
  error at any point. Pure account-shape parity for standard (non-shared)
  coins, same category as `bonding_curve_v2`.
- **Cashback routing for non-SOL quotes differs from the SOL-only path**:
  `user_volume_accumulator.cashback_earned` stayed `0` in both cases — for a
  non-SOL quote, cashback is purely "credit `associated_user_volume_accumulator`
  with quote tokens," NOT the SOL-path's "increment `cashback_earned` +
  credit native lamports." `PUMP_CASHBACK_README.md`'s "Pump program uses
  native lamports" claim is accurate only for the classic/SOL-only path, not
  for `buy_v2` on a non-SOL quote.
- **`associated_creator_vault` genuinely receives the creator-fee token
  transfer** (confirmed nonzero balance post-trade in the non-cashback case,
  zero when cashback redirects it instead) — not just shape parity.
- **`creator_vault` (the native PDA, not its ATA) still receives a small
  native-SOL top-up** regardless of quote mint — matches the docs' "rent-exempt
  top-up if needed", confirmed via decoded inner instruction
  (`System::Transfer`, small amount, to `creator_vault` directly) — NOT a fee
  payment, just rent-exemption maintenance.
- **`associated_quote_buyback_fee_recipient` is NOT auto-created** by the
  program (unlike `associated_quote_fee_recipient`/`associated_creator_vault`,
  which both get a real `CreateIdempotent` CPI) — caller must pre-create it.
  (First probe42 run failed with `InvalidAccountData` on exactly this
  transfer before this was known; fixed by pre-creating it.)
- **Real transfer order**: base tokens to buyer first, then `creator_vault`
  SOL rent top-up, then 4 quote-side `TransferChecked` calls in this order:
  creator_fee/cashback, net amount to `associated_quote_bonding_curve`,
  protocol fee-recipient share, buyback share.
- **`get_fees` args for `buy_v2`**: `market_cap_lamports = 0` (matches
  classic `buy`'s convention, NOT `buy_exact_sol_in`'s real-nonzero
  pattern — the amount-exact instructions use 0, the quote-budget-exact ones
  compute a real market cap), `trade_size_lamports` ≈ the constant-product
  `net_sol` value (small ~0.04% gap in the probe's own numbers, plausibly
  from the synthetic test reserves rather than a formula difference — not
  investigated further since it's immaterial at this precision).

## Scope decision needed — NOT decided yet

`buy_v2`/`sell_v2`/`buy_exact_quote_in_v2` genuinely generalize to **any**
quote mint (not just SOL) — real accounts include `associated_quote_*` ATAs
and dual `base_token_program`/`quote_token_program` routing. This is a much
larger lift than a thin variant: it means real SPL-token transfers for the
quote side instead of native lamport `sub_lamports`/`add_lamports` (what
`buy`/`sell` do today), for arbitrary mints.

Two options:
1. **Full generalization now** — implement real arbitrary-quote-mint
   support, matching real `pump` exactly for these 3 instructions.
2. **Scope to SOL-quote only for now** — implement the v2 instructions'
   full account/arg shape (so they're callable and complete for the
   SOL-quote case, matching `buy`/`sell`'s existing scope), explicitly
   deferring arbitrary-quote-mint support the same way `bonding_curve`'s
   `quote_mint` field itself has been SOL-only so far.

Not picking either silently — this changes the size of the batch
substantially and should be the user's call.

## `create_v2` non-SOL quote mint support — implemented (2026-08-20)

Real gap found while building the `add_quote_mint`/`remove_quote_mint`
whitelist instructions and trying to test them end-to-end: `create.rs`/
`create_v2.rs` both hardcoded `bonding_curve.quote_mint = Address::default()`
with no way to create a non-SOL-paired curve at all — meaning
`whitelisted_quote_mints` couldn't be exercised by any real trade path.
Checked against the real protocol before assuming this was a framework gap
to fix: `pump-public-docs/README.md` confirms this is real, permanent
behavior for classic `create` (quote-mint generalization was announced as
v2-only, existing/legacy coins stay native-SOL forever) — no change needed
there. `create_v2` does support it, but via 3 optional `remaining_accounts`
(`quote_mint`, `associated_quote_bonding_curve`, `quote_token_program`,
documented in `pump-public-docs/docs/instructions/COIN_CREATION.md`, not in
the plain IDL) rather than a declared arg.

Confirmed via `reference/fee-tier-probe/src/bin/probe64.rs` against real
deployed `pump.so`, not the docs alone — the docs and the real IDL's own
error enum disagree on one point:
- `quote_token_program` must be the legacy SPL Token program exactly —
  passing Token-2022 hits real, live `Custom(6064)` (`InvalidQuoteTokenProgram`,
  "Create v2: quote token program must be legacy SPL Token"), contradicting
  `COIN_CREATION.md`'s "not necessarily legacy Token" wording. User's own
  call independently matched this before the probe confirmed it ("it absurd
  having a quote token as a token 2022").
- A non-SOL-paired curve's `bonding_curve.virtual_quote_reserves` seeds from
  `Global.initial_virtual_quote_reserves` (confirmed exactly:
  `4,292,000,000` both sides), not `initial_virtual_sol_reserves` — matches
  `README.md`'s claim.
- Real `create_v2` itself creates `associated_quote_bonding_curve` (not the
  caller) via a real, non-idempotent `Create` CPI.

**Implemented in `create_v2.rs`**: real `create_v2`'s 3 optional
remaining-accounts are re-expressed as naclac's own declarative `Option<T>`
account fields instead (`quote_mint: Option<InterfaceAccount<Mint>>`,
`quote_token_program: Option<UncheckedAccount>`, `associated_quote_bonding_curve:
Option<UncheckedAccount>`) — not read from `ctx.remaining_accounts` — so the
generated client SDK gets real typed, IDL-visible support (a `CreateV2Accounts`
field + automatic sentinel handling per naclac's `naclac-macros/docs/optional-accounts-plan.md`)
instead of every caller having to hand-build an `AccountMeta` list. Handler
requires all-`Some` or all-`None` together, hard-requires legacy Token,
treats `WSOL_MINT` the same as omitting them (SOL-paired), otherwise
requires the mint to be in `Global.whitelisted_quote_mints` (reusing
`QuoteMintNotWhitelisted`, same check `buy_v2`/`sell_v2` already use) and
creates the quote-side ATA.

`add_quote_mint`/`remove_quote_mint`/`set_virtual_quote_reserves` also
implemented (`Global.whitelisted_quote_mints` grown from `[Address; 1]` to
`[Address; 2]`, `extend_account`'s `realloc::any_of` mechanism used to grow
the real devnet `Global` in place — see `bonding-curve-04-open-questions.md`
item 7; `set_virtual_quote_reserves` was a second real gap found while
building the test for this — `Global.initial_virtual_quote_reserves` had no
setter at all, so every non-SOL curve would start with `virtual_quote_reserves
= 0`, matching the real protocol's own dedicated instruction, real accounts
`global`/`authority` only, no event in the real IDL).

**Fully verified 2026-08-20, both litesvm and real devnet**:
- litesvm: `pump_test.rs`'s `add_quote_mint_enables_and_remove_quote_mint_disables_create_v2_with_that_mint`
  — add mint -> `create_v2` succeeds, `bonding_curve.quote_mint`/`virtual_quote_reserves`
  correct -> remove mint -> fresh `create_v2` fails `Custom(6005)`
  (`QuoteMintNotWhitelisted`).
- Real devnet: ported into `pump_lifecycle_test.rs`'s `full_lifecycle` (same
  add-use-remove cycle, self-contained so `Global.whitelisted_quote_mints` is
  left as this run found it), using a real `create_mint` call (not a litesvm
  fixture) for the mimic-SOL quote mint. Required an actual `naclac deploy`
  of the updated binary first — the first attempt failed with
  `NaclacError::InvalidInstructionData` (3012) because the devnet program was
  still pre-session; after deploying, the exact same sequence succeeded:
  `add_quote_mint`, `set_virtual_quote_reserves`, `create_v2` (whitelisted,
  succeeds, real `associated_quote_bonding_curve` created via legacy Token),
  `remove_quote_mint`, `create_v2` (now-removed mint, fails `Custom(0x1775)` =
  6005). Matches the litesvm run exactly.

## `migrate_v2` — real accounts (27), args: none

`global`, `withdraw_authority`, `base_mint`, `quote_mint`, `bonding_curve`,
`associated_base_bonding_curve`, `associated_quote_bonding_curve`, `user`,
`system_program`, `pump_amm`, `pool`, `pool_authority`,
`pool_authority_mint_account`, `pool_authority_quote_account`,
`amm_global_config`, `lp_mint`, `user_pool_token_account`,
`pool_base_token_account`, `pool_quote_token_account`, `base_token_program`,
`quote_token_program`, `token_2022_program`, `associated_token_program`,
`pump_amm_event_authority`, `rent`, `event_authority`, `program`.

Same empty-`args` convention as real `migrate` (all bumps caller-supplied via
our own `MigrateArgs`-style struct, per naclac's on-chain-search ban). Shape
is very close to existing `migrate.rs` — main difference is `quote_mint`
generalized away from the hardcoded `WSOL_MINT`, `pool_authority_wsol_account`
renamed/generalized to `pool_authority_quote_account`, and explicit
`quote_token_program` routing. Depends on the same scope decision above (if
quote-mint stays SOL-only, `migrate_v2` degenerates to close to `migrate.rs`
as-is with cosmetic account renames).

### `migrate_v2` remaining_accounts — RESOLVED with certainty (2026-08-13), real mainnet transaction

`probe45.rs` (litesvm, real bytecode) got a persistent `NotEnoughRemainingAccounts`
(6027) and two hand-tried hypotheses (`[creator, creator_quote_ata]`, then
that plus `boost_vault_authority`/`boost_vault` appended as 2 more) gave
inconclusive/worse results. Settled by decoding a real, successful,
already-executed `migrate_v2` transaction directly from mainnet (signature
`2buaKvMn3vPH6DfnVeaMCv56PbVC31hQPuRETDL17VrpX3HgB7TwcxzdyH8Qh4Nw8qr8fxW2asoZgtbVgHNsBU51`,
`meta.err: null`, fetched/decoded directly via RPC + hand-rolled JS, not
through a WSL probe) — ground truth, not another guess.

**`migrate_v2.remaining_accounts` = exactly `[boost_vault_authority,
boost_vault]` (2 accounts).** The earlier `[creator, creator_quote_ata]`
hypothesis was wrong — it happened to get past the account-count check
(right count, wrong content) but was never actually validated content-wise
at that checkpoint.

This real transaction's own top-level accounts (all 29, matched positionally
against the real IDL's declared 27 plus the 2 remaining): `global`=
`4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf`, `withdraw_authority`=
`39azUYFWPz3VHgKCf3VChUwbpURdCHRxjWVowf5jUJjg` (matches the real `Global.withdraw_authority`
already confirmed in an earlier session), `quote_mint` =
`So11111111111111111111111111111111111111112` (WSOL — this particular real
example is SOL-paired, not USDC-paired, but the remaining-accounts shape is
not expected to depend on quote mint since `init_boost` always needs its own
`boost_vault`/`boost_vault_authority` regardless), `base_token_program` =
Token-2022 (confirms this coin used `create_v2`/mayhem-capable minting),
`quote_token_program` = classic Token (correct for WSOL). Then
`remaining_accounts[0]` = `AQwt9neJHyJTPXtKfiWKU4UgdFY4DP3yrdzZLYZ45DLF`,
`remaining_accounts[1]` = `6CHAhtbc7LFAuxarA9ac9A9GfhwAUs2jZm5CzEoHEpSc`.

Cross-confirmed via `meta.innerInstructions`, which contains two nested
`pump_amm` CPIs from this single `migrate_v2` call: an 18-account one
(`create_pool`, accounts match `migrate_v2`'s own 27-list 1:1 for the
overlapping fields) and a 14-account one matching `init_boost`'s real IDL
account list exactly, with `remaining_accounts[0]`/`[1]` landing precisely
in `init_boost`'s `boost_vault_authority`/`boost_vault` slots (positions 8/9
of 14) — not `creator`/`creator_quote_ata` as previously guessed.
**Correction to `amm-03-boost-mechanism.md`'s originally-documented
`init_boost` account list**: positions 8/9 are `boost_vault_authority`/
`boost_vault`, and position 10 is `quote_token_program` (not
`base_token_program` as first written — makes sense, `boost_vault` is a
quote-mint ATA). Also confirmed: `init_boost`'s own `creator` account slot
(position 3) is filled with `pool_authority`'s address, not the bonding
curve's original coin creator — an observed real fact, not yet understood
architecturally beyond "that's what the real program passes."

Also re-confirms (independently, via real mainnet data, not just the litesvm
probe) the earlier finding that `pool_authority`'s account-creation rent is
funded by `user` directly: `meta.innerInstructions` includes a
`System::Transfer` from `user` to `pool_authority` at the expected point in
the sequence.

Both `remaining_accounts[0]`/`[1]` (`AQwt9neJ...`/`6CHAhtbc7...`) returned
`null` from a follow-up `getAccountInfo` check (accounts don't currently
exist on-chain) — consistent with, not contradicting, their roles:
`boost_vault_authority` is documented as a bare signing/seed PDA with no
stored data (fine to never be funded), and `boost_vault` (a WSOL ATA) being
absent now is consistent with it having been closed later (WSOL ATAs are
commonly closed after unwrapping) rather than evidence against the mapping,
since the position/role match against `init_boost`'s real IDL account list
is already exact independent of this check.

**Implementation directive**: `migrate_v2`'s `remaining_accounts` must be
exactly `[boost_vault_authority, boost_vault]`, both derived the same way
`init_boost` itself derives them (`boost_vault_authority` seeds
`[b"boost_vault", pool]` under `pump_amm`; `boost_vault` = ATA of
`(boost_vault_authority, quote_token_program, quote_mint)`) — this settles
`migrate_v2`'s real scope with certainty; per the user's standing "no
half-done instructions" directive, `pump_amm::init_boost` must be fully
implemented (not stubbed) before `migrate_v2` can be considered complete.

### `migrate_v2`'s real quote-reserve split — confirmed exact (2026-08-13)

`probe45.rs`, rerun twice with different `real_quote_reserves` values (5,000,000,000
then 17,300,000,000 — deliberately non-round the second time, specifically
to disambiguate a percentage-split hypothesis from a fixed-amount one)
succeeded both times and gave, in both runs, the exact same ratio:

- `pool_quote_token_account` (the new AMM pool's quote side) receives
  **exactly 80%** of `bonding_curve.real_quote_reserves`
  (`4,000,000,000`/`5,000,000,000`; `13,840,000,000`/`17,300,000,000`).
- `boost_vault` receives **exactly the remaining 20%**
  (`1,000,000,000`; `3,460,000,000`).
- `pool.virtual_quote_reserves` (i128) after migration is set to **exactly
  the amount that landed in `boost_vault`** in both runs — i.e. `init_boost`
  (or `migrate_v2` itself, before/around the `init_boost` CPI) records
  whatever real quote ended up in `boost_vault`, not a separately-computed
  number.
- `associated_quote_bonding_curve` (the old bonding curve's quote ATA) is
  left with `0` — the full `real_quote_reserves` balance is moved out, none
  left behind.
- `bonding_curve`'s own native lamport balance is unchanged after migration
  (confirms, again, that `pool_authority`'s creation rent does NOT come from
  `bonding_curve`'s lamports — funded by `user` directly, already established
  above).

Since this 80/20 ratio isn't backed by any config field found in `pump_amm`'s
real `GlobalConfig`/`Pool` account layouts (no `boost_percentage`/
`boost_basis_points`-style field exists in either), it's most likely a
hardcoded constant inside `migrate_v2`'s own real implementation (not
`init_boost`'s, since `init_boost` itself takes zero args) — **implementation
directive**: `migrate_v2` should transfer 80% of `real_quote_reserves` to
`pool_quote_token_account` and 20% to `boost_vault` (both from
`associated_quote_bonding_curve`, leaving it at 0), then the nested
`init_boost` CPI reads `boost_vault`'s resulting balance to set
`pool.virtual_quote_reserves`.

## `create_v2` — real accounts (16), args below

`mint`, `mint_authority`, `bonding_curve`, `associated_bonding_curve`,
`global`, `user`, `system_program`, `token_program`,
`associated_token_program`, `mayhem_program_id`, `global_params`,
`sol_vault`, `mayhem_state`, `mayhem_token_vault`, `event_authority`,
`program`.

Args: `name: string, symbol: string, uri: string, creator: pubkey,
is_mayhem_mode: bool, is_cashback_enabled: OptionBool`.

**Mayhem mode was already investigated and deliberately deferred** in an
earlier session (`fees-07-donation-relay-progress.md`, "Mayhem mode —
investigated, deliberately deferred to a future pump-agents program"):
pump.fun's own autonomous AI trading agent, mints an *additional* 1B tokens
for agent-only trading, isolated accounting via separate `reservedFeeRecipient`
+ Token-2022 vaults, only enable-able at creation. This is a large,
self-contained subsystem — the standing decision was to defer it, not build
it as part of this framework's scope.

**Implication for `create_v2`**: implement the instruction's account/arg
shape and non-mayhem behavior (same as existing `create.rs` plus
`is_cashback_enabled`), but reject or no-op the mayhem-specific accounts/path
when `is_mayhem_mode` is true, rather than building the real mayhem CPI —
consistent with the standing deferral decision. Confirm this reading with the
user before implementing, since it's a scope call, not a fact to infer.

## Decisions (2026-08-12)

1. **`buy_exact_sol_in` fee-CPI circularity** — user asked to probe it rather
   than proceed on the hypothesis. The litesvm-based `probe40.rs` hit a
   persistent, reserve/scale-independent `BuyZeroAmount` at `buy.rs:56` that
   several rounds of fixture adjustment couldn't resolve — root cause not
   identified (some account/data-content assumption is wrong, not a real
   formula issue). Switched to fetching and decoding a real, successful
   mainnet transaction instead (`inspect_buy_exact_sol_in_tx.rs`) — **fully
   resolved this way**, see below.
2. **`buy_v2`/`sell_v2`/`buy_exact_quote_in_v2` scope** — user confirmed:
   full real-program parity (arbitrary quote mint), not SOL-only. This is a
   real size increase over `buy`/`sell` (genuine SPL transfers for the quote
   side, dual `base_token_program`/`quote_token_program` routing,
   `associated_quote_*` accounts, `sharing_config`-based creator-fee
   splitting, `associated_creator_vault` instead of a lamport-only PDA) —
   flagging the size honestly, not a blocking issue, just more sub-research
   needed at implementation time (real `sharing_config` read logic, real
   non-SOL creator-vault behavior).
3. **`create_v2` mayhem mode** — user confirmed: remove entirely, not just
   defer. Our `create_v2` will not accept `is_mayhem_mode` as an arg at all
   and will not include any of the 5 mayhem-specific accounts
   (`mayhem_program_id`/`global_params`/`sol_vault`/`mayhem_state`/
   `mayhem_token_vault`) — a deliberate shape divergence from the real IDL
   (which always has them), not a rejected-at-runtime toggle. Matches
   `set_buyback_fee_recipients`-style precedent of this codebase adding/
   removing surface area deliberately rather than mirroring the real account
   list unconditionally.

## Resolved this pass (no probe needed)

- **`OptionBool` is not actually an `Option`** — confirmed via
  `pump.json`'s `types[]`: `OptionBool` is `struct OptionBool(bool)`, a
  single required bool with no `None` state despite the name. Resolves the
  earlier open question about `track_volume: OptionBool` semantics — it's a
  plain bool, same as our existing `buy`/`sell`'s `track_volume: Bool` arg
  already handles (accepted for call-shape parity, no functional effect,
  per `buy.rs`'s own existing comment). No special handling needed for the
  v2 instructions' `track_volume`/`is_cashback_enabled` args beyond that.

## Test-suite gap inventory and test-writing order (2026-08-14)

Before writing any batch-1 tests, did a full inventory of `pump_test.rs`
against `instructions/mod.rs`: 8 of 15 `pump` instructions had no test at
all. User-directed order: `buy_v2` first, then `sell_v2`, then `migrate_v2`
built on real state from an actual `buy_v2` call chain (not synthetic
account injection) — explicitly rejecting a direct-account-injection
shortcut for `migrate_v2` testing.

Still untested (separate, real, not-yet-addressed gap — not dropped):
`migrate_bonding_curve_creator`, `distribute_creator_fees`,
`distribute_creator_fees_v2`, `buy_exact_sol_in`, `buy_exact_quote_in_v2`.

## Status: `buy_v2` test written and passing (2026-08-14)

`buy_v2_purchases_tokens_and_updates_reserves` added to `pump_test.rs`
(SOL-quote path via `WSOL_MINT`, `setup_tradeable_bonding_curve` +
manually-created quote-side ATAs + an injected `global_volume_accumulator`
fixture). Surfaced two real bugs while getting it to pass, both fixed:

- **`global_volume_accumulator` fixture requirement**: the account needs a
  real-discriminator-prefixed 600-byte fixture injected via
  `provider.set_account`, or the account-loading `ConstraintOwner` check
  fails before the handler body even runs. Added
  `global_volume_accumulator_account_data()` helper to `pump_test.rs`.
- **Missing `#[account(mut)]` on `fee_recipient`/`buyback_fee_recipient`,
  a regression vs. `buy.rs`/`sell.rs`/`buy_exact_sol_in.rs`**: any
  `UncheckedAccount` used as `&mut` inside a native-lamport
  `system_program.transfer(...)` CPI in the handler body must be declared
  `mut` at the struct level, or litesvm rejects the CPI with
  `PrivilegeEscalation` ("writable privilege escalated"). Verified with
  full-context greps across all 6 relevant files (`buy.rs`, `sell.rs`,
  `buy_exact_sol_in.rs` were already correct on both fields); fixed the 3
  files written this session — `buy_v2.rs`, `sell_v2.rs`,
  `buy_exact_quote_in_v2.rs` — by adding `#[account(mut)]` above
  `fee_recipient` and `mut,` inside `buyback_fee_recipient`'s existing
  `#[account(...)]` block, in all three. `naclac build && naclac test`
  confirmed clean after the fix: 10/10 tests pass, including
  `buy_v2_purchases_tokens_and_updates_reserves`.

Also fixed along the way (pre-existing, unrelated to batch 1, surfaced by
adding `migrate_v2.rs`/writing this test): forward-reference compile bugs
in `buy_exact_sol_in.rs` (`associated_user`/`user` ordering) and
`buy_v2.rs`/`sell_v2.rs`/`buy_exact_quote_in_v2.rs` (`fee_config`/`program`
ordering) — naclac's account-loading codegen generates `let` bindings in
struct declaration order, so a field referencing another field in its
`seeds`/`associated_token::authority` constraint must be declared after it.
Also fixed a `GlobalConfig` fixture-size mismatch breaking the pre-existing
classic `migrate` test, after `pump-amm`'s real `GlobalConfig` grew for the
boost subsystem.

## Status: `sell_v2` test written and passing (2026-08-14)

`sell_v2_returns_tokens_and_updates_reserves` added to `pump_test.rs`,
reusing `buy_v2`'s test setup pattern: the test user first calls `buy_v2`
(SOL-quote) to acquire real base tokens, then calls `sell_v2` to sell half
of them, asserting the reserve deltas move in the expected directions and
the user's final base balance is `buy_amount - sell_amount`. Passed on the
first `naclac test` run — no new bugs surfaced (unlike `buy_v2`'s test,
which found the `global_volume_accumulator` fixture and `mut`-declaration
bugs). 11/11 tests pass, `naclac build`/`naclac test` both clean, no
warnings.

**Next step**: build `migrate_v2`'s test on top of real state from an
actual `buy_v2`/`sell_v2` call chain (per the user's explicit "no synthetic
account injection" direction for this specific instruction) — buy enough
of the bonding curve's `real_token_reserves` to trigger `complete = true`
(same graduation mechanism the existing classic `migrate` test already
uses), enable migration via `set_params`, then call `migrate_v2` and assert
the confirmed 80/20 quote-reserve split into `pool_quote_token_account`/
`boost_vault` and the resulting `pool.virtual_quote_reserves`.

## Real bug found and fixed: `buy_v2`/`sell_v2`'s SOL-quote path never funded `associated_quote_bonding_curve` (2026-08-14)

While chaining `buy_v2` -> `migrate_v2` for the latter's test (per the
user's "build on real state, not synthetic injection" directive), found
that `migrate_v2` would have silently migrated **zero** real quote value
for a SOL-paired curve. Root cause: `buy_v2`'s SOL-quote branch (as
originally written) credited native lamports directly onto `bonding_curve`
itself (mirroring classic `buy.rs`), never touching
`associated_quote_bonding_curve` (the WSOL ATA) — but `migrate_v2.rs`
sources the quote amount to migrate purely from
`associated_quote_bonding_curve.amount()` (a real SPL balance read, with no
lamport-wrap step the way classic `migrate.rs` has). The native SOL would
have stayed stranded on `bonding_curve` while `real_quote_reserves` got
zeroed as if migration succeeded.

`buy_v2.rs`'s own doc comment had already flagged its SOL-quote assumption
as unverified ("not independently probed... flagged here for visibility").
The real, decoded mainnet `migrate_v2` transaction (signature
`2buaKvMn...`, already documented above) was itself SOL-paired and
succeeded with real nonzero pool balances — only possible if real `buy_v2`
deposits genuine WSOL into `associated_quote_bonding_curve` for SOL-paired
coins too, not native lamports. Surfaced to the user immediately per this
project's CLAUDE.md; user chose (over "add a wrap step to `migrate_v2`
only" or "investigate further") to make `buy_v2`/`sell_v2` **fully
SPL-uniform**: no native-lamport special case for any quote mint,
including SOL.

**Fix applied** (`buy_v2.rs`, `sell_v2.rs`):
- `buy_v2`: for `is_sol_quote`, wraps the user's native-SOL payment
  (`total_cost` lamports) into their own `associated_quote_user` WSOL ATA
  via `system_program.transfer` + `naclac_lang::token::sync_native`, then
  falls through to the exact same SPL-`transfer_checked` fund flow already
  used for every non-SOL quote mint. The former native-lamport branch
  (direct `system_program.transfer` to `bonding_curve`/`fee_recipient`/
  `buyback_fee_recipient`/`user_volume_accumulator`/`creator_vault`, plus a
  `cashback_earned` counter increment) is gone entirely — cashback for
  `buy_v2` now uniformly credits `associated_user_volume_accumulator` with
  quote tokens regardless of quote mint, never the counter (that mechanism
  stays exclusive to classic `buy`/`sell`).
- `sell_v2`: the native-lamport branch is gone entirely — always runs the
  SPL-`transfer_checked_signed` chain from `associated_quote_bonding_curve`.
  For a SOL-paired coin the user simply receives real WSOL in
  `associated_quote_user`, theirs to unwrap, same as any other quote mint.
- Corrected several field-level doc comments in both files that had
  described behavior no longer true after this fix (`fee_recipient`/
  `creator_vault` as lamport-transfer destinations — they're now purely PDA
  seed material for their respective ATAs' `associated_token::authority`;
  `creator_vault`'s claimed "native-SOL rent-exempt top-up" was actually
  never implemented in either file even before this fix — a preexisting
  stale comment, corrected now since directly touched).

Rebuilt/retested in WSL: 11/12 pass, confirming `buy_v2`/`sell_v2`'s
existing tests are unaffected by the fund-flow change. `migrate_v2`'s new
test failed immediately (`Unauthorized`, 4720 CU, before the handler body
even runs) — a second, separate bug surfaced by finally exercising
`migrate_v2` end-to-end for the first time.

## Second bug found and fixed: `migrate_v2`'s declarative `quote_mint = quote_mint` constraint can't express the SOL-default exception (2026-08-14)

`migrate_v2.rs`'s `bonding_curve` field used naclac's declarative
relational-check attribute (`#[account(... quote_mint = quote_mint)]`)
instead of `buy_v2`/`sell_v2`'s manual `require!` pattern for the same
check. Confirmed by reading the actual codegen
(`naclac-macros/src/instruction/security.rs:865-871`) rather than guessing:
this attribute always compiles to exactly one hard equality
(`field == target.address()`), with no OR/branching support at all — so it
can never express `quote_mint == bonding_curve.quote_mint ||
(bonding_curve.quote_mint == default && is_sol_quote)`, the same exception
`buy_v2`/`sell_v2` already need for a SOL-paired curve (whose
`quote_mint` field is `Address::default()`, never literally `WSOL_MINT`).
User confirmed (given the relational-check attribute is categorically
incapable of OR logic, not merely unrecommended for it) to fix `migrate_v2`
with the same manual-`require!` pattern rather than extend the macro.

**Fix applied**: removed `quote_mint = quote_mint` from `bonding_curve`'s
`#[account(...)]` block; added the identical `require!` check (with
`is_sol_quote` computed via `WSOL_MINT`) at the top of the handler body,
matching `buy_v2`/`sell_v2` exactly.

Rebuilt/retested in WSL after this second fix: 12/12 tests pass, build
clean (no warnings). `migrate_v2_moves_bonding_curve_reserves_into_a_new_pump_amm_pool_with_boost`
now genuinely exercises a real, non-zero SOL-quote migration end-to-end —
base-token migration, the confirmed `init_boost` split formula
(`boost_vault`/`pool_quote_token_account` balances and
`pool.virtual_quote_reserves`), reserve zeroing, and LP-token burn/close
all pass.

## Status: batch 1 test-writing complete for `buy_v2`/`sell_v2`/`migrate_v2` (2026-08-14)

All three now have passing tests built on real on-chain state (`buy_v2` ->
`sell_v2`/`migrate_v2` call chains, no synthetic account injection), per
the user's explicit ordering and "build on real state" directive. Two real
bugs found and fixed along the way this session (both documented above):
`buy_v2`/`sell_v2`'s SOL-quote fund flow, and `migrate_v2`'s
`quote_mint`-relational-constraint gap.

Still untested (separate, pre-existing gap, not addressed this session):
`migrate_bonding_curve_creator`, `distribute_creator_fees`,
`distribute_creator_fees_v2`, `buy_exact_sol_in`, `buy_exact_quote_in_v2`.

## Test rigor pass: exact-value fund-movement assertions (2026-08-14)

User pushed back on "tests pass" as insufficient assurance the underlying
formulas are correct, given real money is at stake — direction-only
assertions (`real_quote_reserves > before`) can pass even if the exact
amount moved is wrong, which is exactly the class of bug an attacker could
exploit. Added exact-value assertions, independently computed in the test
file (not copy-pasted from the handler), to `buy`, `sell`, `buy_v2`,
`sell_v2`'s tests:

- New helpers (`pump_test.rs`): `expected_gross_buy`/`expected_gross_sell`
  (mirror `systems/swap_math.rs`'s `gross_sol_for_tokens_buy`/`_sell`
  exactly, including their `#[system(rounding = ...)]` ceil/floor
  semantics), `expected_fee_ceil`/`expected_fee_floor` (mirror
  `fee_amount_ceil`/`_floor`), `token_balance` (SPL token-account balance
  reader, replacing repeated inline byte-slicing). `TEST_PROTOCOL_FEE_BPS`
  (100), `TEST_CREATOR_FEE_BPS` (50), `TEST_BUYBACK_BASIS_POINTS` (0) match
  `setup_tradeable_bonding_curve`'s injected `FeeConfig`/`Global` exactly.
- `buy`/`sell`: now assert exact lamport deltas on `bonding_curve`,
  `fee_recipient`, `buyback_fee_recipient` (0, since buyback bps is 0 in
  every fixture), `creator_vault`, and the user's own native SOL balance
  — confirmed exact, not just directional, because the transaction fee
  payer in this test harness is a separate wallet (`load_node_wallet()`
  in `setup()`), never `user`, so `user`'s lamports are untouched by
  anything except the program's own transfers.
- `buy_v2`/`sell_v2`: same, but on the quote-side SPL ATAs
  (`associated_quote_bonding_curve`/`_fee_recipient`/
  `_buyback_fee_recipient`, `associated_creator_vault`,
  `associated_quote_user`) since Option 1's SPL-uniform fix now routes SOL
  through them too.
- `migrate`/`migrate_v2` were reviewed and already had exact-value
  assertions (`pool_base_token_account`/`pool_quote_token_account`/
  `boost_vault` balances computed from the confirmed formulas) — no gap
  found there.

Also wrote `reference/fee-tier-probe/src/bin/probe50.rs`: calls the REAL
deployed `pump.so` bytecode with a synthetic SOL-paired bonding curve
(`quote_mint = WSOL_MINT`, `bonding_curve.quote_mint = Pubkey::default()`)
and a user whose `associated_quote_user` WSOL ATA is pre-created but at
**zero** token balance (only native SOL in their wallet) — directly tests
the "does real `buy_v2` wrap native SOL into WSOL, or use native lamports"
question the SOL-quote fix (Option 1) was based on indirect inference for,
not yet independently confirmed against real bytecode. Not yet run — user
needs to build/run it in WSL (`cargo run --bin probe50`).

Rebuilt/retested in WSL: 12/12 tests pass, build clean.

## Third correction: Option 1 (SPL-uniform buy_v2/sell_v2) was itself wrong — reverted to native lamports, with a new confirmed creator_vault top-up (2026-08-14)

Per the project's "no guessing" rule, the user insisted on independently
verifying Option 1 against real deployed bytecode rather than trusting the
earlier inference from the `migrate_v2` mainnet transaction, before any
further batch-1 work proceeded. `probe50.rs` then `probe51.rs` (real
`pump.so` + `pump_fees.so`, litesvm) proved Option 1 wrong: real
`buy_v2`/`sell_v2`, for a SOL-paired curve, use the exact same
native-lamport fund flow as classic `buy`/`sell` — every quote-side WSOL ATA
stayed at balance 0 through both a real `buy_v2` and a real `sell_v2` call.
Independently confirmed via the real IDL's own doc comment
(`reference/pump-rust-client/idls/pump.json`, on `associated_quote_user` in
`buy_v2`/`buy_exact_quote_in_v2`/`sell_v2`): *"canonical SPL associated-token
PDA. Validated in handlers via `validate_user_quote_token_account` for
non-legacy mints; ignored for legacy (SOL) trades."*

`probe51.rs` also fully reconciled every number against the real
`TradeEvent` payload and direct balance deltas across two consecutive real
trades — with zero error:
- Bonding-curve price formula: `buy_v2` `ceil(50e9×30e9/(1.073e15−50e9)) =
  1,398,015`; `sell_v2` `floor(25e9×30,001,398,015/1,072,975,000,000,000) =
  699,023` — both match the real `TradeEvent.sol_amount` exactly. **No
  change needed to the swap-price formulas** — they were never the problem.
- Real fee bps (`protocol_fee_bps=95`, `creator_fee_bps=30`,
  `Global.buyback_basis_points=5000`, decoded directly from the real
  `Global` account at byte offset 997) reproduce the real `fee`/`creator_fee`/
  buyback-split amounts exactly via the already-existing
  `fee_amount_ceil`/`fee_amount_floor` formulas.
- **New, previously-missing real behavior**: `creator_vault` gets topped up
  to `890_880` lamports (the standard Solana rent-exempt minimum for a
  0-byte account) before receiving `creator_fee`, but *only* when currently
  below that threshold — confirmed exactly: a fresh `creator_vault`'s first
  credit was `895,075 = 890,880 + 4,195 (creator_fee)`; a second real trade
  on the same, now-funded `creator_vault` added `897,173 − 895,075 = 2,098`,
  exactly its own `creator_fee` alone, no top-up. Applies regardless of
  quote mint.

**Fix applied**: `buy_v2.rs`/`sell_v2.rs` reverted to native-lamport
SOL-quote fund flow (matching classic `buy.rs`/`sell.rs`'s pattern exactly),
plus the new conditional `creator_vault` top-up added to both (a new
`constants::CREATOR_VAULT_RENT_EXEMPT_MINIMUM = 890_880`). `migrate_v2.rs`
gained the wrap step it actually needed: since `buy_v2`/`sell_v2` never fund
`associated_quote_bonding_curve` for a SOL-paired curve, `migrate_v2` now
sources the SOL-quote amount from `bonding_curve.real_quote_reserves`
(native lamports) and wraps it into real WSOL
(`sub_lamports`/`add_lamports`/`sync_native` on
`associated_quote_bonding_curve`) before the existing SPL transfer,
mirroring `migrate.rs`'s own wrap for the same reason — `migrate_v2`'s own
test needed no changes since it already computed its expectations from
`real_quote_reserves`, not the ATA balance.

Tests (`buy_v2`/`sell_v2`) reverted to native-lamport exact assertions
(mirroring `buy`/`sell`'s pattern) plus new assertions confirming every
quote-side ATA stays at 0 and the `creator_vault` top-up fires exactly once
(on the first trade only).

Rebuilt/retested in WSL: initially failed twice more, both real bugs
surfaced by actually exercising this path for the first time (not
regressions from the revert itself):

1. `CREATOR_VAULT_RENT_EXEMPT_MINIMUM` (a plain `u64` constant) never made
   it into the generated `pump_client` — traced to
   `naclac-idl/src/lib.rs:395`: a constant only reaches the IDL (and
   therefore the client) if marked `#[constant]` or referenced inside a
   seeds/array-length expression; a scalar constant used only in handler-body
   logic is neither. Confirmed this is a real, pre-existing framework gap
   (not new) by checking already-existing scalar constants
   (`BPS_DENOMINATOR`, `MINT_DECIMALS`) — also missing from the generated
   client for the same reason. Fixed properly (not worked around) by adding
   `#[constant]` to `CREATOR_VAULT_RENT_EXEMPT_MINIMUM`, the framework's real,
   already-used-elsewhere (`pump_fees`'s own `constants.rs`) opt-in
   mechanism for exactly this case.
2. `migrate_v2`'s new SOL-quote wrap failed with `UnbalancedInstruction`
   ("sum of account balances before and after instruction do not match").
   Root cause: raw `sub_lamports`/`add_lamports` on `bonding_curve` (required
   since `bonding_curve` is owned by this program, not the System Program,
   so it can't sign a `System::Transfer` as source at all) needs the debited
   account threaded through the very next CPI's account list as an unread
   "extra account", or the runtime rejects it as unbalanced — exactly
   `migrate.rs`'s own real, probe-confirmed pattern (see its module comment,
   itself confirmed against real `pump.so` via `probe31.rs`). Fixed by
   switching to `sync_native_with_extra_accounts` (matching `migrate.rs`
   exactly), which required adding `migrate_v2`'s missing `rent` account —
   genuinely part of the real, confirmed 27-account `migrate_v2` list from
   the earlier mainnet-transaction verification, but never actually wired
   into this implementation until now.

12/12 tests pass, build clean, no warnings. Batch 1's `buy_v2`/`sell_v2`/
`migrate_v2` are now implemented, tested, and verified against real deployed
bytecode with certainty — not inference.

## Fourth fix: classic `buy`/`sell` also needed the `creator_vault` top-up, plus a real, separate `bonding_curve_v2` address-validation gap (2026-08-14)

Followed up on the deferred question above with real transactions the user
supplied (`reference/fee-tier-probe/src/bin/probe52.rs`, then `probe54.rs`
to isolate `sell` as the first-ever trade on a fresh `creator_vault`):

- **Classic `buy`/`sell` share the exact same conditional `creator_vault`
  top-up as `buy_v2`/`sell_v2`** — confirmed with byte-for-byte identical
  numbers to `probe51.rs`'s findings for the same trade parameters.
- **But `sell`'s top-up is funded differently than `buy`'s**: `probe54.rs`
  (sell run first, fresh `creator_vault`, exact arithmetic reconciliation)
  proved the top-up is a real `System::Transfer` CPI from `user` — not
  sourced from the trade's own `gross_sol` debit like the rest of `sell.rs`'s
  raw-lamport fund flow. `buy.rs`'s top-up, by contrast, is just one more
  `system_program.transfer` from `user` alongside its existing all-CPI
  fund flow. `sell_v2.rs` was already independently written with the
  correct (CPI-based) top-up mechanism before this confirmation, so no
  change was needed there.
- **Separately, real `pump.so` validates `bonding_curve_v2`'s address**
  on every classic `buy`/`sell` call (`InvalidBondingCurveV2`, code 6074) —
  this reimplementation had it as a fully unconstrained `UncheckedAccount`.
  Real IDL has no seed info for it (undocumented remaining account), and
  checking the real Rust client SDK found it directly:
  `reference/pump-rust-client/src/pda.rs`'s `bonding_curve_v2(mint)` =
  `find_program_address([b"bonding-curve-v2", mint], PROGRAM_ID)` —
  confirmed via `probe53.rs` against a real mainnet `buy` transaction's
  actual account list (exact match). The account itself never needs to
  exist (real transactions pass it at 0 lamports), only its address is
  checked.

**Fix applied**: `buy.rs`/`sell.rs` gained the `creator_vault` top-up
(`sell.rs`'s via a new `system_program.transfer` CPI, matching `probe54`'s
confirmed mechanism) and a real `seeds`/`bump` constraint on
`bonding_curve_v2` (new `BONDING_CURVE_V2_SEED` constant, new
`bonding_curve_v2_bump` arg on both `BuyArgs`/`SellArgs`). All 3
`build_buy` call sites and the 1 `build_sell` call site in `pump_test.rs`
updated with a real derived `bonding_curve_v2` address; `buy`'s and
`sell`'s own tests' `creator_vault`/user-spend assertions updated for the
top-up (`sell`'s test already had the right expectation, since its setup
`buy` already funds `creator_vault` before the `sell` step runs).

Rebuilt/retested in WSL: 12/12 tests pass, build clean, no warnings.

Batch 1 status: `buy`, `sell`, `buy_v2`, `sell_v2`, `migrate`, `migrate_v2`
are now implemented, tested, and verified against real deployed bytecode
and real mainnet transactions with certainty. `create_v2` remains.

## `create_v2` — blocked on naclac-token TokenMetadata content extension (2026-08-14)

Decoded the first of 5 real mainnet `create_v2` transactions the user
supplied (`66UTWpaVPJRV8GAt7ggNFEAkdzsZJgTeEUB9XvQCDZm2L5HJEXuGt2i35K57ypWWpG3MPnDcoRLdVQ7UgSPBWXrG`).
Confirmed: discriminator `[214, 144, 76, 236, 95, 139, 49, 180]`; real
16-account list (`mint, mint_authority, bonding_curve,
associated_bonding_curve, global, user, system_program, token_program
(hardcoded Token-2022 = TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb),
associated_token_program, mayhem_program_id, global_params, sol_vault,
mayhem_state, mayhem_token_vault, event_authority, program`); args
`name/symbol/uri: string, creator: pubkey, is_mayhem_mode: bool,
is_cashback_enabled: OptionBool`. Real inner-instruction sequence:
`MetadataPointerInstruction::Initialize` → `InitializeMint2` → (associated
bonding-curve ATA creation) → `TokenMetadataInstruction::Initialize` →
`TokenMetadataInstruction::UpdateAuthority` → `MintTo` → `SetAuthority` —
real `create_v2` uses Token-2022's own native metadata-pointer + Token
Metadata Interface extensions, not Metaplex, which is why the real account
list has no separate metadata account. The other 4 signatures the user
supplied are not yet decoded (available if a second data point is needed).

Standing decision carried over from earlier in this doc: mayhem mode is
removed entirely from this reimplementation, not deferred — no
`is_mayhem_mode` arg, no 5 mayhem-specific accounts.

**Blocking gap**: `naclac-token` has zero CPI-builder support for
*initializing* Token-2022 extensions that hold variable-length TLV data —
confirmed via `naclac-token/docs/05-token-2022-extensions-absence.md` and
`docs/12-tier3-extensions-progress.md`. The `MetadataPointer` extension
(the 64-byte mint-level pointer to where metadata lives) is done, but the
`TokenMetadata` *content* extension itself (the actual
name/symbol/uri/additional_metadata payload `create_v2` writes via
`TokenMetadataInstruction::Initialize`/`UpdateAuthority`) is not
implemented — `docs/12-tier3-extensions-progress.md`'s own "Not yet done"
list queues it behind `MemoTransfer`/`CpiGuard`/`PausableConfig`/
`MintCloseAuthority`, and no `token_metadata.rs` file exists yet under
`naclac-token/src/extensions/` (confirmed by listing the directory
directly, not assumed).

This work is being done in a separate, concurrent session against
`naclac-token` itself (the same one that landed `MetadataPointer`/
`GroupPointer`/`GroupMemberPointer` and everything else tracked in
`docs/12-tier3-extensions-progress.md`). Per the user's explicit direction,
this session is **not** implementing `TokenMetadata` in parallel — that
would risk duplicate/conflicting work in `naclac-token/src/extensions/`
before the other session's own crate research and real end-to-end test
coverage land. `create_v2` implementation is paused until that lands, then
resumes using whatever `initialize_token_metadata`/`update_authority`-style
CPI helpers land in naclac-token's prelude.

**Next step once unblocked**: implement `create_v2.rs` using `create.rs` as
the structural template, but hardcoded Token-2022 `token_program`, no
mayhem accounts/arg, a real `is_cashback_enabled: OptionBool` arg wired
into `bonding_curve.is_cashback_coin`, and the new naclac-token metadata
CPIs to replicate the real inner-instruction sequence above. Then a
`pump_test.rs` test with exact-value assertions, then rebuild/retest in
WSL, matching the convention established for every other batch-1
instruction in this doc.

## `create_v2` — done (2026-08-16)

Unblocked once a separate concurrent session finished adding real
Token-2022 `TokenMetadata`/`TokenGroup` initialize-side CPI support to
`naclac-token` (`extensions/token_metadata.rs`, built directly on the real
`spl-token-metadata-interface` crate's own `instruction::*` constructors —
verified real and end-to-end tested on both backends, `token` 34/34,
`token_borsh` 19/19, before being relied on here).

**Real facts confirmed before implementing** (cross-checked three
independent ways: `pump.json`'s real IDL, 4 real mainnet `create_v2`
transactions decoded and scoped to only `create_v2`'s own inner
instructions — `HNMVRNwR.../Jumbo Animals`, `CRHtkKNY.../Pero The Cat`,
`7LzXV29v.../nogga coin` (all `is_mayhem_mode=false`) plus
`7dj2jgtJ.../Seyong` (`is_mayhem_mode=true`) — and finally a live litesvm
call against real, deployed `pump.so` bytecode itself
(`reference/fee-tier-probe/src/bin/probe55.rs`)):
- Real `create_v2` mints a Token-2022 coin with a self-referential
  `MetadataPointer` (authority/metadata_address = the mint itself) plus a
  real `TokenMetadata` (name/symbol/uri) via the SPL Token Metadata
  Interface — not Metaplex.
- Real inner-CPI order: `CreateAccount(mint, space=234)` → `MetadataPointer::Initialize`
  → `InitializeMint2` → [`bonding_curve`/`associated_bonding_curve`
  creation] → a second `Transfer` funding the mint up to `TokenMetadata`'s
  real TLV size → `TokenMetadata::Initialize` → `TokenMetadata::UpdateAuthority(None)`
  (metadata update authority is permanently revoked immediately after being
  set) → `MintTo` → `SetAuthority(MintTokens, None)` (mint authority is also
  permanently revoked after minting the full supply — unlike classic
  `create`, which keeps `mint_authority` live forever).
- `is_mayhem_mode`/the 5 real mayhem-only accounts (`mayhem_program_id`,
  `global_params`, `sol_vault`, `mayhem_state`, `mayhem_token_vault`) are
  dropped entirely from this reimplementation, matching
  `set_buyback_fee_recipients`'s own precedent of deliberately diverging
  from the real IDL's shape. Confirmed genuinely safe (not just "probably
  unused") via `probe55.rs`: real `pump.so`'s `create_v2` succeeds even
  when `mayhem_token_vault` is passed as a completely arbitrary,
  never-before-seen address — none of the 5 mayhem accounts are read or
  written at all when `is_mayhem_mode=false`.
- `is_cashback_enabled` is real-protocol-typed `OptionBool`, but (confirmed
  earlier this session for `buy`'s `track_volume` arg of the same type) that
  type is a plain required `bool` with no `None` state — 1 byte on the
  wire, identical to naclac's own `Bool`, used as-is with no wrapper type
  needed.

**A real, confirmed framework gap surfaced before working around it** (per
this project's standing rule): naclac-macros' `init` attribute parser
(`naclac-macros/src/instruction/parser.rs`) only recognizes
`mint::decimals`/`mint::authority`/`mint::freeze_authority` — no
`extensions::*` keys at all (unlike real `anchor-spl`'s own
`extensions::metadata_pointer::...`-style declarative sugar), so there's no
declarative way to sandwich a Token-2022 extension-initialization CPI
between mint allocation and `InitializeMint2`. Surfaced to the user before
writing any workaround; the user chose to hand-roll `create_v2`'s mint
(three explicit CPIs: `system_program::create_account` →
`initialize_metadata_pointer` → `initialize_mint`) for now, matching the
exact pattern naclac-token's own test suite already uses for this same
scenario (`create_mint2022_with_metadata_pointer_and_metadata.rs`), leaving
real declarative `extensions::` support as a separate future framework
task.

**A second real bug found and fixed during implementation**: naclac's
declarative `#[account(init, ...)]` fields are created by generated
account-validation code that runs *before* the handler body — so
`associated_bonding_curve`'s original declarative
`associated_token::mint = mint, ...` init tried to read the mint's account
data (via the real Associated Token Program's own `GetAccountDataSize` CPI
into Token-2022) before the handler body's hand-rolled mint creation had
ever run, failing with `Invalid Mint` (caught by the first WSL test run).
Fixed by moving `associated_bonding_curve` out of the declarative `init`
system entirely (`UncheckedAccount` field, `/// SAFETY:` comment) and creating
it by hand in the handler body via `associated_token_program.create(...)`
(`AssociatedTokenCpi`/`CreateAtaAccounts`, `naclac-token`), placed right
after `initialize_mint` — matching the real observed CPI order exactly.

**Test coverage**: `create_v2_creates_token2022_mint_with_metadata_and_revokes_authorities`
(`pump_test.rs`) — real content-level assertions, not just "didn't error":
mint authority option flag == 0 (revoked), `TokenMetadata`'s own
`update_authority` field hand-decoded straight out of the mint's raw TLV
bytes and confirmed `None` (revoked), decoded `name`/`symbol`/`uri` match
exactly what was passed in, minted supply == `global.token_total_supply`,
`bonding_curve.is_cashback_coin`/`is_mayhem_mode`/`quote_mint` all correct.

**Verified (WSL run by the user)**: `naclac build` clean, `naclac test`
13/13 passing (12 pre-existing + this one), no regressions.

**Batch 1 status: complete.** `create`, `buy`, `sell`, `buy_v2`, `sell_v2`,
`migrate`, `migrate_v2`, and now `create_v2` are all implemented, tested,
and verified against real deployed bytecode and real mainnet transactions
with certainty.

## `migrate`/`migrate_v2` — real "already migrated" no-op behavior found and
## fixed (2026-08-16)

User observed on Solscan that calling `migrate` a second time on an
already-migrated curve always succeeds but visibly does nothing. Confirmed
this is real, deliberate protocol behavior — not something our
reimplementation had at all (`migrate.rs`/`migrate_v2.rs` only ever checked
`bonding_curve.complete`, with no "already migrated" detection; a second
call would have hard-failed partway through the real CPI sequence, most
likely at `pump_amm::create_pool` once `pool`/`lp_mint` already existed).

**Rigorous, iterative probe verification** (`reference/fee-tier-probe/src/bin/probe56.rs`
through `probe63.rs`, against real deployed `pump.so`/`pump_amm.so`
bytecode) — an initial hypothesis (`virtual_token_reserves == 0` alone,
inferred from `probe56`'s two-sequential-calls correlation) was directly
challenged and disproven on request, then five more individual/paired
candidates were tested and disproven the same way, before isolating the
real, exact condition:

- `probe56`: calling `migrate` twice on the same curve — second call
  succeeds, zero inner instructions, logs "Bonding curve already migrated".
  Also revealed the first call zeroes ALL FOUR reserve fields
  (`virtual_token_reserves`/`virtual_quote_reserves` too, not just
  `real_token_reserves`/`real_quote_reserves`, which was all our code
  zeroed).
- `probe57`–`probe61`: each of the four reserve fields individually, and
  `associated_bonding_curve`'s real token balance individually, all
  disproven — each let the real program run its full CPI sequence (two
  even reached `pump_amm::create_pool`, which failed on its own downstream
  `ZeroBaseAmount`/`ZeroQuoteAmount` checks, a different failure entirely).
- `probe62`: `real_token_reserves == 0 && real_quote_reserves == 0`
  together — also disproven.
- `probe63`: all four reserve fields hand-set to 0 directly, with
  `pool`/`lp_mint` never created (no real migration CPI ever run) —
  **SUCCESS, zero inner instructions, "Bonding curve already migrated"**.
  Confirms the real check is `virtual_token_reserves == 0 &&
  virtual_quote_reserves == 0 && real_token_reserves == 0 &&
  real_quote_reserves == 0` together, independent of whether
  `pool`/`lp_mint` exist.
- Independently corroborated: 4 real mainnet transactions (2 `migrate`, 2
  `migrate_v2`, one fully-succeeded + one already-migrated no-op each)
  decoded directly — both no-op cases log the identical "Bonding curve
  already migrated" line; both `migrate`/`migrate_v2` currently-on-chain
  bonding curves fetched live via `getAccountInfo` confirmed all four
  reserve fields at exactly 0.

**Fix applied** to both `migrate.rs`/`migrate_v2.rs`:
- Early check right after the existing `complete` requirement: if all four
  reserve fields are already 0, `msg!("Bonding curve already migrated")`
  and `return Ok(())` immediately, before any CPI.
- End-of-function state update extended to also zero
  `virtual_token_reserves`/`virtual_quote_reserves` (previously only
  `real_token_reserves`/`real_quote_reserves`), matching real behavior.

**Test coverage**: both `migrate`/`migrate_v2` end-to-end tests
(`pump_test.rs`) extended with `virtual_token_reserves`/`virtual_quote_reserves`
zero-assertions post-migration, plus a genuine second call to
`migrate`/`migrate_v2` on the now-migrated curve, asserting it succeeds and
`pool_base_token_account`'s balance is unchanged (a real no-op, not just
"didn't error"). `provider.expire_blockhash()` needed between the two
calls — identical accounts/args/signer under the same blockhash produce an
identical signature, which litesvm (faithfully) rejects as `AlreadyProcessed`.

**Verified (WSL run by the user)**: `naclac build` clean, `naclac test`
13/13 passing, no regressions.

## New file: `pump_lifecycle_test.rs` — sequential, cross-cluster lifecycle
## test (2026-08-16)

`pump_test.rs` is purely litesvm: every `#[test]` bootstraps full fresh
state from scratch, which only works because litesvm gives a free fresh VM
per run. On a real cluster `Global` is real, persistent, one-time-creatable
state — repeating that pattern would call `initialize` 13 times against the
same address (confirmed via `naclac profile`'s own output). New file
`programs/pump/tests/pump_lifecycle_test.rs` instead runs the real lifecycle
as ONE sequential flow, with the exact same code working identically against
litesvm, localnet, or devnet — only the `CLUSTER` constant at the top of the
file differs (edited directly, not an env var, per the user's preference).

- `ensure_global`: idempotent — `Global` is real, shared, one-time state, so
  this checks whether it already exists before attempting `initialize`.
- `create_pool_v1`/`create_pool_v2`: deliberately NOT idempotent — always
  create a brand-new pool on a fresh mint every run, never persisted/reused.
  Confirmed real pool creation deposits no quote-side liquidity at all (the
  starting price comes entirely from `Global`'s fixed virtual-reserve
  constants), so the only recurring cost is small, permanent structural rent
  (~0.018 SOL per full run, confirmed via real numbers already measured this
  session) — negligible on devnet, and there's no `close` instruction (real
  protocol or ours) to reclaim it anyway.
- `provider.payer` (the local `~/.config/solana/id.json` on an RPC cluster)
  acts as `user`/`creator` throughout — no separate throwaway wallets
  created or funded.

**Real bugs found and fixed via the actual litesvm/devnet round-trip**:
1. `RpcCluster` (added earlier this session to `naclac-client` for the
   devnet-airdrop-cap work) was never added to that crate's public
   re-export list — fixed.
2. `.so` path computation was one `.pop()` short for both `pump.so` and
   `mpl_token_metadata.so` (compared to `pump_test.rs`'s own working
   `load_program`/`load_mpl_token_metadata_program`) — fixed.
3. `TooManySigners`: `provider.payer` is already auto-added as a signer by
   `NaclacProvider`'s own `send_and_confirm` (confirmed by reading
   `builder.rs` directly) — calling `.signer(&provider.payer)` again
   duplicated it. Removed the redundant calls; only `.signer(&mint)` is
   needed for the fresh mint keypair.

**Verified for real**: passes on litesvm (1.26s) and on real devnet
(11.77s — consistent with genuine per-transaction network round-trips, not
litesvm). On devnet, both a real classic `create` (real Metaplex `Create
Metadata Accounts v3` CPI) and a real `create_v2` (real Token-2022
`MetadataPointerInstruction::Initialize` → `InitializeMint2` →
`TokenMetadataInstruction::Initialize`/`UpdateAuthority` → `MintTo` →
`SetAuthority`) succeeded end to end against the already-deployed devnet
`pump` program.

**Currently covers**: `initialize`, `create`, `create_v2`. New instructions
get proven first in `pump_test.rs` (fast litesvm-only iteration), then
ported here once stable — built up incrementally, not all at once. Next:
`buy`/`sell`/`buy_v2`/`sell_v2` (buy then sell back to stay net-neutral on
recoverable quote SOL, per the user's own suggestion), then
`migrate`/`migrate_v2`.

## GlobalVolumeAccumulator — re-checked, not actually a gap (2026-08-12)

Field layout is now fully real-size-correct (600 bytes: 536 documented +
56 confirmed-real reserved padding). Initially flagged the fact that
`buy.rs` never writes to it as a possible gap — but `probe16.rs` (already
run in an earlier session, `fees-07-donation-relay-progress.md`'s "probe16
RESOLVED" section) already empirically confirmed real classic `buy`/`sell`
**never touch `GlobalVolumeAccumulator` at all**, even on a cashback coin —
byte-for-byte identical across 3 real buys. Cashback only updates
`UserVolumeAccumulator` (`cashback_earned` + its own native lamport
balance), which `buy.rs`/`sell.rs` already implement correctly. So our
current code leaving `GlobalVolumeAccumulator` untouched is correct, not a
gap — retracting the earlier flag.

Still genuinely open for batch 1 specifically: whether `buy_exact_sol_in`/
`buy_v2`/`sell_v2`/`buy_exact_quote_in_v2` (not tested by `probe16`, which
only exercised classic `buy`) touch it differently — the `track_volume` arg
name suggests these newer entry points might be exactly where real volume
tracking actually activates. Worth checking once batch 1 implementation
reaches those instructions, possibly via a `probe16`-style test with
`track_volume=true` on `buy_exact_sol_in` specifically.

## `pump_fees_lifecycle_test.rs` built (2026-08-16)

Separate file from `pump_lifecycle_test.rs`, per the user's explicit scope
correction: `pump`'s own lifecycle test only ever registers already-existing
buyback vaults via `set_buyback_fee_recipients`; creating them via
`pump_fees::initialize_buyback` is this file's job. Idempotent chain:
`ensure_pump_global` (real `pump::initialize`, reused if already live) ->
`ensure_fee_program_global` (`initialize_fee_program_global`, requires
`authority.address() == pump_global.authority`) -> `ensure_fee_config`
(`initialize_fee_config`, must sign with the test-only admin keypair at
`tests/wallets/test_admin.json` — pinned to the real program's hardcoded
`ADMIN_PUBKEY`, confirmed via `pump_fees_test.rs:338`'s own successful use of
the same keypair) -> `ensure_buyback_vaults` (real `initialize_buyback` x 8
against one shared throwaway test mint, since `initialize_buyback.rs` has no
protocol-level constraint pinning the vault's mint to a specific quote
token). Passes on litesvm.

## Cargo target-dir redirection fix (2026-08-16)

User moved `target/` to an external HDD (env var/`.cargo/config.toml`
`target-dir` override, not a symlink), which broke every `.so`-path
computation across this framework — both `naclac` CLI's own hardcoded
`workspace_root.join("target/deploy")`-style paths (deploy keypairs, IDL,
TS types, zero-copy markers, profile logs) and every test file's
`.pop()`-chain-then-`push("target/deploy/...")` pattern (`pump_test.rs`,
`pump_lifecycle_test.rs`, `pump_fees_test.rs`,
`pump_fees_lifecycle_test.rs`). Real bug, confirmed by reading the actual
CLI source (`build.rs`/`deploy.rs`/`upgrade.rs`/`verify.rs`/`account.rs`/
`idl.rs`/`generate.rs`/`profile.rs`/`clean.rs`) before touching anything —
none of them ever read `CARGO_TARGET_DIR` or `.cargo/config.toml`.

Fixed by resolving the target directory via `cargo metadata --no-deps`'s own
`target_directory` field (authoritative, no guessing at cargo's own
env-var/config-file precedence) rather than a hardcoded `<root>/target`:
- `naclac-client-gen::resolve_target_dir` (in `paths.rs`, re-exported) — used
  by its own `typescript`/`rust` generators and by every `naclac` CLI command
  that touches `target/`.
- `naclac-client::resolve_cargo_target_dir` — same approach, for use inside
  `cargo test` binaries (which can't call into the CLI's resolver).
- All four pump/pump_fees test files' `.so` loaders now keep their
  `.pop()`-chain only to locate the *workspace root directory* (unaffected
  by target-dir redirection, pure repo layout) and resolve the actual
  `target/deploy/*.so` path from that root via `resolve_cargo_target_dir`.

Verified: `pump_test.rs` (13/13), `pump_lifecycle_test.rs`, and
`pump_fees_lifecycle_test.rs` all pass with the user's real HDD-redirected
target-dir in place, each confirmed running from `/mnt/d/...` in the test
runner output (not the C: workspace path) — proving the redirect is now
actually honored end-to-end, not just silently falling back to a default.

## Both lifecycle tests verified on real devnet (2026-08-17)

`pump_fees_lifecycle_test.rs` run first (`CLUSTER = "devnet"`): created
`fee_program_global`, `fee_config` (signed by the real `ADMIN_PUBKEY` test
keypair), and all 8 real `buyback_vault` accounts via genuine
`initialize_buyback` calls. Then `pump_lifecycle_test.rs` run with
`CLUSTER = "devnet"`: `ensure_pump_global` correctly detected the
already-initialized real `Global` (no re-init attempt this time — the one
prior spurious `fetch_global` failure did not reproduce), registered the
now-real buyback vaults via `set_buyback_fee_recipients`, and created two
genuinely fresh pools (classic `create` + Token-2022 `create_v2`) against
real devnet — both passed in ~60s, consistent with real network round-trips.

One transient failure occurred earlier in this same investigation:
`pump::initialize should succeed: ... AccountAlreadyInitialized`, from
`ensure_pump_global`'s `fetch_global(...).is_ok()` check spuriously
returning `false` for an account independently confirmed (via a from-scratch
PDA derivation + direct `getAccountInfo` RPC call, no `@solana/web3.js`
needed) to already be correctly owned, correctly discriminated, and exactly
the right byte size for the current `Global` struct. Never reproduced on
retry — almost certainly a one-off devnet RPC hiccup, not a code bug, though
`ensure_pump_global`/`ensure_fee_program_global`/`ensure_fee_config` all
currently discard the real error from a failed `fetch_*` call via `.is_ok()`,
so a future recurrence can't be diagnosed without adding real error logging
first.

`pump_lifecycle_test.rs`'s own doc comment's "next" list is still current:
`buy`/`sell`/`buy_v2`/`sell_v2` (buy then sell back to stay net-neutral on
recoverable quote SOL), then `migrate`/`migrate_v2`.

## `buy`/`sell`/`buy_v2`/`sell_v2` added to `pump_lifecycle_test.rs`, real Token-2022 trading bug found and fixed (2026-08-18)

Wired all four trade instructions into `full_lifecycle` via a `TradeCtx`
struct (avoids `#[instruction_args]`-style bloated argument lists in plain
test helpers) so the same `buy`/`sell`/`buy_v2`/`sell_v2` functions run
against both pool v1 (classic Token) and pool v2 (Token-2022) by varying
`ctx.base_token_program`.

**Real bug found and fixed**: classic `buy`/`sell` failed against the
Token-2022 pool with `ConstraintOwner` on `associated_bonding_curve` —
traced (not guessed) through `naclac-macros/src/instruction/security.rs`'s
`associated_token::` codegen and `init_cpi.rs`'s `resolve_token_program_idx`,
which correctly resolves the *dynamic* sibling `token_program` field
regardless of declaration order. The real defect was one level up: `buy.rs`/
`sell.rs`'s `associated_bonding_curve`/`associated_user` fields were typed
`Account<TokenAccount>` (hardcoded-owner) instead of
`InterfaceAccount<TokenAccount>` (dynamic-owner, matching the already-generic
`mint: InterfaceAccount<Mint>` and `token_program: Interface<TokenInterface>`
fields on the same struct) — so despite the whole rest of the struct being
correctly generic, these two fields silently required classic Token no
matter what `token_program` was passed.

Audited every other instruction with `Account<TokenAccount>` fields before
fixing anything, to batch one build+redeploy instead of several:
- `buy_exact_sol_in.rs`, `buy_exact_quote_in_v2.rs` — same bug, same fix
  (generic `token_program`/`base_token_program`/`quote_token_program`
  fields already present, just typed to the wrong wrapper).
- `migrate.rs`, `migrate_v2.rs` — same bug. Confirmed via source that both
  are already meant to be token-program-generic (`mint: InterfaceAccount<Mint>`,
  `token_program`/`base_token_program`/`quote_token_program: Interface<TokenInterface>`
  already present) — the "v2" split for migrate is about the AMM-side boost
  feature, not about which token program the curve being migrated uses.
- `create.rs` — audited and left alone: genuinely classic-only by design
  (`mint: Signer` with `mint::decimals`/`mint::authority` init sugar, no
  generic token-program field at all; `create_v2` is the Token-2022
  counterpart). `Account<TokenAccount>` here is correct, not a bug.

Fixed by changing the field type only (`Account<TokenAccount>` →
`InterfaceAccount<TokenAccount>`) on the 8 real occurrences across `buy.rs`,
`sell.rs`, `buy_exact_sol_in.rs`, `buy_exact_quote_in_v2.rs`, `migrate.rs`
(×1), `migrate_v2.rs` (×2). Rebuilt and upgraded `pump` in place on devnet
(same program ID, existing `Global`/curve state untouched). Full
`pump_test.rs` litesvm suite re-run after the fix: 13/13 still pass,
including `migrate`/`migrate_v2` and buy/sell against both token programs —
confirms the type change didn't regress the classic-only paths.

**Second real gap found**: `buy`/`sell`/`buy_v2`/`sell_v2` all CPI into
`pump_fees::get_fees`, which requires `FeeConfig.fee_tiers` non-empty
(`NoFeeTiers` otherwise) — on litesvm this account never existed (only
`pump_fees_lifecycle_test.rs`, a separate process/VM, creates it for real).
Added `ensure_fee_config_fixture`: real-cluster branch just asserts it
exists (pointing at `pump_fees_lifecycle_test.rs` if not); litesvm branch
injects a `FeeConfig` fixture directly via `provider.set_account`, using the
same real `protocol_fee_bps: 95, creator_fee_bps: 30` read off a real
mainnet `buy` transaction that `pump_fees_lifecycle_test.rs`'s own
`ensure_fee_config` already uses — same litesvm-vs-real split pattern as
`ensure_buyback_vaults`.

**Design correction (user caught this)**: initially had `buy`/`buy_v2`
create fresh throwaway `Keypair`s per call and `provider.airdrop` them —
this violated the file's own header rule ("`provider.payer` acts as
`user`/`creator`/admin authority throughout — no separate throwaway
wallets") and hit real devnet public-faucet rate limits. Fixed by adding
`load_test_trader_keypair()` (mirrors `pump_fees_test.rs`'s
`load_test_admin_keypair` pattern) reading a human-funded
`tests/wallets/test_trader.json`, reused as `user` across all four trade
calls on both pools. Reusing one wallet across `buy` then `buy_v2` on the
same pool needed `buy`'s/`buy_v2`'s own ATA-creation calls to become
idempotent (check-existence-before-create) instead of relying on separate
throwaway wallets to dodge an "ATA already exists" collision.

`full_lifecycle` now runs, in order, on both pools: `buy` → `sell` →
`buy_v2` → `sell_v2`, verified passing on real devnet with real balance
deltas (fee_recipient/buyback/creator_vault crediting all exercised for
real, not just the trade skeleton). Next: `migrate`, `migrate_v2` in
`pump_lifecycle_test.rs` itself (already proven safe in `pump_test.rs` and
now real-trading-compatible on both token programs).

## Real bug found and fixed: `initialize_fee_config` never set `admin` (2026-08-17)

While wiring `buy`/`sell` into `pump_lifecycle_test.rs`, confirmed via source
(`buy.rs`'s real handler) that every trade instruction unconditionally CPIs
into `pump_fees::get_fees` with `is_pump_pool = true`, which requires
`FeeConfig.fee_tiers` non-empty (`calculate_fee_tier` errors `NoFeeTiers`
otherwise) — `pump_fees_lifecycle_test.rs`'s `ensure_fee_config` needed a
real `upsert_fee_tiers` call, which it didn't have.

Adding that call surfaced a second, more serious real bug:
`initialize_fee_config.rs`'s handler only ever set `fee_config.bump`, never
`fee_config.admin` — a freshly `init`'d account leaves `admin` at
`Address::default()` forever. Every admin-gated `FeeConfig` instruction
(`upsert_fee_tiers`, `update_admin`, `update_fee_config`,
`upsert_stable_fee_tiers`, `extend_fee_config`) checks
`signer == fee_config.admin`, so **no one, not even the real `ADMIN_PUBKEY`,
could ever pass that check** against a genuinely `initialize_fee_config`'d
account — confirmed nobody had caught this before because every existing
`pump_fees_test.rs` admin-gated test uses a fixture-injection helper
(`setup_fee_config`) that hand-writes `admin` directly into the account
bytes, never exercising the real `initialize_fee_config` → act-as-admin path
end to end. `pump_fees_lifecycle_test.rs` is the first thing in this project
to do that, which is exactly how this surfaced — the intended payoff of
building a real-cluster lifecycle test in the first place.

`initialize_fee_program_global.rs` was checked too (same class of concern)
and is fine — it does correctly set `fee_program_global.authority`.

Fixed with one line: `ctx.accounts.fee_config.admin = ctx.accounts.admin.address();`
in `initialize_fee_config.rs`.

No `close` instruction exists for `FeeConfig`, and `update_admin` is itself
gated behind the same broken check, so the already-created devnet
`FeeConfig` (under `pump_fees`'s old program ID) was unrecoverable. Fixed by
redeploying:
- Regenerated `pump_fees`'s deploy keypair (new program ID
  `8rG6Zs43yJ71tkCsWoEqdxF1uN9HzpQnCS8huqkKuwPJ`, replacing
  `8M7BZp7T9odBTQZewQHgKBS6t2sqCQUUfiKtu41GgR34`) and deployed fresh —
  `naclac build` auto-regenerated `pump_fees`'s own IDL/clients with the new
  ID everywhere except one place.
- `pump`'s own `constants.rs` hardcodes `PUMP_FEES_PROGRAM_ID` as a literal
  (not auto-derived from `pump_fees`'s IDL) — manually updated to the new
  ID, `pump` rebuilt, then upgraded in place on devnet under its *existing*
  program ID (`FoN4cWC8wuVYK3Dd2ge1WVTLpPUvj4CcWXZsq4wmadwD` — a program
  upgrade replaces bytecode only, existing account data/state is untouched,
  so `pump`'s already-initialized `Global` and bonding curves survived).

`ensure_fee_config`'s zero-threshold tier now uses `protocol_fee_bps: 95,
creator_fee_bps: 30, lp_fee_bps: 0` — pump.fun's own real bonding-curve fee
schedule, read directly (no math, just base64-decoding the CPI return data)
off a real mainnet `buy` transaction's `GetFees` CPI return value (tx
`16K6hbphM91syDQCBatvrq2LzqjBEsTGUgrZT5Fiu6ebj3VF3rwJH6YApjg6asesHXN3CoXntp8qbmH23WQbSH5`),
not a placeholder — deliberately chosen over zero fees so the lifecycle
test's future `buy`/`sell` steps actually exercise the real
`fee_recipient`/`creator_vault` crediting code paths, not just the trade
skeleton.

Both lifecycle tests re-verified passing on devnet after the redeploy:
`pump_fees_lifecycle_test.rs` (fresh `FeeConfig` with the real tier,
`fee_tiers_len == 1` asserted) and `pump_lifecycle_test.rs` (correctly
detected the buyback vault addresses changed under the new `pump_fees` ID
and re-registered them via `set_buyback_fee_recipients`, then created two
fresh pools as before).
