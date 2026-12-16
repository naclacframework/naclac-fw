# Pump Bonding Curve Program — Accounts and State (Scoped Pass)

Source: `pump-public-docs/idl/pump.json` `accounts` (discriminator list) + `types` (struct layouts), read in full
for `Global` and `BondingCurve` only — the other four declared account types (`FeeConfig`,
`GlobalVolumeAccumulator`, `SharingConfig`, `UserVolumeAccumulator`) exist in the real IDL but are out of scope
per `bonding-curve-01-overview.md` and not detailed here.

Same Anchor/Borsh layout notes as `fees-02-accounts-and-state.md`: `pubkey` = 32 bytes, `bool` = 1 byte, fixed
`array` = element bytes with no length prefix, discriminators are the real IDL's verbatim 8-byte Anchor sighash
prefixes (not recomputed).

---

## 1. `Global`

Discriminator: `[167, 232, 232, 177, 200, 108, 114, 127]`

PDA seeds: `[GLOBAL_SEED = b"global"]` — a single global singleton, no per-mint variant. Matches
`pump-fees`'s own `PUMP_GLOBAL_SEED` constant (`constants.rs`) and `pump_global` mirror account attribute
(`seeds = [PUMP_GLOBAL_SEED], seeds::program = PUMP_PROGRAM_ID`).

Real IDL field list, in declaration order (full struct — not all fields are relevant to this pass, kept complete
for layout-offset accuracy since anything built here must keep `authority` at the same byte offset
`pump_fees`'s mirror already assumes):

| Field | Type | Notes |
|---|---|---|
| `initialized` | `bool` | Marked "Unused" in the real IDL's own docs |
| `authority` | `pubkey` | **The only field `pump_fees::initialize_fee_program_global` reads** (via its local `Global` mirror, `pump_global.rs`) |
| `fee_recipient` | `pubkey` | Out of scope this pass (trading) |
| `initial_virtual_token_reserves` | `u64` | Out of scope this pass (bonding-curve pricing math) |
| `initial_virtual_sol_reserves` | `u64` | Out of scope this pass |
| `initial_real_token_reserves` | `u64` | Out of scope this pass |
| `token_total_supply` | `u64` | Out of scope this pass |
| `fee_basis_points` | `u64` | Out of scope this pass |
| `withdraw_authority` | `pubkey` | Out of scope this pass |
| `enable_migrate` | `bool` | Marked "Unused" in the real IDL |
| `pool_migration_fee` | `u64` | Out of scope this pass |
| `creator_fee_basis_points` | `u64` | Out of scope this pass |
| `fee_recipients` | `[pubkey; 7]` | Out of scope this pass |
| `set_creator_authority` | `pubkey` | Out of scope this pass |
| `admin_set_creator_authority` | `pubkey` | Out of scope this pass |
| `create_v2_enabled` | `bool` | Out of scope this pass (`create_v2` not implemented) |
| `whitelist_pda` | `pubkey` | Out of scope this pass |
| `reserved_fee_recipient` | `pubkey` | Out of scope this pass |
| `mayhem_mode_enabled` | `bool` | Out of scope this pass |
| `reserved_fee_recipients` | `[pubkey; 7]` | Out of scope this pass |
| `is_cashback_enabled` | `bool` | Out of scope this pass |
| `buyback_fee_recipients` | `[pubkey; 8]` | Out of scope this pass |
| `buyback_basis_points` | `u64` | Out of scope this pass |
| `initial_virtual_quote_reserves` | `u64` | Out of scope this pass |
| `whitelisted_quote_mints` | `[pubkey; 1]` | Out of scope this pass |

**Implementation decision for this pass**: don't reproduce all 24 fields byte-for-byte. `pump_fees`'s own mirror
of this account (`pump_global.rs`) only models `_reserved_leading: [u8; 1]` + `authority: Address` — i.e. it
already only reads the first 33 bytes after the discriminator and ignores everything past `authority`. So the
real `Global` component built here only needs `initialized: bool` then `authority: Address` to be correct for
`pump_fees` to keep reading it correctly; fields after `authority` can be added later (in the full `pump` pass)
without breaking `pump_fees`'s existing mirror, since a `pump_fees`-side read only ever needs its own struct's
size, never the full real one.

Written by: `initialize` (create, in scope). Everything else that reads/writes remaining fields
(`update_global_authority`, `set_params`, `admin_set_creator`, etc.) is out of scope this pass.

---

## 2. `BondingCurve`

Discriminator: `[23, 183, 248, 55, 96, 216, 172, 96]`

PDA seeds: `[BONDING_CURVE_SEED = b"bonding-curve", mint]` — one per token mint.

| Field | Type | Notes |
|---|---|---|
| `virtual_token_reserves` | `u64` | Out of scope this pass (pricing math — no `buy`/`sell` implemented) |
| `virtual_quote_reserves` | `u64` | Out of scope this pass |
| `real_token_reserves` | `u64` | Out of scope this pass |
| `real_quote_reserves` | `u64` | Out of scope this pass |
| `token_total_supply` | `u64` | Out of scope this pass |
| `complete` | `bool` | Out of scope this pass (graduation-to-AMM flag; no `migrate` implemented) |
| `creator` | `pubkey` | **In scope** — the field `create_fee_sharing_config`'s CPI into `migrate_bonding_curve_creator` reassigns; also what `reset_fee_sharing_config(_v2)`/`update_fee_shares(_v2)` presumably relations-check (see open questions) |
| `is_mayhem_mode` | `bool` | Out of scope this pass |
| `is_cashback_coin` | `bool` | Out of scope this pass |
| `quote_mint` | `pubkey` | Out of scope this pass (SOL-quote path only, per `bonding-curve-01-overview.md`'s scope note) |

**Implementation decision for this pass**: unlike `Global` (read by a *different* program, so only the leading
prefix matters), `BondingCurve` is owned and both read *and written* by `pump` itself (`create` writes it,
`migrate_bonding_curve_creator` mutates `creator` in place). There's no cross-program byte-offset constraint
forcing a partial struct here — but per the same "don't build what nothing needs yet" scoping used throughout
this pass, only the fields `create`/`migrate_bonding_curve_creator` actually touch need real values:

- `creator` — must be set correctly by `create` (from its `creator: pubkey` arg) and correctly mutable by
  `migrate_bonding_curve_creator`.
- The reserve/`complete`/`quote_mint`/mode fields can be zero-initialized by `create` and left unused; nothing
  in this pass's instruction set reads them. Field order should still match the real layout above (so the
  struct is forward-compatible with the later full `pump` pass, and so `bump`/padding decisions made now don't
  need to be revisited), but exact zero-value semantics for out-of-scope fields don't matter yet.

Written by: `create` (create, in scope), `migrate_bonding_curve_creator` (mutates `creator` only, in scope).
Read by: `create_fee_sharing_config` (CPI target reads/writes `creator`), `reset_fee_sharing_config(_v2)` /
`update_fee_shares(_v2)` (read-only reference, exact field TBD).
