# Pump Bonding Curve Program — Instructions (Scoped Pass)

> **Superseded — `create`'s scope section below is stale.** Real `create` was
> later fully implemented in `create.rs`: it now mints the full supply into
> `associated_bonding_curve` (via a real `mint_authority` PDA, matching real
> `pump` exactly) and creates that ATA — the "no initial mint-out" decision
> below no longer holds. `buy`/`sell` also exist now, contrary to this doc's
> original scope. See `fees-07-donation-relay-progress.md` for the current
> state. Metaplex metadata creation is still genuinely out of scope.

Source: `pump-public-docs/idl/pump.json` `instructions` (accounts + args + discriminator, read in full for the
three instructions below), `reference/pump-rust-client/src/pda.rs` + `constants.rs` (PDA seed constants,
cross-checked against the IDL's own `accounts[].pda.seeds`).

`initialize`, `create`, `migrate_bonding_curve_creator`, `distribute_creator_fees`, `distribute_creator_fees_v2` —
see `bonding-curve-01-overview.md` for why these five and not the other ~30.

---

## 1. `initialize`

Discriminator: `[175, 175, 109, 31, 13, 152, 155, 237]`. Args: none.

| Account | Writable | Signer | Notes |
|---|---|---|---|
| `global` | yes | no | PDA `[b"global"]` — the account being created |
| `user` | yes | **yes** | Payer; becomes `Global.authority` (real `pump` semantics — confirmed by `docs/PUMP_PROGRAM_README.md` describing `initialize` as setting up the program with the caller as authority, and by `update_global_authority` existing as the only other way to change it) |
| `system_program` | no | no | For account creation |

**naclac shape**: an `init`-style account (`Account<Global>` with `#[account(init, payer = user, seeds = [GLOBAL_SEED], ...)]`), writing `authority = user.address()` and zeroing/defaulting the rest (per `bonding-curve-02-accounts-and-state.md`'s scoping note — `initialized` can be set `true` for parity with the real program even though it's marked unused, cost is one byte).

No real business-logic constraints beyond "can only be called once" (implicit in `init` — a second call fails
because the PDA already exists). The real program doesn't appear to gate `initialize` behind any authority check
either (nothing to check against yet — it's the bootstrap instruction).

---

## 2. `create`

Discriminator: `[24, 30, 200, 40, 5, 28, 7, 119]`. Args (declaration order, matches on-chain arg parser order
per this framework's convention): `name: string`, `symbol: string`, `uri: string`, `creator: pubkey`.

Real IDL account list (`create`, not `create_v2` — `create_v2` adds mayhem-mode/cashback accounts, out of
scope):

| Account | Writable | Signer | PDA seeds (real) | In this pass? |
|---|---|---|---|---|
| `mint` | yes | **yes** | — (fresh keypair, not a PDA) | yes |
| `mint_authority` | no | no | `[b"mint-authority"]` | yes — needed to mint the initial supply in a full implementation, but this pass's `create` doesn't mint anything (see scope note below), so this account can be omitted entirely rather than derived-and-unused |
| `bonding_curve` | yes | no | `[b"bonding-curve", mint]` | yes — the account this pass exists to produce |
| `associated_bonding_curve` | yes | no | ATA of `(bonding_curve, token_program, mint)` | **no** — only needed if `create` also mints supply into it; omitted this pass, see below |
| `global` | no | no | `[b"global"]` | yes — real `pump::create` reads `Global` fields (initial reserves, etc.) that this pass doesn't reproduce; kept as an account purely so the instruction shape matches, but not required to be read for anything if this pass's `create` doesn't need those fields (see open questions) |
| `mpl_token_metadata` | no | no | fixed address `metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s` | **no** — metadata creation is out of scope, see below |
| `metadata` | yes | no | Metaplex PDA | **no** — same |
| `user` | yes | **yes** | — | yes (payer) |
| `system_program` | no | no | — | yes |
| `token_program` | no | no | — | yes (mint creation) |
| `associated_token_program` | no | no | — | **no** this pass (only needed alongside `associated_bonding_curve`) |
| `rent` | no | no | — | yes (SPL mint init) |
| `event_authority` | no | no | `[b"__event_authority"]` | out of scope — event emission isn't part of this pass; can be added when this program gets its own full-sweep pass, matching how `pump_fees` already has one |
| `program` | no | no | self | out of scope, same as above |

**Scope decision — no Metaplex metadata, no initial mint-out**: the real `create` mints the full token supply
into `associated_bonding_curve` and creates on-chain metadata via a Metaplex CPI. Neither is needed for
`pump_fees`'s remaining instructions — `create_fee_sharing_config`/`reset_fee_sharing_config(_v2)`/
`update_fee_shares(_v2)` only need a `bonding_curve` PDA to exist with a real `creator` field; none of them read
token supply, reserves, or metadata. Reproducing Metaplex CPI + full tokenomics here would be exactly the kind
of "full sweep" the user asked to defer. **This pass's `create` therefore only**:

1. Creates the SPL `mint` (standard `token_program::initialize_mint`, authority = `mint_authority` PDA or
   `user` — TBD, see open questions since real `pump` uses the PDA and nothing here depends on which choice is
   made yet).
2. Creates the `bonding_curve` PDA (`init`), writing `creator` from the `creator: pubkey` arg and
   zero/default-initializing the remaining fields per `bonding-curve-02-accounts-and-state.md`.

If a later pass needs `associated_bonding_curve`/minted supply/metadata, add them back then — this doesn't
foreclose it, it just isn't built now.

---

## 3. `migrate_bonding_curve_creator`

Discriminator: `[87, 124, 52, 191, 52, 38, 214, 232]`. Args: none.

| Account | Writable | Signer | PDA seeds (real) | Notes |
|---|---|---|---|---|
| `mint` | no | no | — | Identifies which bonding curve |
| `bonding_curve` | yes | no | `[b"bonding-curve", mint]` | The account being mutated (`creator` field reassigned) |
| `sharing_config` | no | no | `[b"sharing-config", mint]`, seeded under **`pump_fees`'s** program ID, not `pump`'s | The new value written into `bonding_curve.creator` — this account's own pubkey |
| `event_authority` | no | no | `[b"__event_authority"]` | Out of scope, same as `create` |
| `program` | no | no | self | Out of scope |

**No signer account at all in the real IDL.** This is the key finding driving this instruction's authorization
model: a mutating instruction with zero required transaction signers only makes sense if authorization instead
comes from **who is CPI-calling it** — i.e. real `pump` should reject a direct top-level call and only accept
this when invoked via CPI from the `pump_fees` program ID. The real program's docs describe an analogous
`UnauthorizedProgram` error (6000) gating `pump_fees::get_fees` the same way (`fees-01-overview.md`), but this
repo's own `pump_fees::get_fees` (`get_fees.rs`, already implemented) does **not** currently enforce any
caller-identity check either — it's PDA/account-shape checks only. So "verify the CPI caller is `pump_fees`" is
not a solved pattern anywhere in this framework yet, in either CPI direction. Tracked as an open question in
`bonding-curve-04-open-questions.md` rather than assumed solvable by copying existing code.

**Effect**: `bonding_curve.creator = sharing_config` (the account's own address, not a field read out of it —
matches `pump_fees`'s `create_fee_sharing_config` passing its freshly-created `sharing_config` PDA as this
instruction's `sharing_config` account). No other field changes.

This is the **only** in-scope instruction that both accepts an incoming CPI and mutates state — worth flagging
since it's also the first place this framework's CPI-caller-identity-check pattern gets exercised in the
`pump → (CPI from) pump_fees` direction rather than `pump_fees`'s existing `pump/pump_amm → (CPI from) pump_fees::get_fees` direction.

---

## 4. `distribute_creator_fees`

Discriminator: `[165, 114, 103, 0, 121, 206, 247, 81]`. Args: none. Returns `DistributeCreatorFeesEvent`.

| Account | Writable | Signer | PDA seeds (real) | Notes |
|---|---|---|---|---|
| `mint` | no | no | — | `relations: [sharing_config]` — must equal `sharing_config.mint` |
| `bonding_curve` | no | no | `[b"bonding-curve", mint]` | Read-only; only its `creator` field is consulted |
| `sharing_config` | no | no | `[b"sharing-config", mint]`, seeded under **`pump_fees`'s** program ID | Read-only source of the shareholder list to pay out |
| `creator_vault` | yes | no | `[b"creator-vault", bonding_curve.creator]` | The account being swept. Seeded by `bonding_curve.creator`, which the `migrate_bonding_curve_creator` invariant guarantees equals `sharing_config`'s own pubkey once a coin has opted into fee-sharing |
| `system_program` | no | no | — | Lamport transfers to shareholders |
| `event_authority` | no | no | `[b"__event_authority"]` | |
| `program` | no | no | self | |

Called via CPI from `pump_fees::reset_fee_sharing_config`/`update_fee_shares` (v1, WSOL-only) — confirmed
end-to-end (not inferred) via `reference/fee-tier-probe/src/bin/probe11.rs`, see `fees-06-open-questions.md` #15.
Same "no explicit signer, CPI-caller-identity is the real authorization model" shape as `migrate_bonding_curve_creator`
above — `pump_fees` is the only expected caller, matching the real docstring: *"Distributes creator fees to
shareholders based on their share percentages. The creator vault needs to have at least the minimum distributable
amount to distribute fees."*

**Effect, confirmed via probe11's before/after lamport diff**: sweeps `creator_vault`'s full balance down to the
real Solana rent-exempt minimum for a 0-byte account (`890,880` lamports), distributing the swept amount pro-rata
by `share_bps` to accounts supplied via `remaining_accounts` — one bare pubkey per shareholder, in the same order
as `sharing_config.shareholders`, matching the shape `docs/instructions/CREATOR_FEE_SHARING.md` already documents
for `distribute_creator_fees_v2`'s wrapped-SOL path. `remaining_accounts` must match the *current* shareholder
list exactly, or the real bytecode reverts `NotEnoughRemainingAccounts` (6013) — this is how probe11 discovered
the shared handler code path in the first place.

---

## 5. `distribute_creator_fees_v2`

Discriminator: `[255, 203, 19, 79, 244, 68, 8, 159]`. Args: `initialize_ata: bool`. Returns `DistributeCreatorFeesEvent`.

Same shape as `distribute_creator_fees` (v1) plus generic-quote-mint support, per the real IDL and
`docs/instructions/CREATOR_FEE_SHARING.md`'s already-verified account table:

| Account | Writable | Signer | PDA seeds (real) | Notes |
|---|---|---|---|---|
| `payer` | yes | **yes** | — | Pays rent for any shareholder ATAs created on the fly when `initialize_ata = true` |
| `mint` | no | no | — | `relations: [sharing_config]` |
| `bonding_curve` | no | no | `[b"bonding-curve", mint]` | |
| `sharing_config` | no | no | `[b"sharing-config", mint]` under `pump_fees` | |
| `creator_vault` | yes | no | `[b"creator-vault", bonding_curve.creator]` | |
| `system_program` | no | no | — | |
| `event_authority` | no | no | `[b"__event_authority"]` | |
| `program` | no | no | self | |
| `creator_vault_quote_token_account` | yes | no | ATA of `(creator_vault, quote_token_program, quote_mint)` | Source of the token transfer for non-native quotes; unused/uninitialized for wrapped SOL |
| `quote_mint` | no | no | — | Wrapped SOL for SOL-paired coins |
| `quote_token_program` | no | no | — | |
| `associated_token_program` | no | no | `ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL` | |

`remaining_accounts` layout for non-native quotes is `[shareholder_1, …, shareholder_N, ata_1, …, ata_N]`
(each `ata_i` the canonical ATA for that shareholder); for wrapped SOL it's bare pubkeys only, identical to v1 —
per `docs/instructions/CREATOR_FEE_SHARING.md`, already-verified documentation, not re-probed here since v1's
mechanics (probe11) and this doc's account shape together fully determine it.
