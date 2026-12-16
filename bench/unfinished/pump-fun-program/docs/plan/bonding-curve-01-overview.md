# Pump Bonding Curve Program — Overview (Scoped Pass)

> **Superseded.** This doc describes the original 5-instruction scoped pass.
> The scope was later deliberately expanded (`buy`/`sell`, full `create`
> mint-out, `set_params`, `set_buyback_fee_recipients`) — see
> `fees-07-donation-relay-progress.md` for the current, accurate state of
> `pump-bonding-curve`. Kept here as a historical record of the original
> scoping rationale, not as a current description of what's implemented.

Source: `pump-public-docs/idl/pump.json` (Anchor IDL, full `instructions`/`accounts`/`types` arrays read for the
items covered below — not a full-IDL read), `reference/pump-rust-client/src/{pda.rs,constants.rs,state.rs}`,
and this repo's own `pump-fees/docs/plan/{fees-01-overview.md,cross-program-shared-layouts.md}` for what
`pump_fees` already assumes about this program.

## Why this doc exists, and why it's scoped down

`pump_fees` cannot go further without `pump` (the bonding curve program) actually existing on-chain: several of
its remaining, not-yet-implemented instructions (`create_fee_sharing_config`, `reset_fee_sharing_config(_v2)`,
`update_fee_shares(_v2)`) take a real `pump`-owned `bonding_curve` PDA as an account, and one of them
(`create_fee_sharing_config`) needs to CPI into a real `pump` instruction to reassign `bonding_curve.creator`.
Per the earlier discussion: `pump_fees`, `pump`, and `pump-amm` are mutually dependent in this benchmark — none
can be fully tested in isolation — so the only workable order is to build the **minimum slice of `pump`** that
unblocks `pump_fees`'s remaining instructions, verify that slice works, then resume `pump_fees`.

**This is deliberately not a full `pump` reimplementation.** The real `pump` program has ~35 instructions
(trading, mayhem mode, cashback, volume accumulators, quote-mint whitelisting, migration to AMM, etc. — see the
full instruction list pulled from the IDL below). Five are in scope for this pass:

| Instruction | Why it's needed now |
|---|---|
| `initialize` | Creates the `Global` singleton. `pump_fees::initialize_fee_program_global` reads `Global.authority` (see `cross-program-shared-layouts.md`) — currently faked in tests via raw account injection; a real `pump` needs a real way to create this account. |
| `create` | Creates a `BondingCurve` PDA for a mint. `create_fee_sharing_config`, `reset_fee_sharing_config(_v2)`, and `update_fee_shares(_v2)` all take `bonding_curve` as an account — there must be a real one to pass. |
| `migrate_bonding_curve_creator` | The CPI target `pump_fees::create_fee_sharing_config` calls to reassign `bonding_curve.creator` to the new `sharing_config` PDA (see `PUMP_CREATOR_FEE_README.md` / `cross-program-shared-layouts.md`). Without this, `create_fee_sharing_config` has nothing to CPI into. |
| `distribute_creator_fees` | CPI target `pump_fees::reset_fee_sharing_config`/`update_fee_shares` (v1) call to sweep `pump_creator_vault` and pay it out pro-rata to `remaining_accounts`. Empirically confirmed via `reference/fee-tier-probe/src/bin/probe11.rs` (see `fees-06-open-questions.md` #15) — a real end-to-end CPI chain, not inferred. |
| `distribute_creator_fees_v2` | Same as above, for the generic-quote-mint `_v2` siblings (`reset_fee_sharing_config_v2`/`update_fee_shares_v2`), per `docs/instructions/CREATOR_FEE_SHARING.md`'s already-documented account shape. |

Everything else — `buy`/`sell`/`buy_v2`/`sell_v2`/`buy_exact_*`, `migrate`/`migrate_v2`, cashback, mayhem mode,
volume accumulators, quote-mint management, admin instructions other than what's listed above — is **out of
scope for this pass**. Once `pump_fees`'s fee-sharing instructions are implemented and tested against this
minimal slice, `pump` can be revisited for a proper full-instruction pass (its own `pump-0X-*.md` continuation),
the same way `pump-amm` will be after that.

`create_donation_fee_pda` / `crank_donation_fee_pda` are **not** unblocked by this pass — besides `bonding_curve`
they also need a `pool` account and, for `crank_donation_fee_pda`, a *third*, entirely separate external program
(the donation-relay program, `RLAYHr9TRFcKB2ubYQhspcnXiaGpaVzNQvHytt47RZu`, per `fees-01-overview.md`'s Identity
table). They stay deferred past this pass.

## Full `pump` instruction list (for scope reference only, not implemented here)

`add_quote_mint`, `admin_set_creator`, `admin_set_idl_authority`, `admin_update_token_incentives`, `buy`,
`buy_exact_quote_in_v2`, `buy_exact_sol_in`, `buy_v2`, `claim_cashback`, `claim_cashback_v2`,
`claim_token_incentives`, `close_user_volume_accumulator`, `collect_creator_fee`, `collect_creator_fee_v2`,
**`create`**, `create_v2`, **`distribute_creator_fees`**, **`distribute_creator_fees_v2`**, `extend_account`,
`get_minimum_distributable_fee`, `init_user_volume_accumulator`, **`initialize`**, `migrate`,
**`migrate_bonding_curve_creator`**, `migrate_v2`, `remove_quote_mint`, `sell`, `sell_v2`, `set_creator`,
`set_mayhem_virtual_params`, `set_metaplex_creator`, `set_params`, `set_reserved_fee_recipients`,
`set_virtual_quote_reserves`, `sync_user_volume_accumulator`, `toggle_cashback_enabled`, `toggle_create_v2`,
`toggle_mayhem_mode`, `update_buyback_config`, `update_global_authority`. (In-scope instructions bolded.)

## Identity

| Field | Value |
|---|---|
| Program name (IDL `metadata.name` / Anchor account namespace) | `pump` |
| Real program address (mainnet) | `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` |
| Our reimplementation's declared program ID (`pump-bonding-curve/Naclac.toml`, already set) | `FoN4cWC8wuVYK3Dd2ge1WVTLpPUvj4CcWXZsq4wmadwD` |
| Location in this repo | `examples/pump-fun-program/pump-bonding-curve/programs/pump` (currently the unmodified `naclac init` scaffold — `counter`/`increment` placeholder, not yet touched) |

Note the address mismatch is intentional and already relied upon: `pump_fees`'s own `constants.rs` already
declares `PUMP_PROGRAM_ID = address!("FoN4cWC8wuVYK3Dd2ge1WVTLpPUvj4CcWXZsq4wmadwD")` with the comment "Our
reimplemented `pump` bonding-curve program's declared ID" — i.e. `pump_fees` is already wired to expect *our*
program ID here, not the real mainnet one. `pump-bonding-curve/Naclac.toml` already declares the matching
`pump = "FoN4cWC8wuVYK3Dd2ge1WVTLpPUvj4CcWXZsq4wmadwD"` keypair mapping, so no ID changes are needed to start
implementing — this was set up ahead of time.

## Relationship to `pump_fees`

Confirmed (from `pump_fees.json`, this session, cross-checked against `cross-program-shared-layouts.md`):

- `initialize_fee_program_global` performs a **plain non-owned account read** (not a CPI) of `pump::Global`,
  seeded `[b"global"]` under `pump`'s own program ID, checking `owner = PUMP_PROGRAM_ID` explicitly since it
  isn't `pump_fees`'s own account.
- `create_fee_sharing_config` performs a **real CPI** into `pump::migrate_bonding_curve_creator`, passing the
  `bonding_curve` PDA (`[b"bonding-curve", mint]` under `pump`'s program ID) as a writable account, to reassign
  `bonding_curve.creator` from a wallet pubkey to the new `sharing_config` PDA's own pubkey.
- `reset_fee_sharing_config(_v2)` and `update_fee_shares(_v2)` take `bonding_curve` as a **read-only** account —
  no CPI, just a `relations`-style consistency read (exact field(s) read: TBD, see `bonding-curve-04-open-questions.md`).
- `reset_fee_sharing_config(_v2)` and `update_fee_shares(_v2)` additionally perform a **real CPI** into
  `pump::distribute_creator_fees(_v2)`, sweeping `pump_creator_vault` (seeds `[b"creator-vault", sharing_config]`
  under `pump`'s own program ID) and paying it out pro-rata to whatever `remaining_accounts` the `pump_fees` caller
  forwards — empirically confirmed end-to-end via `reference/fee-tier-probe/src/bin/probe11.rs`, see
  `fees-06-open-questions.md` #15.

No other CPI direction exists in this slice — `pump` never calls into `pump_fees`; the CPI arrow points
`pump_fees → pump`, opposite of the `pump → pump_fees::get_fees` CPI documented for trading in
`fees-01-overview.md` (which stays out of scope here, since `buy`/`sell` aren't part of this pass).
