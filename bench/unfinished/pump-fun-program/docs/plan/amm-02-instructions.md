# Pump AMM Program — Instructions (Scoped Pass)

Source: `pump-public-docs/idl/pump_amm.json` `instructions` (accounts + args + discriminator, read in full for
the two instructions below), cross-checked against `docs/instructions/CREATOR_FEE_SHARING.md` and empirically
confirmed (v1 only) via `reference/fee-tier-probe/src/bin/probe11.rs`.

Only `transfer_creator_fees_to_pump`, `transfer_creator_fees_to_pump_v2` — see `amm-01-overview.md` for why these
two and not the other ~27.

---

## 1. `transfer_creator_fees_to_pump`

Discriminator: `[139, 52, 134, 85, 228, 229, 108, 241]`. Args: none.

Real docstring: *"Transfer creator fees to pump creator vault. If coin creator fees are currently below
rent.minimum_balance(TokenAccount::LEN) the transfer will be skipped."*

| Account | Writable | Signer | PDA seeds (real) | Notes |
|---|---|---|---|---|
| `wsol_mint` | no | no | — | Fixed to `So11111111111111111111111111111111111111112`; "Pump Canonical Pool are quoted in wSOL" per the real IDL's own doc comment |
| `token_program` | no | no | — | |
| `system_program` | no | no | — | For the final lamport forward |
| `associated_token_program` | no | no | `ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL` | |
| `coin_creator` | no | no | — | Plain account, not necessarily a wallet — `pump_fees` passes its own `sharing_config` PDA here |
| `coin_creator_vault_authority` | yes | no | `[b"creator_vault", coin_creator]` under `pump_amm`'s own program ID | PDA authority over `coin_creator_vault_ata`; `pump_amm` signs for it via `invoke_signed` since it derives under `pump_amm`'s own ID |
| `coin_creator_vault_ata` | yes | no | ATA of `(coin_creator_vault_authority, token_program, wsol_mint)` | Source of the sweep |
| `pump_creator_vault` | yes | no | `[b"creator-vault", coin_creator]` under **`pump`'s** program ID | Destination — note this is derived under a *different* program's ID than the instruction that writes to it; no `invoke_signed` needed on this side since it's a plain lamport transfer target, not a PDA `pump_amm` needs to sign for |
| `event_authority` | no | no | `[b"__event_authority"]` | |
| `program` | no | no | self | |

**No `payer` account.** Confirmed both by the real IDL (absent from the list above) and by
`reference/fee-tier-probe/src/bin/probe11.rs` succeeding without ever providing one.

**Effect, confirmed via probe11's real end-to-end CPI trace and before/after balance diff** (real logs, not
inferred): a **close → recreate → forward** sequence —

1. `Token::CloseAccount` on `coin_creator_vault_ata`, forwarding its full lamport balance (wrapped-SOL amount +
   the account's own rent-exempt reserve) to `coin_creator_vault_authority`.
2. `AssociatedToken::Create`, recreating a fresh zero-balance `coin_creator_vault_ata` at the same derived
   address, self-funded from the lamports `coin_creator_vault_authority` now holds — so the vault stays a valid,
   initialized WSOL account ready to accrue future fees, rather than being permanently closed.
3. A plain `System::Transfer` forwarding the remaining lamports (the swept WSOL amount) from
   `coin_creator_vault_authority` on to `pump_creator_vault`.

This matches the real IDL's own docstring: fees don't vanish into `pump_amm`, they land in `pump`'s
`pump_creator_vault`, ready for `pump::distribute_creator_fees` (see `bonding-curve-03-instructions.md`) to pay
out to shareholders in the same outer instruction.

---

## 2. `transfer_creator_fees_to_pump_v2`

Discriminator: `[1, 33, 78, 185, 33, 67, 44, 92]`. Args: none.

Same shape as v1 plus generic-quote-mint support — per the real IDL (`pump_amm.json` lines 4476-4722) and
`docs/instructions/CREATOR_FEE_SHARING.md`'s already-verified account table. **Not independently re-probed against
real bytecode** (see `amm-01-overview.md`'s open question) — this table is direct IDL transcription, not inferred.

| Account | Writable | Signer | PDA seeds (real) | Notes |
|---|---|---|---|---|
| `payer` | yes | **yes** | — | Pays rent for `pump_creator_vault_ata` when it's initialized by this instruction (non-native quote only) |
| `quote_mint` | no | no | — | Generic — wrapped SOL for SOL-paired coins, any SPL mint otherwise |
| `token_program` | no | no | — | |
| `system_program` | no | no | — | |
| `associated_token_program` | no | no | `ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL` | |
| `coin_creator` | no | no | — | |
| `coin_creator_vault_authority` | yes | no | `[b"creator_vault", coin_creator]` under `pump_amm` | |
| `coin_creator_vault_ata` | yes | no | ATA of `(coin_creator_vault_authority, token_program, quote_mint)` | Source |
| `pump_creator_vault` | yes | no | `[b"creator-vault", coin_creator]` under `pump` | |
| `pump_creator_vault_ata` | yes | no | ATA of `(pump_creator_vault, token_program, quote_mint)` | Destination for non-native quotes; initialized on the fly by this instruction if empty (rent paid by `payer`); unused/uninitialized for wrapped SOL, per `docs/instructions/CREATOR_FEE_SHARING.md` |
| `event_authority` | no | no | `[b"__event_authority"]` | |
| `program` | no | no | self | |

**Effect** (per `docs/instructions/CREATOR_FEE_SHARING.md`, not independently re-probed): for wrapped-SOL quotes,
same close-and-recreate-to-forward-lamports behavior as v1; for non-native quotes, a plain token transfer between
`coin_creator_vault_ata` and `pump_creator_vault_ata`, creating the destination ATA on the fly if it doesn't
already exist.
