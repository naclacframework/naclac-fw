# fees-07: donation-relay + create_donation_fee_pda progress

Tracks the remaining work to complete `pump_fees`'s donation-relay integration
(`create_donation_fee_pda`, `crank_donation_fee_pda`) and the standalone
`donation_relay` reimplementation that unblocks it. Update this file as state
changes — see CLAUDE.md's "Progress Continuity Across Compaction" section.

## Done

- **`examples/donation-relay`**: `donate_pubkey_config_id_with_payer_v1` fully
  implemented and wired into `lib.rs`. Confirmed via probes
  (`reference/donation-relay-probe/src/bin/probe1-4.rs`): full amount
  transferred (tip is bookkeeping-only), mint-safety check is shape-based
  (WSOL passes unconditionally), 255-byte message length limit, `total_amount`
  accumulates across donations. Not yet built/tested by the user in WSL as of
  this writing.
- **`pump_fees::create_donation_fee_pda`**: implemented
  (`programs/pump_fees/src/instructions/create_donation_fee_pda.rs`), not yet
  built/tested. Confirmed facts baked in:
  - `DonationFeePda.creator` = `bonding_curve.creator` directly (NOT
    `sharing_config.admin` — confirmed via `find_creation_tx` reading a real
    mainnet transaction: the `sharing_config` slot held an unrelated wallet
    address and the tx still succeeded, proving that account is unvalidated/
    dead in the real instruction).
  - `DonationFeePda.quote_mint` = hardcoded WSOL (confirmed: 15/15 real
    mainnet `DonationFeePda`s have this, regardless of `bonding_curve.quote_mint`).
  - `config_id` is plain address material, not a signer.
  - Real program's `pool`-validation ("check-1": owner==pump_amm_program +
    address == `[b"pool", 0u16, pool_authority, base_mint, wsol_mint]` where
    `pool_authority = [b"pool-authority", base_mint]` under the pump program)
    is confirmed against the CURRENT deployed `pump_fees.so` bytecode via
    litesvm (`reference/fee-tier-probe/src/bin/probe13.rs`), but appears to
    be a **regression in the real program**: every real `DonationFeePda` is
    for an ungraduated mint (no pool exists), yet the current bytecode
    requires pool to exist — a historical transaction succeeded years ago
    under laxer validation that no longer applies.
  - Real program also has an unresolved second check ("check-2", line 174 in
    the real disassembly) — a content-independent second address comparison
    on `pool`'s own key that ~12 candidate derivations couldn't match, even
    after getting a working Ghidra decompiler set up (WSL: `~/tools/ghidra_12.1.2_PUBLIC`,
    built with a full non-headless `openjdk-21-jdk`, project at
    `~/ghidra/projects/pump_fees`). Gave up pinning this down exactly.
  - **Decision made with user**: don't replicate check-1 unconditionally
    (would make the instruction non-functional for its only real use case,
    ungraduated mints) and don't guess at check-2. Instead: gate pool
    validation on `bonding_curve.complete` (only required when graduated),
    and replace check-2 with an independently-justified check of our own —
    `pool.quote_mint == WSOL_MINT` (protects our own hardcoded WSOL
    assumption on `DonationFeePda.quote_mint`).
- **New naclac components added**: `components/pool.rs` (currently a partial
  mirror — see "In progress" below, this needs finishing),
  `components/bonding_curve.rs` extended with a `complete: u8` field.
  `constants.rs` gained `POOL_AUTHORITY_SEED`, `POOL_SEED`.

## Important correction — read before touching component layouts

Mid-session, a false "critical bug" was raised about
`pump_fees::components::pump_global::Global` supposedly reading
`admin_set_creator_authority` from the wrong byte offset. **This was wrong.**
The mistake was comparing against the *real mainnet* `pump.json` IDL's
`Global` struct (25 fields) instead of the correct reference: **our own**
already-implemented `examples/pump-fun-program/pump-bonding-curve`'s own
`Global` component
(`pump-bonding-curve/programs/pump/src/components/global.rs`), which is a
deliberately scoped 4-field reimplementation
(`initialized, authority, admin_set_creator_authority, bump`). `pump_fees`'s
mirror already matches *that* — its true reference — exactly. No bug exists.

**The rule going forward**: any `pump_fees` component that mirrors a
foreign-program account (`BondingCurve`, `Global`, `Pool`, `SharingConfig`)
must be checked against **our own** `pump-bonding-curve`/`pump-amm`
reimplementation's actual component definitions — never against the real
mainnet Anchor IDL. The real mainnet IDL is only useful for understanding
real business *logic/behavior* (which checks exist, what they validate) via
the litesvm probes against dumped real `.so` files — not for byte-layout
purposes, since our own reimplementations are free to (and often do) use
different, minimal field sets and different field ordering than the real
programs.

## Decision: full `pump-amm` `create_pool` + `pump-bonding-curve` `migrate` (Option A)

`examples/pump-fun-program/pump-amm` has **no components implemented at all**
(`programs/pump_amm/src/components/mod.rs` is empty, and `amm-01-overview.md`
explicitly scoped pool-related instructions **out** — only
`transfer_creator_fees_to_pump(_v2)` were ever planned). `pump-bonding-curve`
has no `migrate` instruction either (its scoped pass covers
`create`/`distribute_creator_fees`/`set_params` only). So `pump_fees`'s
`pool`/`pool_authority` handling in `create_donation_fee_pda` currently
references a PDA scheme and account shape that exist only on real mainnet,
not anywhere in our own reimplementation.

**User's explicit decision: implement the real, general `create_pool` in
`pump-amm` (Option A — not a scoped-down migrate-only version), plus
`migrate` in `pump-bonding-curve` that CPIs into it**, even though this is
substantially bigger than a minimal slice. Rationale given: scoping it down
now just means coming back to finish it later anyway.

### Empirically confirmed (real bytecode, freshly dumped from mainnet — see
below on why the fresh dump mattered)

- **`create_pool`'s LP bootstrap math**: `lp_minted = floor(sqrt(base_amount_in
  * quote_amount_in)) - 100`, **all** of it credited to the depositor (no
  separate burn/lock account — total LP supply exactly equals the depositor's
  balance). Confirmed via `reference/fee-tier-probe/src/bin/probe14.rs`
  (1e9/2e9 inputs → minted 1,414,213,462 = floor(sqrt(2e18)) - 100 exactly).
  Not yet re-tested with a second, differently-shaped ratio to fully rule out
  coincidence — worth doing before finalizing the formula in code.
- **No fee taken on the initial deposit** — full `base_amount_in`/
  `quote_amount_in` land untouched in `pool_base_token_account`/
  `pool_quote_token_account`.
- **LP mint is real Token-2022** (hardcoded `token_2022_program` account in
  the real IX, unlike `base_token_program`/`quote_token_program` which are
  generic/independent — base and quote mints can each independently be
  classic SPL Token or Token-2022; only the LP mint is fixed to Token-2022).
  Our reimplementation should accept `Interface<TokenInterface>` for
  base/quote token programs (matching the pattern already used in
  `pump_fees::claim_social_fee_pda_v2`), not hardcode classic Token.
- **Real `Pool` struct is 13 fields, 261 bytes total** (discriminator +
  `pool_bump(u8) + index(u16) + creator/base_mint/quote_mint/lp_mint/
  pool_base_token_account/pool_quote_token_account/coin_creator(pubkey×7) +
  lp_supply(u64) + is_mayhem_mode(bool) + is_cashback_coin(bool) +
  virtual_quote_reserves(i128)`) — confirmed via a **freshly re-dumped**
  `pump_amm.so` (see below). `virtual_quote_reserves` needs representing as
  `[u8; 16]` in our own zero-copy `Pool` component (`#[component]` rejects
  >8-byte-aligned fields like `i128` directly — same reason
  `donation_relay::EpochTracker.current_epoch` is `u64` not `u128`).
- `GlobalConfig` must exist (`disable_flags` bit 0 = disable create_pool;
  must be 0/unset) — real seeds `[b"global_config"]` under `pump_amm`.

### Mainnet-dump refresh — do this whenever something feels stale

The user was (rightly) suspicious that the cloned `reference/pump-rust-client/
artifacts/*.so` files and `pump-public-docs/idl/*.json` might not reflect the
currently-deployed programs. Confirmed real drift: **freshly dumped
`pump_amm.so` produces a 261-byte `Pool` (13 fields, includes
`virtual_quote_reserves`), while the old cloned copy produced 245 bytes (12
fields, no `virtual_quote_reserves`)** — the real program was upgraded to add
that field at some point after the clone was made. `pump_fees.so` also
differs in size between old/new dumps (868,144 vs 948,944 bytes — genuinely
different bytecode), though re-running `probe13` against the fresh copy
showed `create_donation_fee_pda`'s check-1/check-2 behavior unchanged.

**How to re-dump fresh** (WSL, `solana` CLI already installed/confirmed):
```
cd examples/pump-fun-program/reference/pump-rust-client/artifacts
solana program dump pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ pump_fees.so --url mainnet-beta
solana program dump 6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P pump.so --url mainnet-beta
solana program dump pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA pump_amm.so --url mainnet-beta
```
Note: dumped files may be much larger than the actual ELF content (the
upgradeable-loader's `ProgramData` account is dumped at its full allocated
size, including unused upgrade headroom) — this is normal and doesn't affect
litesvm/objdump/Ghidra parsing (they read the ELF header's own declared
sizes). For a fresh IDL, the user fetches manually via a block explorer (not
yet automated here).

### Real `create_pool` full spec (from fresh `pump_amm.json`/probe14)

Discriminator: `[233, 146, 209, 142, 207, 104, 64, 188]`.
Args: `index: u16, base_amount_in: u64, quote_amount_in: u64, coin_creator: pubkey, is_mayhem_mode: bool, is_cashback_coin: OptionBool` (`OptionBool` is a 1-byte newtype-style wrapper around `bool` per the IDL's `{"kind":"struct","fields":["bool"]}` — not an `Option<bool>` with a null tag).

Accounts (real IDL order): `pool` (PDA `[b"pool", index, creator, base_mint, quote_mint]`, init), `global_config`, `creator` (signer, real wallet or a CPI-signed PDA), `base_mint`, `quote_mint`, `lp_mint` (PDA `[b"pool_lp_mint", pool]`, Token-2022, init), `user_base_token_account`, `user_quote_token_account`, `user_pool_token_account` (ATA of creator+lp_mint under Token-2022), `pool_base_token_account` (ATA of pool+base_mint), `pool_quote_token_account` (ATA of pool+quote_mint), `system_program`, `token_2022_program` (hardcoded), `base_token_program`, `quote_token_program`, `associated_token_program`, `event_authority`, `program`.

### `migrate` (pump-bonding-curve side) — real spec already captured earlier this session

Seeds: `pool_authority = [b"pool-authority", mint]` under `pump` (bonding-curve) program; canonical migrated pool derived with `index=0`, `creator=pool_authority` (CPI-signed via `invoke_signed`), `quote_mint=WSOL`. `pool_authority` is a PDA, not a wallet — `migrate` must CPI into `create_pool` with `invoke_signed` using `pool_authority`'s own seeds to satisfy `creator`'s `signer: true` requirement. `base_amount_in`/`quote_amount_in` should be the bonding curve's own `real_token_reserves`/`real_quote_reserves` at graduation time. Full real account list for `migrate` was read earlier (see this file's own git history / conversation) — re-read `pump.json`'s `migrate` instruction directly if needed rather than trust a paraphrase here.

### Scope expanded again: full `buy`/`sell` (both v1 and v2), not just bonding-curve math

`migrate` needs `bonding_curve.complete` to become `true`, which only happens
through real trading (`buy`/`sell`). Our `pump-bonding-curve` reimplementation
has no `buy`/`sell` at all yet. User's explicit decision (asked directly,
after flagging that this is a much bigger scope than plain constant-product
math): implement the **full real thing**, including:
- Classic `buy` (discriminator `[102,6,61,18,1,218,235,234]`) — CPIs
  `fee_config` (PDA under `pump_fees`, seeds `[b"fee_config", PUMP_PROGRAM_ID]`),
  touches `global_volume_accumulator`/`user_volume_accumulator`,
  `creator_vault` (`[b"creator-vault", bonding_curve.creator]`).
- Newer `buy_exact_quote_in_v2` (discriminator `[194,171,28,70,104,77,91,47]`)
  — generic quote mint (not just WSOL), adds `buyback_fee_recipient`/
  `associated_quote_buyback_fee_recipient`, still reads `fee_config`.
- The `sell` counterparts (not yet read in this session — same real-IDL-first
  approach needed before writing anything).

This is a large addition on top of an already large session (this file's own
scope has grown: `create_donation_fee_pda` → needs real `Pool` → needs full
`create_pool` → needs `migrate` → needs real `buy`/`sell` to ever produce a
graduated bonding curve). Read the real `sell`/`buy_exact_quote_in_v2` IDL
entries fully before writing any code, and probe anything not directly
observable from the IDL alone (fee math formulas, exact CPI account
ordering, whatever `fee_config`'s own real layout turns out to be) rather
than assume — same methodology as everywhere else in this project.

### `buy`/`sell` scope decision: one canonical variant each, not all real variants

Real `pump` has grown multiple buy/sell entry points: classic `buy`,
`buy_exact_quote_in_v2` (generic quote mint), `buy_exact_sol_in` (SOL-specific,
own documented formula), and presumably `sell`/`sell_v2`/similar. **User's
decision: implement only classic `buy` + classic `sell`** (the originals,
simplest account lists, real formula documented) — skip the newer
exact-in/generic-quote/buyback-fee variants. This is enough for real trading
to occur and `bonding_curve.complete` to flip true, which is all `migrate`
needs.

**Real formula, straight from `buy_exact_sol_in`'s own IDL docstring** (no
probing needed for this part — it's documented, not inferred):
```
net_sol = floor(spendable_sol_in * 10_000 / (10_000 + total_fee_bps))
fees = ceil(net_sol * protocol_fee_bps / 10_000) + ceil(net_sol * creator_fee_bps / 10_000)
   (creator_fee_bps = 0 if bonding_curve has no creator)
if net_sol + fees > spendable_sol_in: net_sol -= (net_sol + fees - spendable_sol_in)
tokens_out = floor((net_sol - 1) * virtual_token_reserves / (virtual_sol_reserves + net_sol - 1))

Reverse (tokens -> SOL), relevant for sell:
net_sol = ceil(tokens * virtual_sol_reserves / (virtual_token_reserves - tokens)) + 1
spendable_sol_in = ceil(net_sol * (10_000 + total_fee_bps) / 10_000)
```
Classic constant-product swap against **virtual** reserves; fee is taken
from the SOL side before the swap math. `total_fee_bps` comes from
`pump_fees::get_fees` (already implemented/shipped) via CPI — this doesn't
need new fee-calculation logic, just wiring the CPI call.

**Classic `buy`** — discriminator `[102,6,61,18,1,218,235,234]`, args
`amount: u64, max_sol_cost: u64, track_volume: OptionBool`. Accounts:
`global, fee_recipient, mint, bonding_curve, associated_bonding_curve,
associated_user, user(signer), system_program, token_program, creator_vault,
event_authority, program, global_volume_accumulator,
user_volume_accumulator, fee_config, fee_program`.

**Classic `sell`** — discriminator `[51,230,133,164,1,127,131,173]`, args
`amount: u64, min_sol_output: u64`. Simpler account list (no volume
accumulators): `global, fee_recipient, mint, bonding_curve,
associated_bonding_curve, associated_user, user(signer), system_program,
creator_vault, token_program, event_authority, program, fee_config,
fee_program`. Docstring notes a cashback-coin `remaining_accounts` special
case — out of scope (cashback mechanics not covered by this project).

Not yet probed/verified: the exact graduation threshold check (when does
`buy` flip `bonding_curve.complete` to `true`? — likely when
`real_token_reserves` drops to/below some threshold, or `real_sol_reserves`
crosses a target, per `global`'s stored config, but not yet confirmed against
real bytecode) and whether `fee_recipient`'s address is validated against
`global.fee_recipient` (IDL doesn't show a runtime constraint annotation for
this — would need a probe or careful reading of real logs to confirm rather
than assume).

### `buy`/`sell` account-list investigation (real transactions, not just IDL)

Cross-referencing real mainnet `buy` transactions
(`reference/donation-fee-pda-probe/src/bin/find_buy_tx.rs`,
`cross_reference_buy_tx.rs`, `sample_buyback_rotation.rs`,
`check_known_mints_flags.rs`) found real drift beyond the documented 16-account
IDL list:

- **Real `buy` transactions have 23 accounts, not 16.** 15 of the documented
  16 were confirmed by direct computation match (all except `fee_recipient`,
  which didn't match `global`'s *current* stored value — most likely rotated
  since; not a derivation-formula problem). The extra 7 accounts turned out
  to belong to two *separate* undocumented mechanics:
  - **Buyback fee recipient** (1 of the 7): a `remaining_accounts` entry that
    must be one of `Global.buyback_fee_recipients[8]` (confirmed: real tx
    used array index 2). The selection algorithm across the 8 whitelisted
    entries could **not** be determined empirically — ruled out slot-based
    (same slot produced different indices for different mints), mint-hash-based
    (same mint produced different indices at different slots), and a stored
    counter in `bonding_curve` (fetched real account, the 36 candidate bytes
    were all zero). Likely per-transaction entropy (recent blockhash/timestamp)
    that would need actual decompilation to pin down — same wall as
    `pump_fees`'s unresolved check-2 earlier in this doc.
  - **Mayhem mode** (the other 6): the specific real transaction sampled
    turned out to be for a mayhem-mode coin (`bonding_curve.is_mayhem_mode =
    1`) — see below, this is now understood and deliberately deferred, not
    a gap.
  - Sampled 8 more real mints directly (`check_known_mints_flags.rs`): **all
    were mayhem-mode**, suggesting mayhem mode may now be close to universal
    in current real trading activity, not a rare edge case. A blind rescan
    for a plain (non-mayhem) `buy` transaction (`find_plain_buy_tx.rs`) was
    abandoned as too slow against the public RPC (10+ min, no completed
    sample) — not worth pursuing further given the finding below.
- `buy`'s real instruction data is **28 bytes**, not the 25 our first
  attempt used (disc 8 + amount 8 + max_sol_cost 8 + track_volume 1) — 3
  extra trailing bytes of unidentified purpose (varies between real samples,
  so not a fixed flag). Padded with zeros in the probe to match length; real
  meaning not identified, not blocking (our own `buy` won't need to match
  real wire format byte-for-byte).
- `token_program` in `buy` is **generic**, not hardcoded — one real sample
  used Token-2022 for a Token-2022-mint coin. Same "accept
  `Interface<TokenInterface>`" pattern used elsewhere in this codebase.
- `bonding_curve.quote_mint = Pubkey::default()` (all-zero) is what real
  ungraduated, native-SOL bonding curves actually store — not the literal
  WSOL mint address. Confirmed both by a probe (`UnsupportedQuoteMint` when
  using the literal WSOL address) and by a real fetched account.
- Real `UserVolumeAccumulator` needs **137 bytes total, not 106** — the
  documented IDL fields only summed to 98 (+8 disc = 106); a 31-byte gap,
  confirmed via `ConstraintSpace` (`Left=137, Right=106`) when using only the
  documented fields. Padded with zeros; real content not identified.

### Mayhem mode — investigated, deliberately deferred to a future pump-agents program

Researched (public docs + real IDL, not guessed) because the buyback-recipient
investigation above led directly into it. **What it is:** pump.fun's own
autonomous AI trading agent that buys/sells a newly-launched coin for its
first 24 hours (random-walk order flow) to jump-start price discovery. Can
only be enabled at coin *creation*, never toggled after. Mints an *additional*
1,000,000,000 tokens for the agent's own trading (on top of the creator's
normal 1B), burning whatever's unsold at the end. Uses isolated accounting —
separate `reservedFeeRecipient(s)` (not the normal `feeRecipient`) and
Token-2022 (not classic SPL Token) for the agent's own vaults.

**It is a genuinely separate, external program** — `MAyhSmzXzV1pTf7LsNkrNwkWKTo4ougAJ1PPg47MD4e`
(confirmed directly from `pump.json`, not guessed) — not an internal `pump`
feature. `pump` itself only exposes two mayhem-specific instructions,
`set_mayhem_virtual_params` (lets the mayhem program push updated virtual
reserves into the bonding curve) and `toggle_mayhem_mode` (admin kill-switch,
matches `Global.mayhem_mode_enabled`); everything else (the agent's actual
trading logic, its own vault/state PDAs — `global-params`, `mayhem-state`,
`sol-vault`, token-vault) lives entirely in that separate program.

**Decision (user, 2026-08-04): defer mayhem mode entirely** to whenever a
future "pump agents" example program gets built — build the agent program
and its bonding-curve-side instructions (`set_mayhem_virtual_params`,
`toggle_mayhem_mode`) together at that time, not now. Rationale: it's
opt-in-only at coin creation, doesn't change core `buy`/`sell` swap math at
all, and only makes sense in the context of the agent product existing.
**This also resolves the "6 unidentified extra accounts" and buyback-rotation
threads above** — those were mayhem-mode-specific remaining accounts on the
one real sample investigated, not a general property of `buy`. A plain
(non-mayhem) real `buy` should need only the documented 16 accounts + the 1
buyback-recipient remaining account.

### Still open

- Does our own `pump-bonding-curve` reimplementation have any way to reach
  `complete = true` today? Its current scoped instruction set
  (`create`/`distribute_creator_fees`/`set_params`) doesn't include
  `buy`/`sell`. **Decision (user): implement real classic `buy` + `sell`**
  (not v2 variants, not mayhem mode) using the documented, IDL-verified swap
  formula (see below) — this is what `migrate` will use as its trigger.
- **Real, documented swap formula** (from `buy_exact_sol_in`'s own IDL
  docstring — not inferred): `net_sol = floor(spendable_sol_in * 10_000 /
  (10_000 + total_fee_bps))`; `fees = ceil(net_sol * protocol_fee_bps /
  10_000) + ceil(net_sol * creator_fee_bps / 10_000)`; `tokens_out =
  floor((net_sol - 1) * virtual_token_reserves / (virtual_sol_reserves +
  net_sol - 1))`. `total_fee_bps` comes from `pump_fees::get_fees` (already
  shipped) via CPI. The exact **graduation threshold** (when `buy` flips
  `bonding_curve.complete`) is still unverified — `probe15` never got far
  enough to observe it (blocked on the buyback-recipient/mayhem-mode
  investigation above). Next step once `buy` is written: re-run `probe15`
  (now unblocked — use classic buy path, skip mayhem accounts, pick any
  valid buyback-recipient array entry, all 8 set to the same test pubkey to
  dodge the unresolved selection algorithm) to observe the real threshold
  condition directly, rather than assume "real_token_reserves reaches 0".
- ~~**Buyback fee recipient selection algorithm**~~ — **done** (confirmed
  2026-08-11, this note was stale): `set_buyback_fee_recipients.rs` lets
  `global.authority` populate an 8-entry `buyback_fee_recipients` whitelist
  against real `pump_fees::BuybackVault` PDAs (seeds+owner validated per
  entry), and `buy.rs`/`sell.rs` accept a caller-supplied `buyback_index`
  gated by `require!(global.buyback_fee_recipients.contains(&buyback_fee_recipient.address()), ...)`
  — exactly the decision recorded below (stateless caller-chosen index,
  whitelist membership as the real security boundary). Tested via
  `set_buyback_fee_recipients_updates_global`/`..._rejects_non_authority_signer`
  in `pump_test.rs`.
- ~~`Pool`'s LP-math formula confirmed with only one input ratio~~ — **done**,
  see "LP-bootstrap math re-verified on a second data point (2026-08-08)" below.
- ~~`crank_donation_fee_pda`~~ — **done**, see below.
- ~~Full field-by-field expansion of `BondingCurve`/`Global`/`Pool` in
  `pump_fees`~~ — **done** (2026-08-12): diffed every cross-program mirror in
  `pump_fees/src/components/` against its real owning struct. `Global` was
  missing a trailing `bump: u8` field present on `pump-bonding-curve`'s own
  real `Global` — added. `BondingCurve` and `Pool` were already byte-for-byte
  identical (including `BondingCurve`'s deliberate `_reserved_trailing: [u8;
  36]` padding blob, which is cosmetic-only, not a functional gap — naming
  those bytes individually was never actually required for correctness).

## Session update (2026-08-05): `buy`/`sell` implementation + real-bytecode corrections

### Done (implemented; findings below were fixed up in later sessions — see "Still wrong" list, now resolved)

- `pump-bonding-curve::Global` component (`components/global.rs`) expanded to
  the full real 24-field layout (real declaration order, from
  `bonding-curve-02-accounts-and-state.md`), plus a trailing `bump: u8` that
  isn't part of the real struct.
- `pump-bonding-curve::GlobalVolumeAccumulator`/`UserVolumeAccumulator`
  (new components) — real fields confirmed against
  `pump-public-docs/idl/pump.json`'s `types[]` (not guessed): first attempt
  at these used invented 3-field placeholders, which was wrong and got
  corrected once real IDL fields were checked. Current struct fields match
  the real ones; **known-incomplete** — see "Still wrong" below re: real
  on-chain sizes.
- `create.rs` extended: mints `global.token_total_supply` into a newly
  `init`'d `associated_bonding_curve`, and initializes `bonding_curve`'s
  reserve fields from `global`'s `initial_virtual_token_reserves`/
  `initial_virtual_sol_reserves`/`initial_real_token_reserves`/
  `token_total_supply`. **Mint authority: originally left with `user`
  permanently (a real divergence from `pump`'s `mint_authority` PDA — flagged
  and fixed 2026-08-06): `create.rs` now uses a real `mint_authority` PDA
  (`[b"mint-authority"]`, matching `pump` exactly), signed via
  `ctx.bumps.mint_authority` for the `mint_to` CPI, matching the real
  program's fixed-supply guarantee (no wallet can mint more after `create`).**
- `set_params.rs` extended to write ALL 11 real args (previously only wrote
  `admin_set_creator_authority`), plus two args NOT part of real
  `set_params` (`fee_recipient: Address`, `buyback_fee_recipients: [Address;
  8]`) — folded in as this pass's single admin entrypoint for values
  `buy`/`sell` need, since the real separate instructions that set those
  (`update_fee_recipient`, `add_buyback_fee_recipient`) are out of scope.
  **This `buyback_fee_recipients` design is now known to be WRONG — see
  below.**
- `buy.rs`/`sell.rs` (new instructions) — classic buy/sell, real documented
  swap formula, CPI into `pump_fees::get_fees` + manual return-data read
  (`systems/fee_cpi.rs`, `systems/swap_math.rs`). The wrong assumptions
  flagged below (see "Still wrong") were all fixed in later sessions —
  `pump-bonding-curve`/`pump-fees` now build and pass `naclac check` cleanly.
  Not yet exercised by an end-to-end litesvm test against our own compiled
  program (only the isolated formulas/checks were probed against real
  `pump.so`).

### Real findings this session (verified, not guessed)

Confirmed via a combination of: fresh `pump.so` dump (hash-matched, NOT
stale), real mainnet `buy` transaction inspection
(`reference/donation-fee-pda-probe/src/bin/inspect_buy_tx.rs`,
`identify_buy_accounts.rs`, `check_one_account.rs`), and — decisively — the
real client SDK source (`reference/pump-rust-client/src/sdk/pump_legacy.rs`,
`src/pda.rs`, `src/math/fees.rs`), which should have been checked FIRST
before any RPC probing:

1. **`Global.buyback_fee_recipients[8]` are NOT admin-set bare wallets.**
   They are the addresses of `pump_fees`'s own `BuybackVault` PDAs, seeds
   `[b"buyback-vault", index]` (index 0..7) under `pump_fees`'s program ID.
   Verified exhaustively: all 8 real `global.buyback_fee_recipients` entries
   exactly equal `find_program_address([b"buyback-vault", [i]],
   pump_fees_program)` for i=0..7
   (`reference/donation-fee-pda-probe/src/bin/verify_buyback_seed.rs`).
   `BuybackVault`'s real size (208 bytes: `authority(32) +
   total_claimed(8)*3 + last_claimed(8) + claim_rate_limit(8) +
   _reserved(128)` + 8-byte disc) and real discriminator
   (`[153,166,71,144,179,189,137,251]`) both match our own already-shipped
   `pump_fees::BuybackVault` component exactly.
   **Implication: our `Global.buyback_fee_recipients` design (admin-settable
   array via `set_params`) is wrong** — real `pump` doesn't store admin-set
   wallets there, it stores/derives real `pump_fees::BuybackVault` PDAs.
   **Resolved 2026-08-05** — see "`buyback_fee_recipient`'s real whitelist
   check + missing setter RESOLVED" below: `buy.rs`/`sell.rs` now validate
   `buyback_fee_recipient` both structurally (real `BuybackVault` PDA, via
   declarative seeds/owner) AND via `Global.buyback_fee_recipients`
   membership, with a new dedicated `set_buyback_fee_recipients` instruction
   (clearly flagged as our own, non-real addition) as the setter.
2. **Classic `buy`/`sell` need a `bonding_curve_v2` account we were
   completely missing.** Confirmed straight from the real client SDK:
   `buy_instruction` appends, after the 16 documented accounts,
   `bonding_curve_v2` (readonly PDA, seeds `[b"bonding-curve-v2", mint]`
   under `pump`) THEN `buyback_fee_recipient` (writable). `sell_instruction`
   appends (conditionally) `user_volume_accumulator` if `is_cashback_coin`,
   then always `bonding_curve_v2` (readonly), then `buyback_fee_recipient`.
   This is almost certainly why every earlier probe attempt hit
   `BuybackFeeRecipientMissing` regardless of which vault/address was
   passed — the real handler was reading the passed buyback account from the
   wrong `remaining_accounts` slot since we never passed
   `bonding_curve_v2` at all. **Added** — `buy.rs`/`sell.rs` both include an
   unused `bonding_curve_v2: UncheckedAccount` field (no seeds constraint, real
   account-list shape parity only; this reimplementation has no v2
   bonding-curve concept of its own).
3. **Documented 16-account order for `buy` (and 14 for `sell`) was actually
   right all along** — `global, fee_recipient, mint, bonding_curve,
   associated_bonding_curve, associated_user, user, system_program,
   token_program, creator_vault, event_authority, program,
   global_volume_accumulator, user_volume_accumulator, fee_config,
   fee_program` for buy (minus the volume accumulators for sell). A mayhem-
   mode real transaction's scrambled `account_index` values earlier made
   this look wrong; it wasn't — confirmed directly from `pump_legacy.rs`.
4. **`BondingCurve` real size is 151 bytes**, not the 115 our component
   currently produces (10 named fields = 107 + 8 disc = 115). 36-byte
   undocumented trailing gap, matching `dump_bonding_curve.rs`'s
   earlier-confirmed finding (all-zero bytes, meaning unidentified). **Our
   `pump-bonding-curve::BondingCurve` component doesn't have this padding
   yet** — not urgent (nothing in our own instruction set reads those
   bytes) but should be added for the "make it look like the real program"
   completeness goal.
5. **`GlobalVolumeAccumulator` real size is 600 bytes**, not 536/544 like
   the documented IDL fields alone give (`start_time/end_time/
   seconds_in_a_day/mint/total_token_supply[30]/sol_volumes[30]` sums to
   536 + 8 disc = 544). ~56-byte undocumented gap — a NEW finding this
   session (previously assumed no gap existed for this account, since
   `probe15` never got a working `buy` far enough to observe it either).
   **Our `GlobalVolumeAccumulator` component doesn't have this padding
   yet.**
6. **`Global` real size is exactly 1045 bytes** — matches our 24-field
   component exactly, no gaps. Already correct.
7. **`UserVolumeAccumulator` real size is 137 bytes** — matches our
   component (98 named-field bytes + 31-byte confirmed reserved tail + 8
   disc). Already correct.
8. **Real `pump_fees::FeeConfig` is genuine Borsh** (`bump: u8, admin:
   pubkey, flat_fees: Fees, fee_tiers: Vec<FeeTier>, stable_fee_tiers:
   Vec<FeeTier>`, `FeeTier { market_cap_lamports_threshold: u128, fees:
   Fees }`), confirmed identically in both `pump.json` (pump's own CPI-
   target mirror) and `pump_fees.json`, and the real client SDK's
   `calculate_pump_fee_tier`/`calculate_amm_fee_tier`
   (`reference/pump-rust-client/src/math/fees.rs`) index `tiers[0]`
   completely unchecked — an empty `fee_tiers` vec would panic there. This
   does NOT affect our own already-shipped `pump_fees::FeeConfig` (a
   deliberate fixed-size `[FeeTier; 50]` zero-copy simplification, needed
   since naclac's zero-copy components can't hold `u128`/`Vec` — already an
   accepted, pre-existing design choice, not a new bug) — it only matters
   for building correct litesvm fixtures when probing the REAL bytecode.

### "Still wrong" list from this session — all since resolved

Every item below was resolved in later sessions; kept only as a historical
record of what was found wrong and fixed, not as an open list:

- `Global.buyback_fee_recipients`/`bonding_curve_v2` — **resolved**, see
  findings #1/#2 above (now marked resolved) and the dedicated
  "`buyback_fee_recipient`'s real whitelist check + missing setter RESOLVED"
  section below.
- `track_volume`/volume-accumulator logic referencing invented field names —
  **resolved**: `buy.rs`/`sell.rs` now use the real, confirmed cashback
  mechanism (`is_cashback_coin` → `user_volume_accumulator.cashback_earned`
  + lamport transfer), `track_volume` itself is accepted for call-shape
  parity only (`let _ = args.track_volume;`) since cashback bookkeeping is
  confirmed to be the only volume-tracking effect a real classic trade has.
- Graduation threshold — **resolved**, see `probe18` below: `complete = true`
  iff a buy brings `real_token_reserves` to exactly 0; over-budget buys are
  rejected outright (`NotEnoughTokensToBuy`), never capped. `buy.rs`'s
  shipped graduation logic matches this exactly.

### `probe16` (volume-accumulator investigation) — resolved

`reference/fee-tier-probe/src/bin/probe16.rs`: 3 sequential real `buy` calls
(litesvm, real `pump.so` + `pump_fees.so`) with `track_volume=true`, jumping
`Clock` forward between them, snapshotting both accumulator accounts'
real fields before/after each to observe the real update algorithm.
Iteration history this session (each fixed before the next surfaced):
- `BuybackFeeRecipientMissing` regardless of which of the 8 vault indices
  was passed, even with correct `BuybackVault`-shaped backing data
  (`probe17.rs`, brute-forced all 8 indices, all failed identically) — root
  cause found via finding #2 (missing `bonding_curve_v2` account), fixed.
- After adding `bonding_curve_v2`: `InvalidAccountData` from `pump_fees`'s
  `get_fees` CPI, root-caused to our synthetic `fee_config` fixture being
  ~73 bytes (empty `fee_tiers`/`stable_fee_tiers` Vecs) — fixed per finding
  #8 (real Borsh, ≥1 tier entry per vec to avoid the real code's unchecked
  `tiers[0]` index).
- After the `fee_config` fixture fix, `probe16` ran successfully — see "Real
  findings, `probe19`" below (and the cashback-mechanism section further
  down) for the confirmed volume/cashback update algorithm, now implemented
  in `buy.rs`/`sell.rs`.

Related new probe files this session (`reference/donation-fee-pda-probe/`):
`inspect_buy_tx.rs` (per-account owner/size/discriminator dump for a real
buy tx), `identify_buy_accounts.rs` (same but identifies every account by
evidence — vanity mint suffix, known program IDs, our own discriminators,
SPL Mint/TokenAccount shape — instead of assumed position),
`check_one_account.rs` (single-account lookup, no scanning),
`verify_buyback_seed.rs` (brute-force seed-formula verification against a
known real address). `reference/fee-tier-probe/src/bin/probe17.rs` (brute-
force all 8 buyback indices, superseded by the `bonding_curve_v2` fix).

### `set_params`'s real `fee_recipients[8]` RESOLVED (2026-08-05, `probe21`)

Initially guessed by array-size elimination (`SetParamsEvent.fee_recipients`
is `[pubkey; 8]`, and `Global.buyback_fee_recipients` was the only 8-sized
array on `Global` — "almost certainly" that, per the reasoning at the time).
User correctly rejected this as a guess and demanded empirical proof.
`reference/fee-tier-probe/src/bin/probe21.rs` settled it directly: real
`set_params` actually requires **8 additional named accounts** beyond the
11 documented args — a real, currently-deployed requirement not shown in
the args list at all (found via `NotEnoughRemainingAccounts`, `Left: 0
Right: 8`, then `ConstraintRentExempt` on `fee_recipients[0]` once 8 accounts
were supplied — confirming both the count AND the real account name,
`fee_recipients`). Planted 3 distinct marker pubkeys in `Global`'s 3
fee-recipient-shaped arrays (`fee_recipients[7]`, `reserved_fee_recipients[7]`,
`buyback_fee_recipients[8]`) plus a 4th distinct set as the 8 passed
accounts — **the emitted event's `fee_recipients[8]` field is exactly and
only the 8 passed-in accounts**; none of the 3 pre-existing `Global` arrays
appear in it at all. Also confirmed `Global.buyback_fee_recipients` is
**unchanged** after the call — real `set_params` doesn't persist these 8
accounts in `buyback_fee_recipients`.

**Fully resolved with a second, offset-corrected probe run**: an initial
attempt to check whether these 8 accounts land in `Global.fee_recipient`/
`fee_recipients[7]` used a wrong byte offset (forgot to skip the 32-byte
`authority` field first) and produced a false negative. Corrected and
re-run: real `set_params` writes `remaining_accounts[0]` into
`Global.fee_recipient` and `remaining_accounts[1..8]` into
`Global.fee_recipients[7]` — confirmed exactly, byte-for-byte, at both
fields' real offsets. This fully explains `SetParamsEvent.fee_recipients[8]`
too — it's just those same 8 accounts echoed into the log. No separate
"update_fee_recipient" instruction exists or is needed — `set_params` itself
is the real, complete setter for both `fee_recipient` and `fee_recipients`.
Our own `set_params` should do exactly this (write remaining_accounts[0] to
`fee_recipient`, remaining_accounts[1..8] to `fee_recipients`, with a real
rent-exemption check on each), not fold `fee_recipient` in as a named arg
divergence. **Implemented and fixed in `set_params.rs`.**

### `buy`/`sell`'s `fee_recipient` check RESOLVED (2026-08-05, `probe22`) — pool membership, not single-field equality

Real client SDK (`reference/pump-rust-client/src/sdk/mod.rs`,
`fee_recipient_from_pump_global`) randomly picks a `fee_recipient` from a
pool: `{global.fee_recipient} ∪ {global.fee_recipients[7]}` (nonzero
entries, deduped) — a separate `reserved_fee_recipient`/
`reserved_fee_recipients[7]` pool exists for mayhem coins specifically (out
of scope, mayhem deferred). `probe19` Case B's earlier mismatch test used
an all-zero pool, so it couldn't distinguish "strict equality to
`fee_recipient`" from "pool membership" — both reject a value absent from
both. `reference/fee-tier-probe/src/bin/probe22.rs` settled it directly:
passed `fee_recipients[3]` (a pool entry, deliberately NOT the primary
`fee_recipient`) as the `fee_recipient` account — **real `buy` accepted
it**. Confirms genuine pool-membership, not single-field equality. Our own
`buy.rs`/`sell.rs` (currently `#[account(address = global.fee_recipient)]`,
too narrow) need updating to check membership against
`{global.fee_recipient} ∪ {global.fee_recipients[7]}` instead — this can't
be a declarative `#[account(address = ...)]` constraint (no OR support), so
`fee_recipient` becomes a plain `UncheckedAccount` with a manual `require!` in
the handler body, same pattern as `distribute_creator_fees`'s shareholder
check. **Implemented.**

### `buyback_fee_recipient`'s real whitelist check + missing setter RESOLVED (2026-08-05, `probe23`–`probe27`, `check_global_authority`)

Re-testing the original `BuybackFeeRecipientMissing` mismatch scenario after
the `bonding_curve_v2` fix (never actually re-verified until now) revealed a
second real check: `probe23` passed a structurally-valid `BuybackVault` PDA
(real seeds, real owner, real discriminator) that was deliberately absent
from `Global.buyback_fee_recipients` — real `buy` rejected it with a
**different, more specific error**, `BuybackFeeRecipientNotAuthorized`
(6057). Confirms the real check is (a) valid `BuybackVault` PDA AND (b)
membership in `Global.buyback_fee_recipients` — our shipped code only ever
implemented (a).

Finding the real setter for `Global.buyback_fee_recipients` turned into an
exhaustive search: every one of the 10 real instructions that write to
`Global` at all (confirmed via a proper `node`-based JSON parse of
`pump.json`, not grep — `add_quote_mint`, `initialize`, `remove_quote_mint`,
`set_params`, `set_reserved_fee_recipients`, `set_virtual_quote_reserves`,
`toggle_cashback_enabled`, `toggle_create_v2`, `toggle_mayhem_mode`,
`update_buyback_config`, `update_global_authority`) was probed directly
(`probe24`–`probe27`) and confirmed to leave `buyback_fee_recipients`
unchanged. `find_buyback_setter.rs` (parallelized, writable-`global`-only
scan of `Global`'s real transaction history) also came up empty within its
scan window. `check_global_authority.rs` confirmed `Global.authority` is a
plain System-owned wallet, not a multisig vault, ruling out a CPI-from-
multisig path for `set_params`-shaped calls (though `pump`'s own *program
upgrade authority* is a genuine 3-of-4 Squads multisig, confirmed via
Solana Explorer). **Conclusion (user + agent agreed)**: the real setter
most likely existed in an earlier deployed version of the program and was
removed in a later upgrade — consistent with the program being upgradeable
under an active multisig — and is not discoverable through the currently-
deployed bytecode's IDL or reasonable probing. Confirming further would
require historical-bytecode archaeology, decompilation-adjacent and out of
scope.

**Decision**: added a new instruction, `set_buyback_fee_recipients` (not a
real `pump` instruction, clearly flagged as our own addition), that lets
`global.authority` set all 8 slots at once. Each of the 8 accounts is
validated per-index via naclac's declarative seeds/owner constraints (real
PDA derivation banned on-chain) as the genuine `pump_fees::BuybackVault` at
that exact index — enforcing the same real invariant confirmed earlier via
`verify_buyback_seed.rs`, even though the real setter mechanism itself
couldn't be found. `buy.rs`/`sell.rs` now also check
`global.buyback_fee_recipients.contains(...)` in addition to the existing
seeds/owner constraint.

**`pump_fees`-CPI hypothesis also ruled out.** Node-parsed every account in
`pump_fees.json` for a `pda` entry whose `program` field resolves to `pump`'s
own declared program ID. Only the fee-*sharing*-config instructions
(`create_fee_sharing_config`, `reset_fee_sharing_config[_v2]`,
`update_fee_shares[_v2]`) reference an account explicitly PDA'd under pump's
program (their `global`/`pump_creator_vault` accounts) — an unrelated
creator-fee-share feature. All 4 buyback instructions
(`initialize_buyback`, `sweep_buyback`, `update_buyback_authority`,
`update_buyback_claim_rate_limit`) only reference `fee_program_global`, whose
seed (`"fee-program-global"`) has no explicit `program` override — it's
`pump_fees`'s own global config account, not pump's `Global`. So
`pump_fees` never CPIs into pump's `Global` for anything buyback-related
either. This was the last remaining angle; the search for a real setter is
now exhausted.

### `sell`'s curve formula RESOLVED (2026-08-05, `probe20`) — old doc note was wrong

Hand-deriving the constant-product math for `sell` (tokens ADDED to
`virtual_token_reserves`, unlike `buy` where they're removed) gives
`sol_out = tokens * virtual_sol_reserves / (virtual_token_reserves +
tokens)` — a **plus** sign. This directly contradicted this same doc's
earlier "Reverse (tokens -> SOL), relevant for sell" note, which used a
**minus** sign (matching `buy`'s own formula) plus a `+1`. Settled directly
against real `pump.so` (`reference/fee-tier-probe/src/bin/probe20.rs`): sold
50 trillion tokens against `virtual_token_reserves=1,073,000,000,000,000`,
`virtual_sol_reserves=35,000,000,000` — real `real_sol_reserves`/
`virtual_sol_reserves` delta was exactly `1,558,325,912`, which is the
**plus-formula's** exact output (plain floor division, no `+1` needed) — the
minus-formula predicted `1,710,654,936`, real result didn't match it at all.
**The old "relevant for sell" doc note was simply wrong** (likely a bad
transcription earlier in the session, never independently re-derived for
sell's own direction) — `sell` uses the plus-sign formula, floor-rounded,
not the minus-sign one. `sell.rs` was temporarily unregistered from
`lib.rs`/`instructions/mod.rs` while this was unresolved; now being
rewritten with the confirmed formula and re-wired in.

(Aside: an earlier attempt at this probe with a much larger sell amount —
200 trillion tokens, ~19% of `virtual_token_reserves` in one trade — hit a
real `Overflow` error unrelated to the formula question, likely some other
guard around extremely large single trades. Not investigated further; 50
trillion was plenty to distinguish the two candidate formulas and stayed
within whatever bound that guard enforces.)

### All remaining `buy` fee-math assumptions RESOLVED (2026-08-05, `probe19`)

Every item flagged as "unverified guess" in the earlier self-audit is now
confirmed against real `pump.so` + `pump_fees.so`, via a multi-case probe
(`reference/fee-tier-probe/src/bin/probe19.rs`) reading `pump_fees::get_fees`'s
exact CPI instruction data out of `TransactionMetadata::inner_instructions`
(the literal bytes `pump.so` sent, not inferred) plus full real `TradeEvent`
decoding:

- **`fee_recipient` vs `global.fee_recipient` — CONFIRMED validated.**
  Passing a mismatched `fee_recipient` account fails with a real
  `NotAuthorized` error (6000), thrown from `programs/pump/src/fee_recipient.rs:35`.
  Our hard `require!` check was already correct.
- **Fee-total rounding — CONFIRMED.** `fee = ceil(net_sol * protocol_fee_bps
  / 10_000)` and `creator_fee = ceil(net_sol * creator_fee_bps / 10_000)`,
  summed separately (not the single combined formula) — verified via exact
  arithmetic match against a real trade (`net_sol=1,466,275,660` →
  `fee=13,929,619`, `creator_fee=4,398,827`, both exact). Also confirmed:
  the "cap to spendable_sol_in" correction clause from the docstring doesn't
  apply to classic `buy` (token-amount-in) at all — that's specific to the
  exact-SOL-in variant we're not building. `buy` simply adds fees on top of
  `net_sol`, checked against `max_sol_cost`.
- **Buyback split — CONFIRMED formula.** `buyback_fee = floor(fee *
  global.buyback_basis_points / 10_000)` — verified exactly
  (`floor(13,929,619 * 2000 / 10_000) = 2,785,923`, matches the real
  `TradeEvent.buyback_fee` exactly). It's carved *from* the protocol fee,
  not an additional charge — `real_sol_reserves`/`sol_amount` only ever grew
  by `net_sol`, never more.
- **`lp_fee_bps` — CONFIRMED unused by classic `buy`.** Patched
  `fee_config`'s tier[0].`lp_fee_bps` to a nonzero, distinguishable value
  (500) — the real trade's `fee`/`creator_fee`/`sol_amount` came back
  byte-for-byte identical to the `lp_fee_bps=0` baseline. Classic `buy`
  genuinely only uses `protocol_fee_bps + creator_fee_bps`; our
  `total_fee_bps` formula was already correct.
- **`market_cap_lamports` — CONFIRMED to always be 0 for classic `buy`.**
  Tested across 3 wildly different configurations (two different
  virtual-reserve setups, one with 5 SOL of pre-trade `real_sol_reserves`)
  — every single one produced `market_cap_lamports=0` in the real CPI call.
  Not a formula dependent on curve state at all: classic `buy` (the oldest
  instruction, discriminator predates market-cap fee tiering) simply always
  passes 0, always landing in `fee_config`'s bottom tier. Our own `buy`
  should do the same — pass a hardcoded 0, not compute anything.

**Net effect**: every "new assumption" flagged in the earlier self-audit is
now either confirmed correct as originally written, or corrected with an
exact real formula. Nothing about `buy`'s fee math remains an unverified
guess. Ready to implement.

### `probe15`'s original question RESOLVED (2026-08-05): rejection, not capping

`reference/fee-tier-probe/src/bin/probe18.rs`: real `pump.so` buy, requesting
2,000,000 tokens against `real_token_reserves = 500,000` (while
`associated_bonding_curve`'s actual SPL balance was generously funded, to
isolate the program's own bookkeeping check from an incidental SPL
shortfall). **Result: outright rejection**, not capping —
`NotEnoughTokensToBuy` (error 6021), a plain `require!(real_token_reserves
>= amount)`-style check (real log: `Left: 500000, Right: 2000000`), thrown
from `programs/pump/src/lib.rs:409`. Confirms real `buy` has no "cap to
available" behavior — it's reject-or-nothing.

**Boundary case also confirmed** (same probe, second run: requested exactly
`real_token_reserves = 500,000`, `associated_bonding_curve` still generously
funded): **SUCCESS**, full amount honored (`user token balance = 500000`),
and critically: `real_token_reserves` after = **0**, `bonding_curve.complete`
flipped to **`true`**. `virtual_token_reserves`/`virtual_sol_reserves`/
`real_sol_reserves` all updated consistently with the documented constant-
product formula (tiny trade size here, net_sol = 14 lamports).
**Graduation trigger is confirmed exactly**: `complete = true` iff the buy
brings `real_token_reserves` to precisely 0 — combined with the
`NotEnoughTokensToBuy` rejection above (which prevents `amount >
real_token_reserves`, so it can never go negative), the real rule is simply
`require!(amount <= real_token_reserves); real_token_reserves -= amount; if
real_token_reserves == 0 { complete = true }`. No separate threshold, no
"soft" capping — this was the last unresolved piece needed to implement our
own `buy`'s graduation logic correctly (not as a guess). A second event was
also emitted on this graduation buy (base64 log,
`X3JhnNQumAi2ngPJF/M40fN00YfJwYxZV4ZldCijek35...`, not yet decoded — likely
a completion/graduation-specific event; not blocking, our own
reimplementation has no event system yet either).

### `probe16` RESOLVED — real volume-accumulator mechanism confirmed (2026-08-05)

After fixing rent-funding (`fee_recipient`/`creator_vault` were never funded,
causing `InsufficientFundsForRent`) and instruction-uniqueness (buys #2/#3
used identical args + unchanged blockhash, causing `AlreadyProcessed`), all
3 buys against real `pump.so` + `pump_fees.so` succeeded. Real public docs
(`pump-public-docs/docs/PUMP_CASHBACK_README.md`, already in the repo, not
previously read) explain the whole system: "Cashback Rewards allows token
creators to create coins with cashback enabled which redirects the creator
fee to the users." Opt-in per-coin (`is_cashback_coin`, set at `create_v2`).

**Confirmed empirically** (first run: `is_cashback_coin=false` on the test
bonding curve → real `TradeEvent`'s volume/cashback fields all decoded to
zero, accounts genuinely unchanged; second run: flipped to `true` → real
change observed):
- Classic `buy` on a cashback coin needs **no extra accounts** — the 16
  documented accounts already include `user_volume_accumulator`, and the
  real program updates it automatically when `is_cashback_coin=true`.
  (Real `sell` differs: needs `UserVolumeAccumulator` explicitly appended as
  a writable remaining account at index 0, per the cashback doc — NOT
  automatic like buy.)
- The ONLY things that change: `UserVolumeAccumulator.cashback_earned`
  (a u64 field, running total) increments by exactly the trade's
  `creator_fee` — verified numerically: `get_fees` returned
  `creator_fee_bps=30`; `cashback_earned` incremented by 84 each buy;
  84 = `ceil(net_sol * 30 / 10_000)` for this trade's size, an exact match.
  **AND simultaneously**, `UserVolumeAccumulator`'s own **native lamport
  balance** increases by the identical amount (84) — confirmed via 3
  consecutive buys, delta always exactly 84 in both places. This matches
  the cashback doc precisely: "the cashback is in native lamports in the
  `UserVolumeAccumulator` itself... transferred as native lamports to the
  user's wallet" via a separate `claim_cashback` instruction (not built —
  out of scope, same as the rest of cashback).
- **Nothing else moves.** `GlobalVolumeAccumulator` was completely
  untouched across all 3 buys (byte-for-byte identical) — classic `buy`
  does not touch it at all. Every other `UserVolumeAccumulator` field
  (`total_unclaimed_tokens`, `total_claimed_tokens`, `current_sol_volume`,
  `last_update_timestamp`, `needs_claim`, `has_total_claimed_tokens`,
  `stable_cashback_earned`, `total_stable_cashback_claimed`) stayed zero —
  these are presumably used by other paths this probe didn't exercise
  (PumpSwap/AMM side, non-native quote mints, or `sell`'s explicit
  remaining-account path) — not needed for our scoped native-SOL classic
  `buy`.

**Implication for our own `buy.rs`/`sell.rs`**: the real, confirmed
mechanism — `if bonding_curve.is_cashback_coin { user_volume_accumulator.cashback_earned += creator_fee; transfer creator_fee lamports into user_volume_accumulator instead of creator_vault }`, skipping `GlobalVolumeAccumulator` writes entirely (real classic `buy` doesn't do them either). **Applied — both `buy.rs` and `sell.rs` now implement exactly this.** Not yet exercised by an end-to-end test against our own compiled program (only the isolated formula was probed against real `pump.so`).

**Lesson learned, worth repeating**: the real client SDK
(`reference/pump-rust-client/src/sdk/`, `src/pda.rs`, `src/math/`) should be
the FIRST thing checked for real account lists/PDA seeds/math — it's
authoritative, exact, and instant to read, versus RPC-probing/litesvm
iteration which can burn many cycles rediscovering what's already sitting
in that crate's source. Check it before writing any new probe.

## Environment notes (WSL, for the user to reuse)

- Ghidra 12.1.2 installed at `~/tools/ghidra_12.1.2_PUBLIC`, launched via
  `./ghidraRun` (needs full `openjdk-21-jdk`, NOT `-headless`, or the JVM
  reports headless unconditionally and refuses to open a GUI even under
  WSLg). Project: `~/ghidra/projects/pump_fees` (already imported +
  analyzed, `pump_fees.so`, eBPF:LE:64 language).
- `SolDragon` (Solana-specific Ghidra extension) was attempted and abandoned:
  it's a single, frozen commit from 2022-02-06, incompatible with current
  Ghidra's `ElfRelocationHandler` API, and its own README lists syscall
  naming/support as unimplemented TODOs. Not worth pursuing further — plain
  Ghidra's built-in eBPF processor (no extension) already resolves call
  targets correctly, which was the actual blocker.
- `reference/donation-fee-pda-probe/` (new probe workspace, RPC-based):
  `main.rs` finds all real `DonationFeePda`s on mainnet, `find_pool.rs`
  searches pump-amm accounts by content, `find_creation_tx.rs` pulls a real
  account's creation transaction and prints its exact account list, and
  `get_account.rs` is a generic single-account fetcher.

## Framework bugs found and fixed while getting `pump-bonding-curve`/`pump-fees` to a clean `naclac build`/`naclac check`

Both programs now build and pass clippy cleanly. Several of the failures
along the way were real bugs in the shared naclac framework (not just
application code), fixed at their source rather than worked around:

- **`naclac-syn/src/pda.rs`**: the IDL seed-classifier only resolved a
  literal integer or a bare `pub const NAME: usize = N;` for array lengths,
  and separately had no case at all for a literal-integer seed element
  (`0u16.to_le_bytes()`, or a bare `5u8` inside `&[5u8]`) — it silently fell
  through to treating the literal as an unresolved account/arg-path name,
  producing wrong IDL seeds and, downstream, invalid generated identifiers
  (`0u16_bytes`). Fixed by adding `int_literal_seed_byte`/
  `int_literal_seed_bytes` so literal seeds resolve to their real byte
  value/width instead of guessing.
- **`naclac-client-gen/src/rust/components.rs` and `types/events.rs`**: every
  component/event struct containing an `Address`/`String`/`Vec`/`Bool` field
  was only ever emitted through the `sdk_core_offchain` alias, even though
  `sdk_core_offchain` (`naclac_client`) only exists when the `offchain`
  feature is on. A downstream crate depending on the client SDK with only
  `cpi` enabled (exactly `pump`'s dependency on `pump-fees-client`) failed to
  compile at all. Fixed by mirroring `types/typedefs.rs`'s already-correct
  pattern: emit two cfg-gated struct/impl variants (`feature = "offchain"`
  vs `not(feature = "offchain")`, never `offchain` vs `cpi` — those aren't
  mutually exclusive under Cargo feature unification), each through its own
  `sdk_core_alias`.
- **`naclac-client-gen/src/rust/instructions/cpi.rs`**: the generated
  `_signed` CPI wrapper's zero-args/zero-accounts fallback hardcoded
  `"&[], &[]"`, silently dropping the caller's real `signer_seeds` parameter
  instead of forwarding it — an unused-variable warning, but also a real
  correctness bug (a signed CPI call with no args/accounts would never
  actually sign). Fixed to forward `signer_seeds`.
- **`naclac-macros/src/system.rs`**: the `#[system(rounding = ...)]`
  arithmetic rewriter spliced already-parenthesized operands (e.g. the
  `(virtual_token_reserves - tokens)` denominator in `swap_math.rs`) directly
  into generated `let`-bindings/method-call arguments, where the original
  grouping parens (needed pre-rewrite for correct precedence) become
  redundant, tripping `unused_parens`. Added an `unwrap_paren` helper and
  applied it at every `left`/`right` splice site across all binary-op
  branches (`Add`/`Sub`/`Mul`/`Div`/`Rem` and their `*Assign` forms), not
  just the one call site that happened to surface the warning first.

Application-level fixes (in `pump-bonding-curve`'s own source, not the
framework):

- `pool.rs` (`pump_fees`): `_reserved_leading: [u8; 1 + 2 + 32 + 32]` isn't a
  valid array length under naclac-syn's resolver (see above) — replaced with
  the literal `68` (now that the resolver bug above no longer masks this
  class of mistake with wrong output, it correctly hard-errors instead, so
  arithmetic-expression array lengths must be pre-computed by hand).
- `buy.rs`/`sell.rs`: `global_volume_accumulator`'s seed is a single literal
  constant, so naclac precomputes its PDA at macro-compile-time and requires
  the canonical bare `bump` (not `bump = args.xxx`) when combined with
  `init_if_needed`. `user_volume_accumulator`'s seed includes
  `user.address()` (a runtime value, not precomputable), so it takes the
  "dynamic PDA" path instead and must keep the explicit caller-supplied
  bump — the two accounts needed opposite fixes, not the same one.
- `set_params.rs`: `emit!` does `(value).into()` per field; a bare integer
  literal (`final_real_sol_reserves: 0`) defaults to `i32` with no
  `From<i32> for u64`, unlike every other field which already had a concrete
  `u64` source expression. Fixed with an explicit suffix (`0u64`).
- `events.rs`: `SetParamsEvent`'s `enable_migrate: Bool` (1 byte) sat
  directly before a `u64` field, forcing a 7-byte implicit gap that
  `derive(Pod)` rejects outright (confirmed by contrast with `BondingCurve`,
  which keeps every 1-byte field grouped with nothing higher-alignment
  after it). Moved `enable_migrate` to the end of the struct.
- `distribute_creator_fees.rs`/`distribute_creator_fees_v2.rs` and 4 files in
  `pump_fees`: `account.clone()` on `UncheckedAccount` (which is `Copy`) replaced
  with a plain copy (`*account` / direct index, per clippy's own suggestion).
- `create.rs`: `mint::authority` was left with `user` permanently (a real
  divergence — real `create` uses a `mint_authority` PDA, confirmed
  byte-exact against both `reference/pump-rust-client`'s `pda.rs` and the
  raw `pump.json` IDL seed bytes). Fixed: real `mint_authority` PDA
  (`[b"mint-authority"]`), signed via `ctx.bumps.mint_authority` for the
  `mint_to` CPI — no wallet can mint more supply after `create` now.

## Cross-program caller authorization (2026-08-06) — real gap, now fixed on all 4 affected instructions

Found while re-auditing `bonding-curve-04-open-questions.md`: `migrate_bonding_curve_creator`,
`distribute_creator_fees`, `distribute_creator_fees_v2` (all `pump`, called via CPI from `pump_fees`), and
`pump_fees::get_fees` (called via CPI from `pump`'s `buy`/`sell`) had **zero verification that the CPI actually
came from the expected caller** — any direct top-level call would bypass whatever authorization the real caller
was supposed to enforce first. Severity varied: `migrate_bonding_curve_creator` could redirect a bonding curve's
future creator-fee ownership (high); the two `distribute_creator_fees` variants could force an early/unwanted
payout but not redirect funds, since destinations are fixed by `sharing_config` (medium, griefing-only);
`get_fees` is read-only (low).

Considered building a general Solana CPI-caller-identity primitive (Instructions-sysvar introspection,
`get_stack_height`/`get_processed_sibling_instruction`) — concluded it doesn't actually solve this cleanly for
multi-hop CPI chains, and isn't the standard fix real Solana programs use for this problem anyway.

**Fixed with an already-existing naclac primitive** (no new framework code needed): `#[account(signer, seeds =
[...], seeds::program = X, bump)]` on a plain `UncheckedAccount`, confirmed via `naclac-macros/src/instruction/
security.rs:196-203` to generate a real `is_signer()` check (not just a parsed-and-ignored flag). Since only the
program owning seed `X` can ever produce a valid `invoke_signed` signature for that PDA, requiring it as a signer
is a complete proof-of-origin.

- **`pump_fees` → `pump` direction**: new `pump_fees_authority` PDA (`[b"pump-fees-authority"]`), reused across
  all three affected `pump` instructions (`migrate_bonding_curve_creator`, `distribute_creator_fees`,
  `distribute_creator_fees_v2`) since they're all the same calling direction. Signed by all 4 real `pump_fees`
  callers (`create_fee_sharing_config`, `reset_fee_sharing_config[_v2]`, `update_fee_shares[_v2]`).
- **`pump` → `pump_fees` direction**: new `pump_authority` PDA (`[b"pump-authority"]`) — needed its own seed since
  it's the opposite direction. Signed by `buy.rs`/`sell.rs` via `systems/fee_cpi.rs::get_fees_via_cpi` (now
  `get_fees_signed`).

**Two more real (small) framework bugs found and fixed while wiring this up**:
- `naclac-macros/src/instruction/security.rs`: the precomputed-PDA codegen path re-references seed-literal
  expressions (`#(let _ = &#literal_seed_exprs;)*`) to avoid a spurious `unused_imports` warning, but never did
  the same for the `seeds::program = X` expression — when `X` is the *only* thing in a file using that import
  (e.g. `get_fees.rs`'s `PUMP_PROGRAM_ID`, needed only by the new `pump_authority` constraint), its address gets
  fully baked into a compile-time literal and `X` itself never appears in the generated code, so rustc correctly
  (from the expanded code's view) called the import unused. Fixed by re-referencing `field.pda_program` the same
  way, via `Vec<&syn::Expr>` (not `Option` — `quote!`'s `#(...)*` repetition requires an actual iterator type,
  confirmed by a real `E0277` when tried with `Option` directly).
- `systems/fee_cpi.rs::get_fees_via_cpi` hit `clippy::too_many_arguments` (9) once the new authority
  params were added — fixed by accepting the already-existing `GetFeesCpiAccounts` struct directly instead of
  unpacking it into 3 separate params, and bundling the 4 fee-calculation inputs into a new `GetFeesParams`
  struct. Plain-helper-function argument bloat, not an `#[instruction]` handler, so `#[instruction_args]` doesn't
  apply here — manual struct bundling is the right tool.

**Bootstrap note for anyone hitting this again**: `pump`'s program only imports `pump_fees_client` (for the
`get_fees` CPI); `pump_fees`'s program only imports `pump_client` (for CPIs into `pump`). Adding a new
cross-program-signed account to instructions in *both* directions at once creates a real circular build
dependency — each side's new field needs the other's client already regenerated. Break it by hand-patching just
one side's *checked-in* generated client file (matching the real generator's output shape exactly — struct field,
account-meta builder for both pinocchio/non-pinocchio branches, CPI-handle array), build that side first (which
regenerates the other side's client for real), then the second side, then rebuild the first side once more to
pick up the properly-regenerated (non-hand-patched) client.

Both `pump-bonding-curve` and `pump-fees` build and pass `naclac check` clean as of this fix.

## `pump_fees`'s stale cross-program mirror components (2026-08-06) — real bug, not a test issue

Found while writing/updating tests for the caller-authorization fix above: `reset_fee_sharing_config_full_flow_sweeps_and_resets` failed with `FeesError::NotAuthorized` even when signed by the *correct* `admin_set_creator_authority` — while a direct `fetch_global` from the test client, reading the exact same account, confirmed the value **was** correct. Client-side read correct, on-chain read wrong, same comparison — pointed straight at a cross-program deserialization mismatch, not a logic bug.

Confirmed: `pump_fees/programs/pump_fees/src/components/pump_global.rs` (and `bonding_curve.rs`, `pool.rs`) were **scoped, truncated mirrors** of `pump`'s real components — e.g. `Global` was `{ _reserved_leading: [u8;1], authority, admin_set_creator_authority }`, assuming `admin_set_creator_authority` sits immediately after `authority`. That was true back when `pump`'s own `Global` was a deliberately scoped 4-field version; it stopped being true the moment `pump`'s `Global` was expanded to the real 24-field layout earlier this session — `admin_set_creator_authority` is actually field #15 in the real layout, with `fee_recipient` and a dozen other fields in between. `pump_fees`'s on-chain code was silently reading `fee_recipient`'s bytes and comparing *that* against the signer, while the offchain test client (using `pump`'s own correct, current IDL) read the real, correct field — hence the split-brain symptom.

**User's explicit direction, not a scoped/padding patch**: don't paper over this with `_reserved_leading`/offset math (fragile — breaks silently again the next time `pump`'s structs change). Instead, make every mirror component genuinely field-for-field identical to its real counterpart:

- `pump_global.rs`: full 24 real `Global` fields, same names/order as `pump`'s own `components/global.rs`.
- `bonding_curve.rs`: full 10 real `BondingCurve` fields + the same `_reserved_trailing: [u8; 36]`, matching `pump`'s own `components/bonding_curve.rs` exactly (also fixed `complete`'s type from a raw `u8` to `Bool`, matching real — required updating `create_donation_fee_pda.rs`'s `.complete != 0` check to `let is_complete: bool = ...complete.into();`).
- `pool.rs`: full 13 real fields (`pool_bump, index, creator, base_mint, quote_mint, lp_mint, pool_base_token_account, pool_quote_token_account, coin_creator, lp_supply, is_mayhem_mode, is_cashback_coin, virtual_quote_reserves`), matching the real, deployed pump-amm `Pool` layout confirmed earlier this session (261 bytes total) — pump-amm has no components of its own implemented yet in this repo, so this mirror is checked against the real mainnet layout directly, not an in-repo source.

Considered whether the resulting larger `Account<Global>`/`Account<BondingCurve>` fields (1045/151 bytes) would trip naclac's compile-time stack-safety assert (`naclac-macros/src/accounts.rs`, per-field `size_of::<T>() <= 300` / aggregate `<= 1700`) and need `Box<...>` wrapping — verified via an actual build (not assumed) that it doesn't: that assert is skipped entirely for zero-copy programs (`is_zero_copy = caller_has_feature("pinocchio") || !caller_has_feature("borsh")`), because `Account<T>` in zero-copy mode is backed by `AccountLoader<T>` (`naclac-core/src/wrappers/account_loader.rs`), which holds a raw `*mut T` pointer into the account's own buffer — never an owned copy on the stack — so the struct's real size is irrelevant to stack safety there. (Confirmed separately: `Box<AccountLoader<T>>` doesn't even compile under the `pinocchio` feature — `naclac-core/src/wrappers/mod.rs`'s `impl<T: NaclacAccount> NaclacAccount for Box<T>` is gated `#[cfg(not(feature = "pinocchio"))]` — so boxing isn't just unneeded there, it's unsupported.)

Test-file fixes that followed from the component changes: `setup_pump_global`'s hand-built `Global { reserved_leading: [0], ... }` literal (now `bytemuck::Zeroable::zeroed()` + override `authority`, matching what real `pump::initialize` actually produces).

## `pump_test.rs` brought current, including `buy`/`sell` (2026-08-06) — done

Following the caller-authorization fix above, `pump_test.rs` (`pump-bonding-curve/programs/pump/tests/`) was stale: `create_bonding_curve` was missing the new `mint_authority`/`associated_bonding_curve`/`associated_token_program` fields, and 3 tests (`migrate_bonding_curve_creator_reassigns_creator`, `distribute_creator_fees_sweeps_native_sol_to_shareholders`, `distribute_creator_fees_v2_sweeps_native_sol_to_shareholders`) called their instructions directly — no longer possible now that all three require a genuine `pump_fees_authority` CPI signer only `pump_fees` can produce. Per the same precedent as `get_fees` in `pump_fees_test.rs` (a PDA can never be `is_signer=true` on a direct top-level call), those 3 tests were **removed**, not rewritten as CPI harnesses — real end-to-end coverage for all three already exists in `pump_fees_test.rs` via genuine CPI (`create_fee_sharing_config` → `migrate_bonding_curve_creator`; `reset_fee_sharing_config[_v2]`/`update_fee_shares[_v2]` → `distribute_creator_fees[_v2]`), confirmed passing (29/29).

Also fixed in the same pass: `set_params_updates_admin_set_creator_authority` was missing the 8 required `remaining_accounts` (fee_recipient + 7 fee_recipients, each must be rent-exempt) that `set_params` now enforces — unrelated to the auth work, just a pre-existing gap this pass surfaced.

New tests added for previously-uncovered instructions:
- `set_buyback_fee_recipients_updates_global` / `_rejects_non_authority_signer` — `buyback_vault_N` accounts only need `owner == PUMP_FEES_PROGRAM_ID` at the correct PDA (never deserialized), so these use bare fixture accounts via `provider.set_account`, not a loaded `pump_fees.so` + real `initialize_buyback` calls — cheaper and exercises exactly what the instruction checks.
- `buy_purchases_tokens_and_updates_reserves` / `sell_returns_tokens_and_updates_reserves` — the real end-to-end path: loads `pump_fees.so` alongside `pump.so` (both genuinely CPI into `pump_fees::get_fees`), sets real pump-fun default bonding-curve reserves via `set_params` (`reference/pump-rust-client/src/math/bonding_curve.rs`'s `1_073_000_000_000_000` / `30_000_000_000` / `793_100_000_000_000` / `1_000_000_000_000_000` constants — `create` pulls its initial reserves straight from `Global`, so a fresh zeroed `Global` produces an untradeable curve), and injects a real `pump_fees::FeeConfig` fixture (`setup_fee_config`, mirroring `pump_fees_test.rs`'s helper) with **one fee tier at threshold 0** — required because `get_fees` errors (`FeesError::NoFeeTiers`) on an empty tier table for the `is_pump_pool=true`/`market_cap_lamports=0` path `buy`/`sell` always take (confirmed by reading `pump_fees::get_fees.rs`/`systems/fee_tier.rs` directly, not assumed).
  - One real gotcha hit and fixed: a too-small trade (`amount = 1_000_000_000`) produced a `creator_fee` of only ~140 lamports, landing the brand-new, zero-lamport `creator_vault` PDA at a nonzero-but-below-rent-exempt balance — the SVM rejects that outright (`InsufficientFundsForRent`). Fixed by sizing the buy large enough (`15_000_000_000_000`) that `creator_fee` (0.5% of `net_sol` per the injected `FeeConfig`) clears the ~890_880 lamport rent-exempt floor. `sell_returns_tokens_and_updates_reserves` avoids the same issue by buying first in the same test (leaving `creator_vault` already rent-exempt) before selling half back.

All 8 tests in `pump_test.rs` pass (`naclac test`, confirmed by the user). This closes out the "pump itself" test-currency task that was deferred during the IDL-formatter detour.

## `pump-amm::create_pool` implemented and tested (2026-08-08) — done

Full real `create_pool` (Option A decision above) implemented in `pump-amm/programs/pump_amm/src/instructions/create_pool.rs`, matching the real IDL's args/accounts exactly (confirmed against `reference/pump-rust-client/idls/pump_amm.json`) except omitting `event_authority`/`program` (naclac's `emit!` needs no self-CPI event accounts, same as every other instruction in this codebase). New components `components/pool.rs` (13-field real mirror, already matched by `pump_fees`'s own copy) and `components/global_config.rs` (scoped: `bump`, `disable_flags` only). LP bootstrap math (`systems/pool_math.rs`): `initial_liquidity = floor(sqrt(base_amount_in * quote_amount_in))`, `lp_token_amount_out = initial_liquidity - 100`, hand-rolled Newton's-method `isqrt` (no fee on initial deposit — both confirmed via `probe14`). **LP mint decimals = 9**, confirmed empirically (not assumed) by re-dumping `pump_amm.so` fresh (byte-identical to the existing cached copy, so not stale) and re-running `probe14`, reading byte offset 44 of the real `lp_mint` account. `CreatePoolEvent` (21 fields) added to `events.rs`, matching the real IDL exactly (this was a real gap caught only because the user explicitly asked whether the instruction was fully complete before moving on — every other instruction in this codebase emits an event, `create_pool` initially didn't).

**Two real `naclac-macros` bugs found and fixed while building this** (both are the same underlying defect in two separate code paths):
- `naclac-macros/src/instruction/init_cpi.rs`: `init`'s CPI-target selection for `mint::decimals`/`token::mint`/`associated_token::mint` always grabbed the *first* `Program<Token>`/`Program<Token2022>`/`Interface<TokenInterface>`-typed field in the struct, ignoring any `token::program = X` pointer — a real problem the moment a struct has more than one token-program-shaped field (here: a hardcoded `Program<Token2022>` for `lp_mint`/`user_pool_token_account`, plus a generic `Interface<TokenInterface>` for base/quote). Fixed with a shared `resolve_token_program_idx(field, all_fields)` helper that checks `field.token_program` first, falling back to the old first-match scan only when unset (fully backward compatible).
- `naclac-macros/src/instruction/security.rs`: the **separate** validation-path codegen for `associated_token::mint`/`::authority`/`::bump` on *existing* (non-`init`) accounts had the exact same first-match bug, independently — found only because `user_base_token_account`'s `token::program = base_token_program` constraint was silently being checked against `token_2022_program`'s address instead (both are `Program`/`Interface`-typed fields in the same struct; `token_2022_program` happens to be declared first), producing a `ConstraintOwner` failure that looked at first like a real fixture bug until traced to the macro. Fixed by reusing the same `resolve_token_program_idx` helper (made `pub(crate)`) instead of a second independent naive scan.
- Also (unrelated, found via a dead-code warning once fixing the above changed field-privacy elsewhere): `naclac-core`'s `Account<T>`/`InterfaceAccount<T>`/`Program<T>`/`Interface<T>`/`Signer` wrapper types each carried their own `pub index: usize` bookkeeping field (instruction-level index, for error reporting) — `pub` meant it silently shadowed any user component field of the same name reached only via `Deref` (Rust resolves the outer type's own fields before falling through to `Deref`), which is exactly what broke `Pool.index: u16` (a real, required field name matching the actual bytecode layout) when first wired up. Fixed generally, not just for `index`: made the field private (Rust now proves it's never read outside its own defining file, confirmed the same way before removing it in the zero-copy/`Program`/`Interface`/`Signer` variants, where it turned out to be genuinely unused after construction) rather than patching only the `Pool` collision.

All 3 `pump_amm` tests pass (`naclac test`, confirmed by the user): the two pre-existing `transfer_creator_fees_to_pump(_v2)` tests plus the new `create_pool_bootstraps_liquidity_and_mints_lp_tokens`, which verifies the LP formula against `probe14`'s confirmed value, full untouched deposits into `pool_base_token_account`/`pool_quote_token_account`, `lp_mint` genuinely owned by Token-2022 with 9 decimals despite `base_token_program`/`quote_token_program` both being classic Token in the same call (exercising the fix directly), and every `Pool`/`GlobalConfig` field read back correctly.

CU note: real `create_pool` consumes 118,513 CU; ours consumes ~65–74k (varies run-to-run — traced to the real Associated Token Program's own wrapping overhead around otherwise fully-deterministic Token/Token-2022 sub-instruction costs, not anything in our own code; not fully root-caused). Absolute savings (~47k CU) and percentage (~40%) are consistent with `pump::create`'s own real-vs-ours gap, for the same reason: both instructions are dominated by unavoidable native-program CPI cost that framework choice can't discount, unlike `buy`/`sell` (mostly our own logic) which showed much larger percentage savings.

## LP-bootstrap math re-verified on a second data point (2026-08-08) — done

Per user request ("is that the exact math the real program is using"), added `reference/fee-tier-probe/src/bin/probe30.rs`: a second, deliberately non-round `create_pool` call (`base_amount_in = 3_141_592_653`, `quote_amount_in = 271_828_182`, vs. `probe14`'s round `1e9`/`2e9`) with the probe computing the expected `floor(sqrt(x*y)) - 100` locally using the *same* Newton's-method `isqrt` as `pool_math.rs`, printed next to the real program's actual minted amount. Result: **exact match** (`expected = 924,106,722`, `actual = 924,106,722`, `MATCH: true`). Combined with the mathematical fact that `floor(sqrt(n))` has exactly one correct value for any `n`, this closes the "only one data point checked" gap — `pool_math.rs`'s `lp_bootstrap_amount` is confirmed correct, not coincidentally matching one case.

## `migrate` real mechanism confirmed via probe (2026-08-08) — probe done, implementation not started

Added `reference/fee-tier-probe/src/bin/probe31.rs`: calls the real, deployed `pump.so`'s `migrate` (discriminator `[155,234,231,146,236,158,162,30]`, `args: []`) against a fixture bonding curve with `complete = true`, `real_token_reserves = 50_000_000_000_000`, `real_sol_reserves = 85_000_000_000`. `pool_authority` and `withdraw_authority` were both pre-funded with SOL (20 SOL / 50 SOL respectively) so the tx could succeed regardless of which one turned out to be the real payer — a deliberate probe design choice, not a claim about real-world starting balances. Confirmed facts, read directly from the transaction log and before/after account state (not inferred):

- **Full reserves move, no fee taken during migration itself**: `pool_base_token_account` ends up with exactly `50,000,000,000,000` (== `real_token_reserves`) and `pool_quote_token_account` ends up with exactly `85,000,000,000` (== `real_sol_reserves`, now as WSOL) — bit-for-bit, zero dust withheld. `bonding_curve`'s own lamports drop by exactly `85,000,000,000`, confirming the SOL side is a full sweep, not a partial one. (Any migration fee that exists in the real protocol was already taken earlier, out of `real_sol_reserves`, via the per-trade fee path during `buy`/`sell` — not here.)
- **Sequence**: `migrate` first creates (idempotently, via 4 `CreateIdempotent` calls to the Associated Token Program) `pool_authority_mint_account`/`pool_authority_wsol_account` (both owned by `pool_authority`, classic Token) plus `pool_base_token_account`/`pool_quote_token_account` (owned by `pool`, classic Token) — all *before* the nested `create_pool` CPI runs, since the nested `create_pool` trace shows no ATA-creation step for the base/quote pool accounts, only a single ATA `Create` for `user_pool_token_account` (Token-2022). It then CPIs into `pump_amm::create_pool` signed by `pool_authority` as `creator`, with `pool_authority_mint_account`/`pool_authority_wsol_account` acting as `user_base_token_account`/`user_quote_token_account` — `create_pool`'s own two (unlogged, low-CU) classic-Token `Transfer`s move the funds from those into `pool_base_token_account`/`pool_quote_token_account`.
- **`pool_authority` is the real payer**: its entire pre-funded balance (20 SOL) is gone post-tx (account fully drained, 0 lamports → purged by the runtime) — it paid for every account creation in the whole migration (`pool`, `lp_mint`, the two intermediary ATAs, `user_pool_token_account`, `pool_base_token_account`, `pool_quote_token_account`). Of that 20 SOL, only `8,247,600` lamports (~0.0082 SOL) went to actual rent; the remaining `19,991,752,400` lamports were swept, in full, to `withdraw_authority` (`withdraw_authority`'s balance rose by exactly that amount). **Not yet determined**: where `pool_authority`'s real-world starting balance comes from in production (this probe artificially pre-funded it to let the tx succeed) — plausibly a small transfer out of `bonding_curve`'s own rent-exempt reserve, but that specific sub-step wasn't isolated by this probe and needs its own check before being assumed.
- **The freshly-minted LP tokens are burned, not kept**: right after the nested `create_pool` CPI returns, `migrate` performs a Token-2022 `Burn` followed by `CloseAccount` on `user_pool_token_account` (`pool_authority`'s own LP-token ATA) — confirmed by the literal `Instruction: Burn` / `Instruction: CloseAccount` log lines, at the correct position (after `CreatePool` succeeds, before the final `Migrate` event). This matches pump.fun's known real-world behavior: migrated pools' initial liquidity is permanently locked/unwithdrawable by anyone, since no account ends up holding the LP tokens.
- **`bonding_curve` survives, not closed**: its account still exists post-tx (`10,000,000` lamports, its original rent-exempt reserve, untouched) — only its reserve fields/lamports-above-rent were drained, the account itself isn't closed by `migrate`.

**Implication for our `pump-bonding-curve::migrate` implementation** (not yet written): must replicate — full-reserve transfer from the bonding curve into the new pool's token accounts via intermediary `pool_authority`-owned ATAs, `pool_authority` (a PDA under `pump`, signed via `invoke_signed`) as `create_pool`'s `creator`, and a burn+close of the resulting LP-token account after `create_pool` returns so no one holds the migrated pool's initial liquidity. Since real `migrate`'s `args: []` relies on runtime bump-search (forbidden in naclac), every dynamic PDA here (`pool`, `pool_authority`, `lp_mint`, every ATA) needs an explicit bump arg added to our own instruction, same pattern as `create_pool`'s own `CreatePoolArgs`.

## `pool_authority`'s rent-payer funding source confirmed: `Global.pool_migration_fee` (2026-08-08) — done

Follow-up probes to the open question above. `reference/fee-tier-probe/src/bin/probe32.rs`: re-ran `probe31`'s exact scenario but with `pool_authority` starting at **zero** lamports (not pre-funded). Result: **fails immediately** — `migrate`'s very first account-creation step (funding `pool_authority_mint_account`'s rent via the Associated Token Program's `CreateIdempotent`) errors with `Transfer: insufficient lamports 0, need 2039280`. This proves `migrate` does **not** internally draw funding for `pool_authority` from `bonding_curve`, `withdraw_authority`, or `user` on demand — `pool_authority` must already hold lamports before any account creation happens.

That pointed at `Global.pool_migration_fee: u64` (zeroed in every probe fixture so far) — its own two validation errors (`PoolMigrationFeeShouldBeLessThanFinalRealSolReserves`, `PoolMigrationFeeShouldBeGreaterThanCreatorFeePlusMaxMigrateFees`, both in `pump.json`) only make sense if the fee is carved directly out of the bonding curve's own `real_sol_reserves`. `reference/fee-tier-probe/src/bin/probe33.rs` confirmed this directly: same zero-lamport `pool_authority` as `probe32`, but `Global.pool_migration_fee = 15_000_001` (the value cited in pump-fun's public docs). Result: **succeeds**, and:

- `pool_quote_token_account` ends up with exactly `real_sol_reserves - pool_migration_fee` = `84,984,999,999` (not the full `85,000,000,000`) — the fee is genuinely subtracted from what reaches the pool's quote deposit.
- `bonding_curve`'s lamports still drop by the full `85,000,000,000` (same as `probe31`) — the *entire* `real_sol_reserves` leaves the bonding curve; `pool_migration_fee` lamports of it get diverted to `pool_authority` (silently, no separate logged `Transfer` — likely a raw lamport adjustment inside the same invocation depth, not a nested CPI) to cover every account-creation rent cost in the migration, and the remainder is what gets wrapped to WSOL for the pool.
- `withdraw_authority` gained exactly `6,752,401` lamports this run — precisely `pool_migration_fee (15,000,001) - actual rent spent (8,247,600)`, the same `8,247,600` rent figure independently observed in `probe31`'s 20-SOL-overfunded run. Confirms the earlier "leftover sweeps to `withdraw_authority`" finding is really "leftover **of `pool_migration_fee`** sweeps to `withdraw_authority`", not leftover of an arbitrarily-sized pre-funding.

Full mechanism is now completely settled, no open questions left before implementing: `migrate` takes the bonding curve's full `real_sol_reserves`, splits it into `pool_migration_fee` (funds `pool_authority` to pay for every new account's rent across the whole migration, with any unspent portion swept to `withdraw_authority` at the end) and the remainder (wrapped to WSOL and deposited as the pool's quote side via the nested `create_pool` CPI, alongside the full untouched `real_token_reserves` as the base side). User's explicit decision (given three options — user-pays, bonding-curve-pays, or match-real-exactly): **match real exactly** — `pool_migration_fee`-funded, no invented funding step.

Next step: implement `migrate.rs` in `pump-bonding-curve/programs/pump/src/instructions/`, following the same iterative build/test/fix cycle used for `create_pool`. Will need a new `pool_migration_fee: u64` field added to `pump`'s own `Global` component mirror (currently absent/zeroed — check `components/global.rs` for its current field list before assuming) and CPI machinery to invoke `pump_amm::create_pool` signed by `pool_authority`'s PDA seeds.

**Update**: `Global` already had `pool_migration_fee` (from the earlier full-24-field real-layout fix) — no component change needed.

## `migrate.rs` implemented (2026-08-08) — written, not yet built/tested

`pump-bonding-curve/programs/pump/src/instructions/migrate.rs` — full implementation matching the confirmed mechanism above exactly: transfers full `real_token_reserves` from `associated_bonding_curve` into a fresh `pool_authority_mint_account` (classic-Token ATA, `init`'d locally); splits `real_quote_reserves` into `pool_migration_fee` (system-transferred to `pool_authority`, native lamports) and the remainder (system-transferred to a fresh `pool_authority_wsol_account`, then `sync_native`'d — see the `naclac-token` gap below); CPIs into `pump_amm::create_pool` (via `pump-amm-client`'s generated `CreatePoolCpi` trait) signed by `pool_authority`'s own seeds, with `pool_authority_mint_account`/`pool_authority_wsol_account` filling `create_pool`'s `user_base_token_account`/`user_quote_token_account` slots; reads back the actual minted LP balance and burns + closes `pool_authority`'s own LP-token ATA; sweeps any of `pool_authority`'s remaining lamports to `withdraw_authority`; zeroes `bonding_curve.real_token_reserves`/`real_quote_reserves`; emits `CompletePumpAmmMigrationEvent` (field-for-field real-IDL mirror — confirmed there is no separate "MigrateEvent" in the real `pump.json`, this is the actual event `migrate` emits). `pool`/`lp_mint`/`user_pool_token_account`/`pool_base_token_account`/`pool_quote_token_account` are all plain (non-`init`) `UncheckedAccount` fields validated only via raw `seeds=[...]`/`seeds::program=...` address checks (no `associated_token::`/`token::` sugar — that sugar unconditionally reads the account's existing data, confirmed by reading `naclac-macros/src/instruction/security.rs`'s `field.init_config.is_none()` gate, and these 5 accounts don't exist until the nested `create_pool` CPI creates them). Every dynamic PDA takes an explicit caller-supplied bump in `MigrateArgs` (11 bumps total), matching real `migrate`'s `args: []` forcing naclac's usual explicit-bump substitution.

**Real framework gap found and fixed while writing this**: `naclac-token` had `transfer`/`burn`/`close_account`/`mint_to` CPI wrappers but no `sync_native` (the standard SPL instruction that recomputes a native/WSOL token account's reported balance from its actual lamports — required to finish "wrapping" SOL). Surfaced to the user before fixing; user chose the framework-level fix over a one-off inline CPI. Added `sync_native`/`SyncNativeAccounts`/`TokenCpi::sync_native` to `naclac-token/src/token.rs`, mirroring the existing `close_account` pattern exactly (free function with both non-pinocchio `spl_token`/`spl_token_2022` branches and a pinocchio branch using `pinocchio_token_2022::instructions::SyncNative`, plus a `TokenCpi` trait method and macro-generated impls for `Program<Token>`/`Program<Token2022>`/`Interface<TokenInterface>`). Deliberately has **no `_signed` variant** — unlike every other helper in that file, `sync_native` takes only the token account itself (no authority account at all), so there is nothing a signer could authorize; adding a `_signed` twin would imply a capability that doesn't exist. Confirmed via the pinocchio-token-2022 crate's own source that its `SyncNative` struct only exposes `.invoke()`, no `.invoke_signed()`, corroborating this.

**A real field-ordering bug in this file's own first draft, caught before building**: naclac's seed/constraint expressions (`seeds = [...]`, `associated_token::mint = X`, `token::program = X`, etc.) can only reference *earlier-declared* sibling fields in the `Accounts` struct — confirmed by re-reading `naclac-macros/src/instruction/security.rs` and cross-checking against `pump_fees::create_donation_fee_pda.rs`'s own explicit comment ("seed derivation only works between sibling fields"). The first draft had `pool` (referencing `pool_authority.address()`), `pool_authority_wsol_account` (referencing the `wsol_mint` field), `associated_bonding_curve` (referencing `token_program`), and `user_pool_token_account` (referencing `token_2022_program`) all declared *before* the fields they depend on — caught by manually tracing every constraint's field references against declaration order before handing off to build, not by a compiler error (would very likely have been a real, if easily-fixed, `E0425`/undefined-identifier build failure otherwise). Fixed by reordering the whole struct so every dependency precedes its dependents.

`pump/Cargo.toml` gained a `pump-amm-client` dependency (`cpi` feature in `[dependencies]`, `offchain` in `[dev-dependencies]`, `pinocchio` wired into the feature) — no circular-dependency bootstrap dance needed this time (unlike the earlier `pump`⇄`pump_fees` case), since `pump_amm` has zero dependencies on `pump`'s or `pump_fees`'s clients.

**Not yet done**: build (`naclac build`/`naclac check`) and test. Given the amount of new surface (new `naclac-token` API, a brand-new cross-program CPI direction, 21-account struct), expect at least one real compile error on the first attempt — proceed through the same build/fix/retest cycle used for every other instruction in this codebase, not a single-shot assumption of correctness.

First real build pass found: 4 missing `/// SAFETY:` doc comments on plain `UncheckedAccount` fields (naclac requires one on every such field — fixed by adding them), and an `E0502` double-borrow on `close_account_signed`'s `destination`/`authority` both being `pool_authority` (fixed by cloning `UncheckedAccount` — it derives `Clone`, confirmed in `naclac-core/src/prelude.rs`, into a separate local before the mutable borrow). Also hit a **false-positive `unused_imports` warning** on `GLOBAL_CONFIG_SEED` (the only fully-literal, single-element `seeds = [...]` array in this file, paired with an explicit non-auto `bump` and a foreign `seeds::program`) — removing the import on the strength of that warning immediately produced a real `E0425` (`cannot find value in this scope`), proving the const genuinely is referenced in the macro-expanded code and the warning was wrong, not the earlier "harmless, safe to remove" read. Re-added the import. Root cause not yet investigated (didn't block progress, import restored); worth checking later whether this is the same literal-seed-resolution codegen path noted elsewhere in this doc, now shown to also mis-fire an `unused_imports` warning rather than just (as previously found) an incorrectly *used* one.

**Next**: `migrate` on the `pump-bonding-curve` side (spec already captured above) — CPIs into `create_pool` with `pool_authority` (a PDA, `[b"pool-authority", mint]` under `pump`) as the signed `creator`, `index=0`, `quote_mint=WSOL`, `base_amount_in`/`quote_amount_in` = the bonding curve's own `real_token_reserves`/`real_quote_reserves` at graduation. This is the last piece needed before `pump_fees::create_donation_fee_pda`'s graduated-mint path (the original goal of this whole doc) can be exercised end-to-end.

## `migrate`'s `UnbalancedInstruction`/remaining-accounts fix, `sync_native` Rent-slot fix, and `base_amount_in` bug found + fixed (2026-08-10) — done, migrate test passes end-to-end

Continuation of the `migrate.rs` build/test cycle above. Three distinct real bugs found and fixed, in order:

**1. `UnbalancedInstruction` on `pool_migration_fee`'s raw lamport funding.** Root cause (confirmed by reading `solana-program-runtime-4.1.2/src/cpi.rs`'s `cpi_common`/`update_callee_account` and `solana-transaction-context-4.1.2/src/transaction.rs`'s `push()` directly): a raw `sub_lamports`/`add_lamports` write is invisible to the runtime's own tracked lamport-delta bookkeeping until the *next* CPI's account list includes both the debited and credited accounts together — an unpaired raw credit is rejected as "unbalanced" the moment any subsequent CPI's reconciliation sees it alone. Confirmed the real program's own workaround by decoding a real `migrate` transaction's inner instructions (`reference/fee-tier-probe/src/bin/probe31.rs`, extended with `meta.inner_instructions` decoding): every real `CreateIdempotent`/`SyncNative` call inside `migrate` lists `bonding_curve` as an extra account it never functionally reads, purely so the runtime reconciles its debit alongside whichever credit it funded.

Fixed at the framework level (user's explicit call — "this is a framework... fix anything fixable now", rejected an inline per-instruction workaround): added general "remaining accounts on an inner CPI" support to `naclac-token`/`naclac-macros`:
- `naclac-token/src/associated_token.rs`: `create_idempotent_with_extra_accounts_signed` (+ `MAX_ATA_CREATE_EXTRA_ACCOUNTS = 4`), both non-pinocchio and pinocchio backends.
- `naclac-token/src/token.rs`: `sync_native_with_extra_accounts` (+ `MAX_SYNC_NATIVE_EXTRA_ACCOUNTS = 4`).
- `naclac-macros/src/instruction/parser.rs`: new `extra_accounts = [...]` field-level constraint.
- `naclac-macros/src/instruction/init_cpi.rs`: wires `extra_accounts` into the `associated_token::` `init_if_needed` codegen path, including a new `payer_signer_seeds_tokens` helper resolving a PDA payer's own `pda_seed`/`pda_bump` (only `PdaBump::Explicit` supported — panics on `PdaBump::Auto` since no caller currently needs it and naclac never runs an on-chain bump search).
- `naclac-core/src/error.rs`: `TooManyExtraAccounts = 29`.
- Scoped explicitly to associated-token `init_if_needed` only (per user: "you focus on only the program we are building"). **Still lacking `extra_accounts`/PDA-payer support** (documented for a separate AI/session to pick up, not started here): every other SPL Token/Token-2022 CPI wrapper in `naclac-token/src/token.rs` (transfer, mint_to, burn, close_account, approve, revoke, set_authority, freeze_account, thaw_account, initialize_account, initialize_mint), the strict (non-idempotent) `associated_token::create`/`create_signed`, and the `mint::`/`token::`/plain-PDA `init` code paths in `naclac-macros/src/instruction/init_cpi.rs`.

**2. `sync_native` `InvalidArgument`.** Root cause (confirmed by reading `pinocchio-token-0.6.0/src/instructions/sync_native.rs` directly): classic-Token `SyncNative`'s account list is strictly `[native_token (writable), rent_sysvar (readonly, optional)]` — slot 1 must specifically be the Rent sysvar, not an arbitrary padding account. Fixed by giving `sync_native_with_extra_accounts` an explicit required `rent_sysvar: CpiHandle<'_>` parameter (reserving slot 1), with `extra_accounts` starting at slot 2. `migrate.rs` gained a `rent: UncheckedAccount` field (`#[account(address = RENT_SYSVAR)]`); `RENT_SYSVAR: Address` added to `pump`'s own `constants.rs` (the pinocchio prelude's own `sysvars::rent::RENT_ID` is typed `pinocchio::Address`, not naclac's `Address`, so it can't back a naclac `#[account(address = X)]` constraint directly — a separate naclac-typed constant was needed regardless of this framework gap).

**3. Real bug: `migrate.rs` moved the wrong token quantity into the pool.** After fixes 1–2, the test hit `PumpAmmError::MathOverflow` because the test's graduated bonding curve has `real_token_reserves = 0` (full depletion at graduation, confirmed as *real, intended* behavior via `reference/fee-tier-probe/src/bin/probe35.rs` — a full-reserve buy against real, deployed `pump.so` succeeds and sets `complete = true` with `real_token_reserves` landing at exactly 0). But `reference/fee-tier-probe/src/bin/probe34.rs` had already proven real `pump_amm::create_pool` explicitly rejects `base_amount_in = 0` (`ZeroBaseAmount`, error 6001) — a contradiction, since `migrate.rs` was passing `bonding_curve.real_token_reserves` straight through as `base_amount_in`.

Resolved via `reference/fee-tier-probe/src/bin/probe36.rs` (extends `probe31`'s real-bytecode `migrate` harness to `real_token_reserves = 0`): real `migrate` does **not** use the `real_token_reserves` counter as the migrated token quantity at all. It transfers `associated_bonding_curve`'s actual token *balance* — which sits permanently above `real_token_reserves` by a fixed `token_total_supply - initial_real_token_reserves` amount (confirmed: with a 793.1T/1000T real/total split, `associated_bonding_curve` still held exactly 206.9T tokens at `real_token_reserves = 0`, and that exact figure landed in `pool_base_token_account` after a successful `create_pool` CPI, both via direct balance inspection and via decoding the CPI's own instruction data). This gap between `token_total_supply` and `initial_real_token_reserves` is tokens minted to the bonding curve's ATA up front but never counted in the tradeable/tracked counter — effectively pre-reserved for the eventual pool's base liquidity regardless of how depleted trading makes `real_token_reserves`. The quote/SOL side needed no fix — `probe36` confirmed `pool_quote_token_account`'s balance matches `bonding_curve.real_quote_reserves` exactly.

Fixed in `migrate.rs`: replaced the `bonding_curve.real_token_reserves` local with `let base_token_amount = ctx.accounts.associated_bonding_curve.amount();`, used in the base-side `transfer_signed` call, `create_pool`'s `base_amount_in`, and the `CompletePumpAmmMigrationEvent`'s `mint_amount` field. `pump_test.rs`'s `migrate_moves_bonding_curve_reserves_into_a_new_pump_amm_pool` assertion updated to expect `token_total_supply - full_amount` (206,900,000,000,000 in the test's own fixture) instead of the old, incorrect `full_amount` (793,100,000,000,000) expectation.

**Status: `naclac build && naclac test` passes clean, all 9 tests including `migrate_moves_bonding_curve_reserves_into_a_new_pump_amm_pool` green.** This closes out the `migrate` implementation — `pump_fees::create_donation_fee_pda`'s graduated-mint path (this doc's original goal) can now be exercised end-to-end against a real post-migration pool state.

## CU parity check + `create_pool` exact-match validation fixes (2026-08-10) — done

Compared real vs our own CU across the whole lifecycle using real-bytecode probes (`probe28` = real `buy`/`sell` at the same trade size as `pump_test.rs`; `probe29` = real `create`; `probe36`/`probe37` = real `migrate`+`create_pool` / standalone `create_pool`) against our own `naclac test` numbers. Ours is consistently 35–86% cheaper across every instruction (real `create` 102,345 vs ours ~66k; real `buy` 68,289 vs ours 14,770; real `sell` 64,213 vs ours 8,654; real `migrate`+`create_pool` 276,402 vs ours 142,236; real standalone `create_pool` 129,163 vs ours 70,869, all at identical inputs) — a consistent, structural gap, most plausibly Anchor's Borsh/discriminator dispatch overhead and a self-CPI `emit!` event convention on the real side vs naclac's zero-copy layouts and direct `sol_log_data` event emission, though the exact cause was not traced further (not requested).

**Real `create_pool` exact-match gap found and fixed**: our `pool_math::lp_bootstrap_amount` had no explicit input validation — a zero `base_amount_in` or `quote_amount_in`, or a too-small product, all fell through to an implicit `u128` underflow reported as the wrong error (`MathOverflow`). `probe37.rs` (new) empirically settled the real program's exact validation, confirmed via its own embedded Anchor error-log strings (`create_pool.rs:187`/`188`/`258` in the real source): `base_amount_in == 0` → `ZeroBaseAmount` (checked first, wins when both are zero), `quote_amount_in == 0` → `ZeroQuoteAmount` (checked second), and `isqrt(base_amount_in * quote_amount_in) < LP_BOOTSTRAP_WITHHELD` → `TooLittlePoolTokenLiquidity` — confirmed as a strict `<` boundary, not `<=` (`isqrt = 100` succeeds with `lp_minted = 0`; `isqrt = 1` fails; `isqrt = 101` succeeds with `lp_minted = 1`).

Fixed: `pump_amm/src/errors.rs` gained `ZeroBaseAmount`/`ZeroQuoteAmount`/`TooLittlePoolTokenLiquidity`; `pump_amm/src/systems/pool_math.rs`'s `lp_bootstrap_amount` now does explicit `require!` checks in the real program's exact order/boundaries before computing `lp_token_amount_out` via plain subtraction (no longer relying on `checked_sub` to double as validation). **Confirmed rebuilt/retested clean** — `pump_amm`'s full `naclac test` suite (including `create_pool_bootstraps_liquidity_and_mints_lp_tokens`) passes with these checks in place.

## `crank_donation_fee_pda`'s real amount-computation formula confirmed (2026-08-10/11) — probed, not yet implemented

The other instruction blocking full donation-relay integration (see "Still open" above). Real `pump_fees::crank_donation_fee_pda` (discriminator `[220, 10, 189, 167, 169, 17, 25, 69]`) sweeps a `DonationFeePda`'s accumulated WSOL, relaying it onward via a genuine CPI into `donation_relay::donate_pubkey_config_id_with_payer_v1` (confirmed by decoding a real transaction's inner instructions in `reference/fee-tier-probe/src/bin/probe38.rs`, then isolating the exact formula with `probe39.rs`, which independently varies `donation_fee_pda`'s lamports and `donation_fee_pda_ata`'s WSOL balance across 5 cases against real, deployed `pump_fees.so`/`donation_relay.so`).

**Confirmed formula**: `amount = donation_fee_pda_ata.balance + (donation_fee_pda.lamports - donation_fee_pda's own rent-exempt minimum)`. i.e. any lamports sitting on `donation_fee_pda` above what it needs for its own rent get swept and wrapped into the relayed WSOL amount, on top of whatever WSOL the ATA already held — the same "harvest a PDA's slack lamports into WSOL, alongside its normal balance" pattern already confirmed for `migrate`'s `pool_migration_fee`, and probably fed by the same real-world mechanism (donors/other flows depositing raw SOL directly at the `donation_fee_pda` address rather than always going through the ATA). `probe39`'s 5 cases (0/+3M/+7.591840M lamport excess crossed against two different ata balances, including a re-run of `probe38`'s own exact numbers as a cross-check) all matched this formula exactly, no residual error term.

**Real CPI shape** (from `probe38`'s decoded inner instructions): `crank_donation_fee_pda` first `SyncNative`s `donation_fee_pda_ata` (bringing its reported balance in line with actual lamports — note this happens *before* the excess-lamport sweep computed above, so the ATA's own already-synced balance plus the *separately* computed lamport-excess term together make up the final relayed `amount`, not a doubled-counted single sync), then CPIs into `donation_relay::donate_pubkey_config_id_with_payer_v1` with `donation_fee_pda` itself acting as both `from` (the donor, PDA-signed via `invoke_signed`) and implicitly the source of the swept lamports; `payer` for the CPI's own rent costs is the top-level `crank_donation_fee_pda` caller (permissionless — anyone can crank). `config_id` passed through is `donation_fee_pda.config_id` (decoded value matched exactly). `message` is `"{base_mint},{creator}"` (comma-joined, decoded from the real inner CPI's own instruction data — e.g. `"11157t3sqMV725NVRLrVQbAu98Jjfk1uCKehJnXXQs,1119DWteoLSdjvrT6g6L8C2PfDD2faiTQUpsjY2RiF"`).

**Not yet fully nailed down — verify before coding, don't assume**: `probe38`'s own decode of the relayed `credited_to: Option<Address>` field printed a value equal to the `pump_fees` program's own address, not `donation_fee_pda.creator` (which is what would make the most semantic sense, matching every other reward/attribution field in this codebase's `pump_fees` mirror). This could be a genuine real-program behavior (crediting the program itself, then handled some other way downstream) or a decode-offset bug in the probe (`Option<Address>`'s 1-byte discriminant prefix is easy to misalign by hand). Re-verify this one field specifically — e.g. add a print of the raw discriminant byte plus the surrounding bytes — before writing `credited_to` into `crank_donation_fee_pda.rs`.

**Also still needed before implementation**: the account list. `probe38`'s real transaction used real, already-existing `epoch_tracker`/`debouncer` PDAs under `donation_relay`'s own seeds (`[EPOCH_TRACKER_V1_SEED, config_id, mint]` / `[DEBOUNCER_V1_SEED, config_id, mint]` — the "guessed seed order" label in that probe's own printed pubkeys should be re-confirmed against `donation_relay`'s real, shipped component code, not re-guessed) plus `mint_whitelist`/`debouncer_ata`/`donation_relay_event_authority`/`donation_relay_program` itself, alongside `pump_fees`'s own `fee_program_global`/`donation_fee_pda`/`donation_fee_pda_ata`/`wsol_mint`. Full real account ordering for `crank_donation_fee_pda` itself should be read directly from a fresh `pump_fees.json` (not paraphrased here) before writing the `Accounts` struct.

**Next step**: write `pump_fees/programs/pump_fees/src/instructions/crank_donation_fee_pda.rs`, following the same iterative build/test/fix cycle used for every other instruction in this codebase — CPI into `donation_relay::donate_pubkey_config_id_with_payer_v1` signed by `donation_fee_pda`'s own seeds (`[DONATION_FEE_PDA_SEED, base_mint, config_id]`, already established in `create_donation_fee_pda.rs`), computing the relayed `amount` per the confirmed formula above.

### `crank_donation_fee_pda` open items resolved, instruction written (2026-08-11)

- **`credited_to`**: not a decode bug — re-reading our own already-built `DonatePubkeyConfigIdWithPayerV1Args` (`donation-relay/programs/donation_relay/src/instructions/donate_pubkey_config_id_with_payer_v1.rs`) confirmed the field is a mandatory `Address`, not `Option<Address>`, so `probe38`'s original no-discriminant decode was correct all along. The real value genuinely is `pump_fees`'s own program ID — crank-relayed donations attribute to the program itself, not `donation_fee_pda.creator`.
- **`tip_bps`**: re-ran `probe38` fresh this session against real, deployed `pump_fees.so`/`donation_relay.so` — confirmed `tip_bps = 0`. (Low-stakes either way: `tip_bps` only feeds the relayed event's cosmetic `tip` field in `donation_relay`'s own instruction body, never the actual transferred `amount`.) Same run also re-confirmed `message = "{base58(base_mint)},{base58(creator)}"` and the account list.
- **Base58 encoding gap**: `naclac` had zero base58 capability anywhere. Rather than add `five8` as a one-off `pump_fees` dependency, moved it into the framework — `naclac-core/src/base58.rs` (`encode_32(bytes: &[u8; 32], out: &mut [u8; 44]) -> u8`, thin wrapper over `five8::encode_32`), re-exported through `naclac-core`'s and `naclac-lang`'s preludes as `base58::encode_32`. `five8` was chosen over `bs58` after checking `Cargo.lock`: it's the actual base58 encoder used internally by Solana's own `solana-address`/`solana-hash`/`solana-keypair`/`solana-signature` crates (already resolved workspace-wide at v1.0.0), not just a generic third-party option.
- **Account list finalized**: real IDL's 17 accounts minus `event_authority`/`program` (pump_fees's own self-CPI event accounts, dead per naclac's `emit!` convention) and `donation_relay_event_authority` (`donation_relay`'s own self-CPI event account — dead for the same reason, confirmed via our own `donate_pubkey_config_id_with_payer_v1`'s account struct/CPI accounts struct having no such fields at all) = 14 real accounts, plus `base_mint`/`config_id` as explicit seed-material `UncheckedAccount` fields (naclac can't derive `donation_fee_pda`'s seeds from its own not-yet-loaded data), matching the same pattern already established in `create_donation_fee_pda.rs`.
- **Written**: `pump_fees/programs/pump_fees/src/instructions/crank_donation_fee_pda.rs`, registered in `instructions/mod.rs` and the `#[program]` block in `lib.rs`. Mirrors `pump_amm::migrate`'s exact raw-lamport-sweep + `sync_native_with_extra_accounts` pattern for the lamport-excess leg (`donation_fee_pda` as the one `extra_accounts` entry, reconciling its own `sub_lamports` against `donation_fee_pda_ata`'s `add_lamports`). `donation_fee_pda_ata` is a standard `init_if_needed`/`associated_token::` field (payer = real wallet `payer` signer, not a PDA, so no `extra_accounts`/PDA-payer complexity needed for its own creation). Signs the nested CPI via `donation_fee_pda`'s own seeds. Not yet built/tested — first `naclac build`/`naclac test` pass in `pump_fees` (and likely `donation-relay`, given the new cross-program client dependency) is expected to surface at least one real compile error, per this project's established pattern; proceed through the same iterative fix cycle used for every other instruction once that output comes back.
- Also fixed in passing (found while touching `lib.rs`, unrelated to this instruction): a pre-existing parameter-name typo in the `get_fees` `#[program]` wrapper (`trade_siamports` declared, `trade_size_lamports` referenced in the body) that would have failed to compile.

### Unrelated framework detour this session — fully resolved, noted only for continuity

A large detour happened while working on `migrate`'s `rent` field (needed a `RENT_SYSVAR`-equivalent constant in the framework): an attempt to add TypeScript-style "auto-resolve well-known account addresses" to `naclac-client`'s **offchain** Rust builder codegen (`naclac-client-gen/src/rust/instructions/offchain.rs`) went through several designs (chained per-account setters → single `.accounts({...})` struct call with `Option`/`Default` → an all-zero-address sentinel design that broke on `bonding_curve_v2`, a real account whose legitimate value *is* the all-zero address). **User's final, explicit decision: remove the auto-resolve feature entirely** — accounts stay plain, always-explicit `Address` fields in the generated `XxxAccounts` struct, matching how `naclac_client` already re-exports every well-known constant (`SYSTEM_PROGRAM_ID`, `TOKEN_PROGRAM_ID`, `RENT_SYSVAR_ID`, etc.) for direct zero-ceremony use at call sites. A `git checkout HEAD --` on the generator file during cleanup accidentally reverted further than intended (past an earlier, legitimate, uncommitted fix already in place before this detour started); recovered by reading `pump-fees`'s already-generated (never-rebuilt-since) client files, which still reflected the correct pre-detour generator output, and reconstructing the generator to match exactly, then stripping the address-auto-resolve part back out per the final decision above. Net effect on the actual generator now: unchanged from before this session except one real, needed fix — `generate_zero_copy_arg_bytes` is now used for instruction-arg serialization instead of a blind `bytemuck::bytes_of`, fixing a real bug where any instruction with a `String`/`Vec` arg (e.g. `pump::create`'s `name`/`symbol`/`uri`, `pump_fees`'s `user_id` fields) would fail to compile (`CreateIxArgs: NoUninit` not satisfied) once such an instruction was actually exercised. `pump-bonding-curve`/`pump-amm` both confirmed rebuilt/retested clean after this; `pump_fees`/`donation-relay` not yet rebuilt this session (last confirmed clean state predates this detour) — rebuild both before trusting their client output blindly.

### Three framework bugs found and fixed while building/testing `crank_donation_fee_pda` (2026-08-11)

1. **`naclac-macros` `#[instruction_args]` soundness bug (memory safety)**: the macro unconditionally derived `repr(C)`/`Copy`/`unsafe impl Pod` for any annotated struct and read it via `core::ptr::read_unaligned` straight off instruction data. For a struct with a `ZcString`/`ZcVec` field (a fat-pointer-shaped view type), this materializes a raw pointer value out of attacker-controlled bytes and later dereferences it — undefined behavior (crash or, worse, in-bounds-but-wrong-buffer read). Affected exactly one struct anywhere in the codebase: `donation_relay`'s `DonatePubkeyConfigIdWithPayerV1Args` (`message: ZcString`), never previously exercised since `donation_relay` had no Rust test. Fixed by adding a new `NaclacArgs` trait (`naclac-core/src/prelude.rs`, blanket-implemented for all `NaclacPod` types) and rewriting `#[instruction_args]` to detect dynamic fields (`type_classify::classify_dynamic`) and, when present, generate a real field-by-field `NaclacArgs::naclac_deserialize` impl instead of the unsafe Pod cast — zero behavior change for every existing Pod-only `#[instruction_args]` struct. This exact same raw-cast pattern existed in three separate places (`naclac-macros/src/program.rs`'s dispatch, `naclac-macros/src/accounts.rs`'s `#[instruction(args: X)]` seed-context parser, and the macro's own codegen) — all three needed the fix.
2. **`naclac-client-gen` typedef Copy/Pod-safety bug**: `types/typedefs.rs` unconditionally derived `Copy`/`repr(C)`/`unsafe impl bytemuck::Pod` for every generated client-side defined-type struct, without checking whether a field (or a nested `Defined`-type field) was actually Pod-safe. Fixed via a new recursive `is_type_pod` helper (`naclac-client-gen/src/rust/mod.rs`) that resolves through `Defined` references, gating the derive and the byte-serialization codegen (`generate_zero_copy_arg_bytes`/`write_field_bytes`) on it.
3. **`naclac-client-gen` typedef feature-unification naming collision**: `types/typedefs.rs` generated each defined struct under mutually-exclusive `#[cfg(feature = "offchain")]`/`#[cfg(not(feature = "offchain"))]` bodies sharing one name. Any crate reached both ways at once — e.g. `pump_fees` depends on `donation-relay-client` via `[dependencies]` (`cpi`) *and* `[dev-dependencies]` (`offchain`), which Cargo unifies onto one build — silently got only the `offchain`-shaped struct, handing on-chain CPI code the wrong type (surfaced as `E0308` type mismatches in `crank_donation_fee_pda.rs`). Fixed the same way `instructions/mod.rs` already handles this for ix-args structs: independent `feature = "cpi"`/`feature = "offchain"` gates plus a `Cpi`-suffixed name for the CPI variant, with a `#[cfg(all(feature = "cpi", not(feature = "offchain")))] pub type X = XCpi;` backward-compat alias so every existing single-mode caller (e.g. `pump::migrate`'s `pump_amm_client::types::CreatePoolArgs`) keeps working unchanged.

All three confirmed fixed via a clean `naclac build`/`naclac test` across `donation-relay` and `pump_fees`, with all 29 pre-existing `pump_fees` tests passing (zero regressions). `donation-relay` itself has no Rust test coverage of its own (only a `.test.ts`), so those 29 tests alone didn't prove the fixed `ZcString` path works at runtime — only that nothing else broke.

### `crank_donation_fee_pda` integration test written (2026-08-11) — not yet built/run

Added `crank_donation_fee_pda_sweeps_wsol_and_lamport_excess_via_real_cpi` to `pump_fees_test.rs` — the first test exercising this instruction, and the first Rust-level runtime proof (not just a clean build) that bug #1 above is actually closed: it drives a real `donation_relay.so` CPI carrying a `ZcString` message field through the fixed `#[instruction_args]`/`NaclacArgs` path. Real end-to-end setup via `setup_graduated_sharing_config` (bonding curve stays ungraduated — `complete = false` — since no `migrate` is called, matching `create_donation_fee_pda`'s only known real-world usage) + a real `create_donation_fee_pda` call; `fee_program_global` injected directly via a new `setup_fee_program_global_fixture` helper (bypasses `initialize_fee_program_global`, which would conflict with `setup_graduated_sharing_config`'s own real `pump::initialize` at the same `pump_global` PDA). WSOL ATA and lamport excess are injected fixtures (mirroring `fund_creator_fee_vaults`'s pattern), `donation_relay.so` loaded via a new `load_donation_relay_program` helper. Asserts the decoded `DonationFeePdaCranked` event, updated `donation_fee_pda` state, and — the actual proof the `ZcString` round-tripped — the debouncer's real WSOL ATA balance after the nested CPI's SPL transfer.

**Confirmed passing (2026-08-11)**: after two small assertion fixes (`event.creator` is `sharing_config_pda`, not the original creator wallet — `setup_graduated_sharing_config` itself reassigns `bonding_curve.creator` via a real `migrate_bonding_curve_creator` CPI; and a real gap found along the way, see below), `naclac test` in `pump_fees` passes all 30 tests including this one. This closes out this doc's original goal: `create_donation_fee_pda` and `crank_donation_fee_pda` are both implemented and tested, and the `#[instruction_args]`/`NaclacArgs` soundness fix now has real runtime coverage (not just a clean build) driving an actual `ZcString` through a live `donation_relay.so` CPI.

**Real gap found and fixed along the way**: asserting the crank's emitted `timestamp`/`last_crank_ts` surfaced that `NaclacProvider` (`naclac-client`) had no way to read or set litesvm's `Clock` sysvar — it silently defaults to `unix_timestamp = 0` and nothing advances it. Not a bug in `Clock::get()` itself (litesvm's own `set_sysvar`/`get_sysvar` support this fine, confirmed via the actual `litesvm` crate source at the version resolved in `Cargo.lock`), just a missing pass-through. Added `NaclacProvider::set_clock_unix_timestamp(&self, unix_timestamp: i64)` (litesvm-only, mirrors `set_account_lamports`'s existing style) so tests needing real on-chain timestamps aren't stuck asserting against 0 or skipping the check entirely.

### Remaining known gaps (not blocking, tracked for awareness)

- `donation_relay` still has no *direct* Rust integration test of its own (only a `.test.ts` and this indirect exercise via `pump_fees`'s CPI test) — low priority since the CPI path now has real coverage.
- `naclac-client-gen/src/rust/components.rs` has the same shared-name-across-mutually-exclusive-cfg pattern the typedefs naming-collision fix addressed, currently benign (see the framework-bugs section above for why) — not fixed, flagged only.
- Full field-by-field `BondingCurve`/`Global` expansion in `pump_fees` (cosmetic "match the real program's layout" ask) — still deprioritized, unrelated to correctness.

### CU comparison confirmed for `crank_donation_fee_pda` (2026-08-11)

Re-ran `probe38` (executes real, deployed `pump_fees.so`/`donation_relay.so` bytecode directly in litesvm, same measurement method our own tests use — not a replay of an already-executed mainnet tx's stored metadata) to check whether our ~41-48k CU crank was unexpectedly expensive. **Real program: 118,879 CU. Ours: ~41,854 CU** — ours is ~65% cheaper, consistent with the CU-parity table already in this doc for every other instruction (`create`/`buy`/`sell`/`migrate`+`create_pool`, all 35-86% cheaper on our side). Not a concern; no fix needed.

### Remaining-gaps items resolved (2026-08-12)

- **`naclac-client-gen/src/rust/components.rs` naming-collision fix**: applied the exact same fix as `types/typedefs.rs` (independent `feature = "cpi"`/`feature = "offchain"` gates, `Cpi`-suffixed struct name, `#[cfg(all(feature = "cpi", not(feature = "offchain")))] pub type X = XCpi;` backward-compat alias) instead of the old mutually-exclusive `offchain`/`not(offchain)` split. No hand-written on-chain code currently references a generated `_client::ComponentName` struct literal directly (grepped the whole `examples/` tree — confirmed empty), so this was a latent-risk fix, not an active bug, but now closed the same way `typedefs.rs` was.
- **`pump_fees`'s `Global` mirror completed**: was missing a trailing `bump: u8` field present on `pump-bonding-curve`'s real `Global`. Harmless in practice (`Account::try_from_mut`'s size check is `>=`, not exact, so the shorter mirror never actually broke anything), but now matches exactly per field-completeness request. `BondingCurve` and `Pool` mirrors were already confirmed byte-for-byte exact matches against their real owning programs — no changes needed there.
- **Buyback-fee-recipient-selection algorithm re-confirmed already done** (see "Still open" section above, now struck through) — this doc's own note was stale, not an actual gap.

Since `components.rs` is the shared generator for every program's client (`pump`, `pump-amm`, `donation-relay`, `pump-fees`), all four need `naclac build`/`naclac test` rerun to regenerate clients and confirm no regressions — not yet done as of this note.
