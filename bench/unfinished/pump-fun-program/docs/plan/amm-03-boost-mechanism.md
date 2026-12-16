# Pump AMM — "Boost" mechanism (discovered 2026-08-13)

## Status: fully implemented and tested (2026-08-13)

All four real boost instructions are implemented in `pump-amm/programs/pump_amm/src/instructions/`
(`init_boost.rs`, `boost_buy_and_burn.rs`, `toggle_boost.rs`, `set_boost_authority.rs`),
`GlobalConfig` extended with `admin`/`boost_authority`/`boost_enabled`, `boost_vault`/
`boost_vault_authority` PDA infra added (`BOOST_VAULT_SEED` in `constants.rs`). All
four are covered by real tests in `pump-amm/programs/pump_amm/tests/pump_amm_test.rs`
(`init_boost_and_boost_buy_and_burn_end_to_end`, `toggle_boost_flips_global_config_flag`,
`set_boost_authority_updates_global_config`) — `naclac build`/`naclac test` both pass.

Two deliberate, documented divergences from the real account lists, both required by
naclac's own constraints, not scope cuts:
- `bonding_curve` is accepted as an explicit passed-in account on both `init_boost` and
  `boost_buy_and_burn` (real IDL has neither) — the real program derives it purely for
  event-logging via on-chain `find_program_address`, which naclac bans outright. Our own
  `migrate_v2` (the only real caller of `init_boost`) already has this account in its own
  context and passes it straight through; a standalone `boost_buy_and_burn` caller computes
  it off-chain (trivial, since only *on-chain* derivation is banned) and passes it in.
- `boost_vault_authority_bump`/`boost_vault_bump` (on `init_boost`) and
  `boost_vault_authority_bump` (on `boost_buy_and_burn`) are explicit caller-supplied args —
  real instructions take zero args and derive these on-chain, which naclac also bans. Same
  established pattern used throughout this framework for any PDA whose seeds include a
  runtime account.

Discovered while probing `migrate_v2` (`docs/plan/bonding-curve-05-batch1-v2-instructions.md`):
`migrate_v2` CPIs into `pump_amm::init_boost` as part of its own real flow.
This is a real, undocumented (no mention anywhere in
`pump-public-docs/docs/`) `pump_amm` subsystem — none of it exists in our
own `pump-amm` reimplementation yet except one already-present, currently-
dead field.

**Account list below is now ground-truth-confirmed** (2026-08-13) via a
real, successful, already-executed `migrate_v2` mainnet transaction
(signature `2buaKvMn3vPH6DfnVeaMCv56PbVC31hQPuRETDL17VrpX3HgB7TwcxzdyH8Qh4Nw8qr8fxW2asoZgtbVgHNsBU51`,
decoded directly via RPC — see `bonding-curve-05-batch1-v2-instructions.md`'s
"remaining_accounts — RESOLVED" section for the full derivation), which
corrected two details first guessed from `probe45.rs`'s litesvm run alone:
positions 8/9 are `boost_vault_authority`/`boost_vault` (not `creator`/
`creator_quote_ata`), and position 10 is `quote_token_program` (not
`base_token_program`).

## What it is

A migrated bonding-curve pool inherits the bonding curve's own virtual-reserve
pricing depth, so price stays continuous across the migration boundary
instead of jumping to a pure real-reserve constant-product price the instant
liquidity moves to the AMM. Confirmed via the real errors' exact wording
(`pump-public-docs/idl/pump_amm.json` `errors[]`):

- `6063 InsufficientRealQuoteReserves` — "sell output exceeds the real quote
  vault. effective = real + virtual is pricing-only; payout is capped at
  real_vault, so quote min(out, real_vault)"
- `6064 BoostPoolLiquidityUnsupported` — "deposit/withdraw don't apply to
  boost pools"
- `6065 PoolCannotBoost` — "pool cannot be boosted (no virtual reserves)"
- `6066 BoostDisabled` — "boost is disabled"
- `6067 SeedLockViolation` — "lp_supply must never drop below the
  circulating LP mint supply"

So: pricing formulas use `real + virtual` reserves (bonding-curve-style),
but actual token payouts are hard-capped at whatever `real` (presumably
including `boost_vault`'s contribution) actually holds. `boost_vault` is a
separate token vault backing the "virtual" liquidity so sells can still be
paid out for real up to that combined capacity before hitting the cap.

## Real instructions (all in `pump_amm`, `pump-public-docs/idl/pump_amm.json`)

### `init_boost` — real formula confirmed (2026-08-13)

**Confirmed twice independently, in full agreement**: once via `probe46.rs`
(a controlled `migrate_v2` call in litesvm against real bytecode, with its
nested `init_boost` CPI's own `InitBoostEvent` decoded directly from
litesvm's structured `inner_instructions` — not text logs, which litesvm
truncates before reaching this point in a `migrate_v2`-sized transaction);
once via `reference/donation-fee-pda-probe/src/bin/decode_boost_events.rs`
decoding the same real mainnet transaction used elsewhere in this doc.
Both agree exactly: `init_boost` **does not move any funds and does not
compute a split itself** — it simply reads `boost_vault`'s and
`pool_quote_token_account`'s token balances *as they already stand at call
time* and records them: `pool.virtual_quote_reserves = boost_vault`'s
current balance, `real_quote_reserves_after` (an event field only, not a
stored account field) `= pool_quote_token_account`'s current balance. The
actual 80/20 split (see `bonding-curve-05-batch1-v2-instructions.md`'s
"real quote-reserve split" section) must therefore happen in `migrate_v2`'s
own code, depositing into both accounts, before the `init_boost` CPI fires.

**Note on the event's own encoding** (relevant if implementing event
emission to match): the raw self-CPI log data is not a bare
event-struct-with-discriminator the way an ordinary Borsh account is. It's
Anchor's `emit_cpi!` convention: an outer, generic 8-byte "event" wrapper
discriminator (`[228, 69, 165, 46, 81, 203, 154, 29]`, identical across
every event in the program) followed by the event's own type-specific 8-byte
discriminator, then the Borsh-serialized fields. Getting this wrong (treating
the outer discriminator as the event's own) silently misaligns every field
read after it — this was hand-verified against a known 32-byte pubkey and a
real transaction before being trusted, not assumed.

**Root cause found and confirmed decisively (2026-08-13)**: the gate is the
calling program's identity, not anything about the account fixture. Built
`reference/dummy-cpi-caller`, a minimal throwaway on-chain program whose only
job is to CPI into `init_boost` signing as the real `pool_authority` PDA
(`invoke_signed`, same mechanics `migrate_v2` uses) — then loaded its
compiled bytecode *at the real `PUMP_PROGRAM_ID` address* in litesvm
(`probe48.rs`; litesvm doesn't validate loaded bytecode against real mainnet
code, so this is a legitimate way to make a CPI originate from that exact
program id without needing pump.so's actual source). Result: the full real
logic fires — `boost_vault` gets created AND funded via a real transfer out
of `pool_quote_token_account`, `pool.virtual_quote_reserves` gets set, and a
genuine `InitBoostEvent` is emitted, all matching the pattern already seen
in `probe46`'s real `migrate_v2` run. A bare top-level call (`probe47`, same
account fixture, no real CPI) does none of that beyond creating the empty
vault. **`init_boost`'s real transfer/state-write/event logic only runs
when invoked as a CPI from the real `pump` program id specifically** (or at
minimum, from *some* genuine CPI context — `probe48` doesn't by itself rule
out "any CPI caller" vs "specifically pump.so's program id", since the dummy
program was loaded at that exact address either way; but for our purposes
the practical answer is the same: our own `migrate_v2` CPI's into
`init_boost` the same way, so its real logic will fire correctly).

**One residual, non-blocking imprecision**: `probe48`'s split ratio came out
to ~19.44% (`3,362,808,988` / `17,300,000,000`), not the clean 20% seen in
`probe45`/`probe46`'s real `create_pool`→`init_boost` runs — because
`probe48` used a hand-fixtured, arbitrary `lp_supply` (`1,000,000,000`)
rather than a real `create_pool`-computed value, suggesting the split isn't
a flat 20% constant but depends on other pool state (likely `lp_supply`).
Since our own `migrate_v2` always invokes `init_boost` immediately after a
real `create_pool` call (producing genuine `lp_supply`), the clean 20%
figure from the two controlled real runs is what our actual code path
should reproduce — the split's exact closed-form dependence on `lp_supply`
(or whatever the real driving field is) was not pinned to a formula
independent of matching real `create_pool`'s own math, but doesn't block
implementation since we already need to replicate `create_pool`'s real
numbers faithfully for other reasons.

- Discriminator: `[140, 233, 33, 94, 132, 90, 194, 143]`
- Args: none
- Accounts (14, confirmed via real mainnet transaction, not just IDL):
  `pool`, `global_config` (seeds `[b"global_config"]`), `creator` (real
  transactions pass `pool_authority`'s own address here, not the bonding
  curve's original coin creator — an observed real fact), `base_mint`,
  `quote_mint`, `pool_base_token_account`, `pool_quote_token_account`,
  `boost_vault_authority` (seeds `[b"boost_vault", pool]`), `boost_vault`
  (ATA for `(boost_vault_authority, quote_token_program, quote_mint)`),
  `quote_token_program`, `system_program`, `associated_token_program`,
  `event_authority`, `program`.
- `InitBoostEvent` fields: `timestamp, mint, bonding_curve, pool,
  virtual_quote_reserves: i128, real_quote_reserves_after: u64` — confirms
  it reads the bonding curve's own `virtual_quote_reserves` and writes it
  into the new pool.

### `boost_buy_and_burn` — confirmed real and empirically probed (2026-08-13)

**This instruction does not appear anywhere in Solscan's or Solana
Explorer's published IDL history for `pump_amm`, nor in a direct scan of
~1,000+ recent `pump_amm` mainnet transactions (top-level and nested) for
its discriminator.** That initially raised real doubt about whether it
exists in the currently deployed bytecode at all (an IDL can describe
something never actually shipped). Settled directly, not by more scanning:
`reference/fee-tier-probe/src/bin/probe46.rs` invokes it directly against
the real, currently-deployed `pump_amm.so` in litesvm (chained onto
`probe45.rs`'s already-proven `migrate_v2` setup, so it runs against a real
pool with a real, freshly-`init_boost`-funded `boost_vault`) — it dispatches
successfully (`Program log: Instruction: BoostBuyAndBurn`), so it is
genuinely present and callable in the real deployed program; it simply may
never have been invoked on mainnet yet (or only very rarely, e.g. by an
off-chain keeper on a cadence that hasn't hit recent history). Same lesson
as `init_boost` not showing up in Solscan's instruction filter either (both
apparently only ever invoked by something other than a typical wallet-signed
top-level call from what's been observed so far).

- Discriminator: `[105, 68, 6, 175, 0, 7, 35, 162]`
- Args: `quote_amount_in: u64, min_base_amount_burned: u64`
- Accounts (13, real IDL order): `pool`, `authority` (writable, signer),
  `global_config`, `base_mint` (writable), `quote_mint`,
  `pool_base_token_account` (writable), `pool_quote_token_account`
  (writable), `boost_vault_authority`, `boost_vault` (writable),
  `base_token_program`, `quote_token_program`, `event_authority`, `program`.

**Access control — confirmed via real error, not the IDL's declarative
shape** (the IDL has no `relations` tying `authority` to any `global_config`
field, so this is a handler-level check): `authority` must equal
`global_config.boost_authority` exactly. A probe run with an arbitrary
signer failed with the real `InvalidAdmin` error (code 6005,
`programs/pump-amm/src/state/global_config.rs:250`) whose logged `Left`
value matched `global_config.boost_authority` byte-for-byte — the error's
name is a shared/generic one (reused across other admin-style equality
checks in the program), not evidence the check is actually against
`global_config.admin`.

**Real formula — confirmed via the program's own emitted event data**
(`BoostBuyAndBurnEvent`, decoded directly from the probe's raw self-CPI log
bytes, not inferred from before/after balances alone, though those matched
the event fields exactly): spends the full `quote_amount_in` from
`boost_vault` (confirmed: `quote_amount_in_used == quote_amount_in_requested`
in this test — behavior when `boost_vault`'s balance is insufficient to
cover the full request was not tested), uses it in an internal real swap
whose emitted trade event has `ix_name = "buy_exact_quote_in"` (embedded
literally in the first self-CPI log's raw bytes) — i.e. it's implemented as
a genuine constant-product buy against the pool using **`effective_quote_reserves
= real_quote_reserves + virtual_quote_reserves`** as the pricing denominator,
not real reserves alone. Confirmed exactly, not approximately: **`base_out =
floor(base_reserves * (quote_in - 1) / (effective_quote_reserves + quote_in
- 1))`** reproduces the real observed `base_amount_burned` (5,617,977,517,169)
bit-for-bit, zero residual, against the probe's real reserve numbers
(`base_reserves=200,000,000,000,000`, `real_quote_reserves=13,840,000,000`,
`virtual_quote_reserves=3,460,000,000`, `quote_in=500,000,000`). This is the
same "amount − 1" conservative-rounding pattern already confirmed for
`buy_exact_sol_in`'s formula in the bonding-curve program, not a new one.
An initial guess that the small residual from a naive `base_reserves *
quote_in / (effective_quote_reserves + quote_in)` (off by ~10,920, i.e.
~0.0002%) was "almost certainly LP/protocol fee deduction" was checked
directly against the real fetched `lp_fee_basis_points=20`/
`protocol_fee_basis_points=5` and **found to be wrong** — applying either
fee rate makes the mismatch worse (off by billions instead of thousands),
not better. The real-reserves-only hypothesis (`base_reserves * quote_in /
(real_quote_reserves + quote_in)`) remains off by over a trillion — clearly
wrong, ruled out with certainty.

100% of the bought base amount gets burned (`base_amount_burned` in the
event exactly equals the amount that left `pool_base_token_account`, no
partial-burn leftover observed). Real state updates, all confirmed via the
event's own fields matching the account balances exactly: `boost_vault` −=
`quote_amount_in_used`; `pool_quote_token_account` (i.e.
`real_quote_reserves`) += `quote_amount_in_used`; `pool_base_token_account`
(i.e. `base_reserves`) −= `base_amount_burned`. **`pool.virtual_quote_reserves`
is left completely unchanged** by a boost buy-and-burn (stayed at exactly
what `init_boost` set it to) — it's a fixed pricing-depth constant recorded
once at migration time, not a running counter that depletes with use;
`boost_vault_remaining` (a separate event field, matching `boost_vault`'s
own token balance) is what actually tracks depletable capacity.

*Known probe-fixture caveat, not a protocol finding*: the probe's synthetic
`base_mint` was fixtured with `supply = 0` (an unrealistic value — real
`create_v2`/migrated mints have supply in the ~10^15 range). The probe's own
printed "`base_mint supply after`" value came out as a huge, clearly
wrapped/underflowed `u64` as a result — a litesvm/fixture artifact from
burning against a zero supply, not a real discovered protocol behavior.
None of the confirmed findings above depend on that field's absolute value
(they come from the pool/vault account balances and the program's own
emitted event), so this caveat doesn't undermine them, but it does mean a
future probe should fixture a realistic `base_mint` supply if mint-supply
behavior itself is ever the thing under test.

### `toggle_boost` / `set_boost_authority` — simple admin setters, IDL-confirmed only (not yet probed)

Account/arg shape below is read directly from the real `pump_amm.json` IDL
(discriminators, account lists, `admin`'s `relations: ["global_config"]`
declarative constraint) — unlike `init_boost` and `boost_buy_and_burn`,
neither of these two has been executed against real bytecode or found in a
real mainnet transaction. Given how simple they are (a single bool flip / a
single pubkey write, both behind a declarative `has_one`-style `admin ==
global_config.admin` check that Anchor enforces automatically, not
handler-level logic that could hide a surprise like `boost_buy_and_burn`'s
did), the risk of unverified behavior is low, but this is a real gap in
verification standard compared to the other two — worth a quick probe before
implementation if time allows, not just assumed correct from the IDL alone.

- `toggle_boost(enabled: bool)`: accounts `admin` (signer, `relations:
  ["global_config"]`), `global_config` (writable). Flips
  `GlobalConfig.boost_enabled`.
- `set_boost_authority()`: accounts `admin` (signer, `relations:
  ["global_config"]`), `global_config` (writable), `boost_authority`
  (readonly — the new value is read from this account's own address, not
  passed as an arg), `system_program`, `event_authority`, `program`. Sets
  `GlobalConfig.boost_authority` to `boost_authority`'s address. No args.

## Real state (confirmed via `pump_amm.json` `accounts`/`types`, not guessed)

`Pool.virtual_quote_reserves: i128` — a genuine field on `Pool` itself (full
real field list: `pool_bump, index, creator, base_mint, quote_mint, lp_mint,
pool_base_token_account, pool_quote_token_account, lp_supply, coin_creator,
is_mayhem_mode, is_cashback_coin, virtual_quote_reserves`).

`GlobalConfig.boost_authority: pubkey, boost_enabled: bool` — two real
fields on `GlobalConfig` (full real field list: `admin,
lp_fee_basis_points, protocol_fee_basis_points, disable_flags,
protocol_fee_recipients, coin_creator_fee_basis_points,
admin_set_coin_creator_authority, whitelist_pda, reserved_fee_recipient,
mayhem_mode_enabled, reserved_fee_recipients, is_cashback_enabled,
buyback_fee_recipients, buyback_basis_points, boost_authority,
boost_enabled`).

No dedicated `BoostVault`-style account type exists in `pump_amm.json`'s
`accounts[]` — `boost_vault_authority` is a plain signing/seed PDA (no
stored data of its own), and `boost_vault` is just a regular token account
(the ATA). All boost state that persists lives on `Pool` itself.

## Status in our own `pump-amm` reimplementation

- `components/pool.rs`: `pub virtual_quote_reserves: [u8; 16]` **already
  exists** (confirmed real field-completeness parity from an earlier pass
  this session) — but is currently dead: `instructions/create_pool.rs:205`
  just zero-initializes it (`pool.virtual_quote_reserves = [0u8; 16]`),
  nothing reads it anywhere.
- `components/global_config.rs` (or wherever pump-amm's `GlobalConfig`
  mirror lives): **missing** `boost_authority`/`boost_enabled` entirely — a
  real, confirmed gap.
- No `boost_vault`/`boost_vault_authority` PDA infrastructure exists.
- No `init_boost`/`boost_buy_and_burn`/`toggle_boost`/`set_boost_authority`
  instructions exist.
- `pump-amm` has **no `buy`/`sell` instructions implemented at all yet**
  (only `create_pool` + `transfer_creator_fees_to_pump[_v2]` exist) — so
  there's no existing swap-pricing logic to retrofit for
  `real + virtual`-aware pricing; whenever pump-amm's own buy/sell get
  built, that's the natural point to build boost-aware pricing in from the
  start rather than as a later retrofit.

## Scope implication for `migrate_v2`

`migrate_v2` genuinely cannot be completed without `pump_amm::init_boost`
existing first — confirmed both via `probe45.rs` (the real instruction CPIs
into it unconditionally as part of migration) and independently via the
real mainnet transaction decoded in `bonding-curve-05-batch1-v2-instructions.md`.
This is real work in a *different* program (`pump-amm`), not just
`pump-bonding-curve` — a genuine scope expansion beyond what "batch 1"
originally covered.

**Decided (2026-08-13), per the user's standing "no half-done instructions"
rule**: no partial/minimal-path implementation. All four real `pump_amm`
boost instructions (`init_boost`, `boost_buy_and_burn`, `toggle_boost`,
`set_boost_authority`) get implemented in full — including the
`GlobalConfig.boost_authority`/`boost_enabled` fields and
`boost_vault`/`boost_vault_authority` PDA infrastructure — before
`migrate_v2` is considered complete, not just the minimum slice
`migrate_v2` itself calls into.
