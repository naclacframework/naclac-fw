# Pump AMM Program — Overview (Scoped Pass)

Source: `pump-public-docs/idl/pump_amm.json` (Anchor IDL, `instructions` array read in full for the two items
covered below — not a full-IDL read), `docs/instructions/CREATOR_FEE_SHARING.md` /
`docs/instructions/COLLECT_CREATOR_FEE.md`, and this repo's own `fees-01-overview.md` /
`bonding-curve-01-overview.md` for what `pump_fees`/`pump` already assume about this program.

## Why this doc exists, and why it's scoped down

`pump_fees`'s last four unimplemented instructions (`reset_fee_sharing_config(_v2)`, `update_fee_shares(_v2)`)
each unconditionally require `pump_amm_program` as an account — confirmed by diffing their real account lists in
`pump_fees.json` byte-for-byte (see `fees-01-overview.md`'s 2026-07-31 scope-correction note). None of `pump_amm`
exists in this repo yet — no `examples/pump-fun-program/pump-amm/` directory. This doc scopes the **minimum slice**
of `pump_amm` needed to unblock those four `pump_fees` instructions, the same way `bonding-curve-01-overview.md`
scoped `pump` down to three (now five) instructions instead of a full reimplementation.

**This is deliberately not a full `pump_amm` reimplementation.** The real `pump_amm` program has 29 instructions
(pool creation, `buy`/`sell`/`deposit`/`withdraw`, boost/burn mechanics, cashback, volume accumulators, token
incentives, admin config, etc.). Only two are in scope for this pass:

| Instruction | Why it's needed now |
|---|---|
| `transfer_creator_fees_to_pump` | CPI target `pump_fees::reset_fee_sharing_config`/`update_fee_shares` (v1, WSOL-only) call to sweep the AMM-side `coin_creator_vault_ata` and forward it into `pump`'s `pump_creator_vault`. Empirically confirmed end-to-end (real bytecode, not inferred) via `reference/fee-tier-probe/src/bin/probe11.rs` — see `fees-06-open-questions.md` #15. |
| `transfer_creator_fees_to_pump_v2` | Same as above, for the generic-quote-mint `_v2` siblings (`reset_fee_sharing_config_v2`/`update_fee_shares_v2`). Account shape already fully documented in `docs/instructions/CREATOR_FEE_SHARING.md`, not yet independently probed against real bytecode — see open question below. |

Everything else — `buy`/`sell`/`deposit`/`withdraw`, pool creation/config, boost/burn, cashback, volume
accumulators, token incentives, `collect_coin_creator_fee` (the *non*-sharing-config single-creator collection
path, per `docs/instructions/COLLECT_CREATOR_FEE.md` — irrelevant to the `pump_fees` CPI chain since a coin with
a `sharing_config` never uses it) — is **out of scope for this pass**. Once `pump_fees`'s remaining four
instructions are implemented and tested against this minimal slice, `pump_amm` can be revisited for a proper
full-instruction pass, the same way `pump` will be after its own current scoped pass.

## Full `pump_amm` instruction list (for scope reference only, not implemented here)

`admin_set_coin_creator`, `admin_update_token_incentives`, `boost_buy_and_burn`, `buy`, `buy_exact_quote_in`,
`claim_cashback`, `claim_token_incentives`, `close_user_volume_accumulator`, `collect_coin_creator_fee`,
`create_config`, `create_pool`, `deposit`, `disable`, `extend_account`, `init_boost`,
`init_user_volume_accumulator`, `migrate_pool_coin_creator`, `sell`, `set_boost_authority`, `set_coin_creator`,
`set_reserved_fee_recipients`, `sync_user_volume_accumulator`, `toggle_boost`, `toggle_cashback_enabled`,
`toggle_mayhem_mode`, **`transfer_creator_fees_to_pump`**, **`transfer_creator_fees_to_pump_v2`**, `update_admin`,
`update_buyback_config`, `update_fee_config`, `withdraw`. (In-scope instructions bolded.)

## Identity

| Field | Value |
|---|---|
| Program name (IDL `metadata.name`) | `pump_amm` |
| Real program address (mainnet) | `pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA` |
| Our reimplementation's declared program ID | **not yet assigned** — no `pump-amm` example directory exists yet; assign a fresh keypair via `naclac init`/`naclac generate` when scaffolding, the same way `pump-bonding-curve`'s `FoN4cWC8wuVYK3Dd2ge1WVTLpPUvj4CcWXZsq4wmadwD` was assigned, and wire it into `pump_fees::constants.rs` as a new `PUMP_AMM_PROGRAM_ID` constant (that constant does not exist yet either — grepped, confirmed absent) |
| Location in this repo | none yet — to be created at `examples/pump-fun-program/pump-amm/` |

## Relationship to `pump_fees` and `pump`

Confirmed (from `pump_amm.json`, cross-checked against `docs/instructions/CREATOR_FEE_SHARING.md` and
`reference/fee-tier-probe/src/bin/probe11.rs`'s real end-to-end run):

- `pump_fees::reset_fee_sharing_config`/`update_fee_shares` (v1) perform a **real CPI** into
  `pump_amm::transfer_creator_fees_to_pump`, passing `coin_creator = sharing_config`'s own pubkey (the same
  "a PDA can act as `coin_creator`" pattern `pump::distribute_creator_fees` relies on via
  `bonding_curve.creator == sharing_config`).
- `transfer_creator_fees_to_pump`'s real account list (9 accounts: `wsol_mint`, `token_program`,
  `system_program`, `associated_token_program`, `coin_creator`, `coin_creator_vault_authority`,
  `coin_creator_vault_ata`, `pump_creator_vault`, `event_authority`, `program`) has **no `payer` account at all**
  — confirmed both by the real IDL and by probe11 succeeding without one. It sweeps `coin_creator_vault_ata` via
  a **close → recreate → forward** sequence (see `amm-02-instructions.md`), which is self-funding: the closed
  WSOL account's own lamports pay for its own recreation, and the remainder is forwarded on to `pump`'s
  `pump_creator_vault` (a plain PDA under `pump`'s own program ID, not `pump_amm`'s).
- `pump_creator_vault`'s seeds (`[b"creator-vault", coin_creator]`) are derived under **`pump`'s** program ID even
  though this instruction lives on `pump_amm` — `pump_amm` never signs for it (no `invoke_signed` needed on the
  destination side), it's a plain lamport transfer target.
- No CPI direction exists from `pump_amm` back into `pump_fees` in this slice — the arrow is
  `pump_fees → pump_amm`, the same direction as `pump_fees → pump`'s `distribute_creator_fees` CPI documented in
  `bonding-curve-01-overview.md`.

## Open question

`transfer_creator_fees_to_pump_v2`'s account shape (generic `quote_mint` instead of hardcoded `wsol_mint`, plus a
`pump_creator_vault_ata` destination for non-native quotes) is fully documented in
`docs/instructions/CREATOR_FEE_SHARING.md` and cross-checked directly against the real IDL (`pump_amm.json` lines
4476-4722) in this doc, but — unlike v1 — has **not** been independently exercised against the real bytecode the
way probe11 did for v1. Its mechanics are inferred from strong evidence (documented account shape + v1's proven
close-recreate-forward pattern for the native case, non-native case documented as "does a token transfer between
ATAs and creates the destination ATA if needed"), not re-verified empirically. Low priority to re-probe given the
strength of the existing documentation, but flagged here rather than silently treated as equally certain to v1.
