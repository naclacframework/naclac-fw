# `donate_pubkey_config_id_with_payer_v1`

Discriminator: `[120, 217, 57, 241, 135, 104, 139, 184]` (matches `pump_fees`'s own
`IX_DONATE_PUBKEY_CONFIG_ID_WITH_PAYER_V1` constant).

## Accounts (IDL order)

`W`=writable, `S`=signer, `PDA`=derived (seeds shown).

| # | Account | W | S | PDA / notes |
|---|---|---|---|---|
| 1 | `epoch_tracker` | W | | PDA `[b"epoch_tracker_v1", config_id, mint]` — `init_if_needed`, confirmed via `probe1` (created fresh, `state=Initialized`, `current_epoch=0`) |
| 2 | `debouncer` | W | | PDA `[b"debouncer_v1", config_id, mint]` — `init_if_needed`, confirmed via `probe1` |
| 3 | `debouncer_token_account` | W | | ATA: owner=`debouncer`, mint=`mint`, program=`token_program` — `init_if_needed` (real `Create`/idempotent-ATA logs observed in `probe1`) |
| 4 | `mint` | W | | The donated token's mint |
| 5 | `from_token_account` | W | | ATA: owner=`from`, mint=`mint`, program=`token_program` |
| 6 | `from` | W | S | The donor — signs directly (see `payer` below for why a *separate* payer exists) |
| 7 | `payer` | W | S | Pays rent for any `init_if_needed` account above. Real purpose (per this instruction's own IDL doc): needed when `from` "carries data (e.g. is a PDA escrow)" and can't itself fund a system-program transfer |
| 8 | `mint_whitelist` | | | PDA `[b"mint_whitelist_v1"]`, global singleton — **must already exist**; nothing in this instruction's own logs creates it (confirmed via `probe1`: omitting/emptying it doesn't create it, only gates the mint-safety check below) |
| 9 | `associated_token_program` | | | `= ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL` |
| 10 | `token_program` | | | No hardcoded `address` in the IDL — generic (legacy SPL Token or Token-2022) |
| 11 | `system_program` | | | `= 11111111111111111111111111111111` |
| 12 | `event_authority` | | | PDA `[b"__event_authority"]` — standard Anchor `emit_cpi!` self-CPI plumbing, confirmed via `probe1` (a nested self-invoke `[2]` immediately follows the `Program data:` log line) |
| 13 | `program` | | | self |

Args: `amount: u64`, `config_id: pubkey`, `tip_bps: u16`, `message: string` (max **255 bytes**, confirmed
via `probe2`/`probe3` — see below), `credited_to: pubkey`.
Returns: `DonationMadeV1Event`.

## Confirmed behavior (via `probe1` against the real dumped `.so`, not inferred)

Test call: `amount=1_000_000`, `tip_bps=500` (5%), fresh `(config_id, mint)` pair, mint has no
mint/freeze authority (WSOL-shaped).

1. `epoch_tracker`, `debouncer`, `debouncer_token_account` are created (`init_if_needed`) if this is
   the first donation for this exact `(config_id, mint)` pair. Fresh `epoch_tracker.current_epoch = 0`.
2. **The full `amount` is transferred** from `from_token_account` to `debouncer_token_account` —
   confirmed by both balances (`from_token_account`: 10,000,000 → 9,000,000; `debouncer_token_account`:
   0 → 1,000,000) and `debouncer.total_amount` ending at `1,000,000`, not `950,000`.
3. **`tip` is *not* deducted from the transfer** — it's computed as `amount * tip_bps / 10_000`
   (`1_000_000 * 500 / 10_000 = 50_000`, matching the observed event field exactly) and only recorded
   in the emitted `DonationMadeV1Event` (`gross_amount=1_000_000, tip=50_000`) for the relayer's later
   distribution accounting (`ShareType::Tip` in `swap_then_distribute_v1`/etc.) — it never moves funds
   at donation time.
4. `debouncer.total_amount` accumulates the **gross** amount (pre-tip), not a tip-excluded net figure.
5. A mint with a live `mint_authority` is rejected with `MintNotSafeForDonation` (error `6031`) **unless
   it's on `mint_whitelist`** — confirmed by `probe1`'s first run (mutable-supply mint → immediate
   rejection) vs. its successful second run (immutable mint, matching WSOL's own shape). The real
   rejection fires from `programs/contracts/src/tools/checks.rs:184` (leaked via the panic log — real
   crate/module structure, not guessed).
6. Event emission uses a genuine Anchor `emit_cpi!` self-CPI (nested nested invoke of
   `RLAYHr9TRFcKB2ubYQhspcnXiaGpaVzNQvHytt47RZu` calling itself) — same mechanism `pump`/`pump_amm`/
   `pump_fees`'s real mainnet binaries use, though naclac's own `emit!` macro abstracts this away
   entirely in every reimplementation elsewhere in this repo (no `event_authority`/`program` accounts
   ever declared in naclac's own instruction structs) and should do the same here.
7. **The mint-safety check is shape-based, not WSOL-specific** — confirmed via `probe2`: the real WSOL
   mint address (`So11111111111111111111111111111111111111112`) passes with an *empty* `mint_whitelist`,
   but so does a completely different, freshly-generated mint address with the same no-authority shape.
   So "no live `mint_authority`" is the actual rule (at least for legacy SPL Token mints — Token-2022
   extension specifics weren't probed, since they're irrelevant to the WSOL-only path below), not a
   hardcoded allowlist entry for WSOL. `WRAPPED_SOL_MINT`/`WRAPPED_SOL_MINT_2022` in the IDL's
   `constants` section are just convenience constants for callers, not evidence of special-casing.
8. **`message` has a real on-chain limit of exactly 255 bytes** — confirmed via `probe2` (128 bytes
   succeeds, 256 fails with `InvalidMessageLength`/6009) and pinned exactly via `probe3`'s binary search
   (255 succeeds, 256 fails). `credited_to` (a plain `pubkey` field) wasn't separately probed since
   there's no plausible on-chain validation for an arbitrary pubkey beyond "is 32 bytes," which the
   instruction's own Borsh deserialization already guarantees.

## Scope decision for this reimplementation

Matches the established pattern from `pump`/`pump_amm` (`bonding-curve-01-overview.md`'s WSOL-only quote
scope decision): `pump_fees`'s `crank_donation_fee_pda` only ever donates WSOL (per
`fees-03-instructions.md`: `donation_fee_pda_ata` is documented as "WSOL ATA owned by donation_fee_pda").
Confirmed via `probe2` that a plain "no live `mint_authority`" check — not a WSOL-specific allowlist —
is what the real program enforces, and that WSOL passes it cleanly. This reimplementation requires
`mint == WSOL_MINT` outright (mirroring `distribute_creator_fees_v2`'s/`transfer_creator_fees_to_pump_v2`'s
own `UnsupportedQuoteMint` scoped-pass pattern) rather than replicating the full real mint-safety check,
since WSOL is the only mint the caller this is being built for ever actually uses, and doing so is
strictly *more* restrictive than the real check (a strict subset of what the real program would accept),
never silently more permissive.

9. **`debouncer.total_amount` accumulates across repeated donations** to the same `(config_id, mint)`
   pair — confirmed via `probe4` (two successive donations of 1,000,000 and 2,000,000 to the same pair
   ended at `total_amount = 3,000,000`, not `2,000,000`). Matches `donate_v1`'s own IDL doc ("accumulates
   donations for a specific epoch").

## No remaining open questions

All items originally deferred here were verified against the real bytecode (`probe2`/`probe3`/`probe4`)
rather than left as assumptions — see points 7, 8, and 9 above.
