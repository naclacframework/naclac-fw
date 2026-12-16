# Donation Relay Program — Overview

| | |
|---|---|
| Program address | `RLAYHr9TRFcKB2ubYQhspcnXiaGpaVzNQvHytt47RZu` |
| IDL `metadata.name` | `donation_relay` |
| IDL `metadata.version` | `0.6.0` |
| IDL `metadata.description` | "Donation Relay Program" |
| Relayer address (hardcoded `signer.address` on admin/cranking instructions) | `AUTHoQhF84kSTdmacHU4ncRvbRSKnbVX6AUijnTcVYz2` |
| Jupiter Aggregator v6 (swap CPI target) | `JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4` |
| Settlement/output mint | USDC `EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v` |

Source: the real IDL (`RLAYHr9TRFcKB2ubYQhspcnXiaGpaVzNQvHytt47RZu-idl.json`, user-supplied, downloaded
from wherever the deployed program publishes its IDL account). No client SDK exists anywhere in this
repo or elsewhere we've found — this IDL is the only prior-art source. Confirmed via `probe1`
(`reference/donation-relay-probe/src/bin/probe1.rs`) against the real dumped `.so` binary for anything
not fully specified by the IDL alone (see `02-donate-pubkey-config-id-with-payer-v1.md`).

## What it is

A **general-purpose donation/tipping relay** — not part of the `pump`/`pump_amm`/`pump_fees` program
family, despite `pump_fees` CPI'ing into it (via `crank_donation_fee_pda`, using this program's
`donate_pubkey_config_id_with_payer_v1` instruction, per `pump_fees`'s own
`IX_DONATE_PUBKEY_CONFIG_ID_WITH_PAYER_V1` discriminator constant). Donors deposit tokens against a
`(config_id, mint)` campaign; a centralized "relayer" key periodically closes epochs, swaps accumulated
donations to USDC via Jupiter, and distributes to beneficiary/fee/tip recipients by basis-point shares.

Two account-permission tiers, both directly visible in the IDL (not inferred):
- **Permissionless** (`donate_v1`, `donate_native_v1`, `donate_pubkey_config_id_v1`,
  `donate_pubkey_config_id_with_payer_v1`, `donate_native_pubkey_config_id_v1`) — no hardcoded signer,
  anyone can donate.
- **Relayer-only** (`close_donation_epoch_v1`, `just_swap_v1`, `distribute_after_just_swapping_v1`,
  `distribute_non_swap_output_mint_v1`, `swap_then_distribute_v1`, `upsert_mint_whitelist_v1`) — the
  IDL hardcodes `signer.address = AUTHoQhF84kSTdmacHU4ncRvbRSKnbVX6AUijnTcVYz2` directly on the account
  entry.

## Scope of this reimplementation (current pass)

**Only `donate_pubkey_config_id_with_payer_v1` is being built right now.** It's the one instruction
`pump_fees`'s `crank_donation_fee_pda` actually needs (per `pump_fees`'s own `IX_DONATE_PUBKEY_CONFIG_ID_WITH_PAYER_V1`
constant) — nothing else in `donation_relay` is required to unblock `pump_fees`'s remaining two
instructions. The rest of `donation_relay` (`donate_v1` and its siblings, `close_donation_epoch_v1`,
`just_swap_v1`, `swap_then_distribute_v1`, `distribute_after_just_swapping_v1`,
`distribute_non_swap_output_mint_v1`, `upsert_mint_whitelist_v1`) is explicitly deferred to a later pass,
per plan.

## Why `pump_fees` calls this specific instruction

`donate_pubkey_config_id_with_payer_v1`'s own IDL doc: "Same as [`donate_pubkey_config_id_v1`] but with
a separate `payer` account for initializing PDAs. Use when `from` carries data (e.g. is a PDA escrow)
and therefore cannot fund `init_if_needed` accounts via the system program transfer." This matches
`pump_fees`'s `donation_fee_pda` exactly: a PDA-owned escrow account (not a real wallet) that must
`invoke_signed` as the donor (`from`), and therefore needs a separate real-wallet `payer` to cover rent
for any accounts this instruction creates.
