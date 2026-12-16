# Pump Bonding Curve Program — Open Questions (Scoped Pass)

> **Partially superseded.** Item #7 below ("today's scoped `Global`/
> `BondingCurve` are not the real, full-field accounts") is stale — `Global`
> was later expanded to the real 24-field layout and `BondingCurve` to the
> real field order (see `fees-07-donation-relay-progress.md`). The other
> items still reflect real, standing decisions.

Everything below was checked directly against existing framework/codebase precedent before implementation
started — none of it blocks starting. Kept as a record of what was verified and why, not a list of unknowns.

## 1. `migrate_bonding_curve_creator`'s missing signer account — RESOLVED (2026-08-06)

Per `bonding-curve-03-instructions.md`, the real instruction has no signer account, implying its authorization
comes from CPI-caller identity. Originally built without any check (deliberate, flagged gap — the only caller in
scope was our own `pump_fees::create_fee_sharing_config`, nothing adversarial was being tested yet). This left a
real hole: anyone could call `migrate_bonding_curve_creator` directly and reassign any bonding curve's `creator`
field, hijacking future creator fees.

**Fixed using an already-existing naclac primitive** (no new framework code needed — `naclac-macros` already
supports combining `signer` with `seeds`/`bump` on a plain `UncheckedAccount`, confirmed via
`naclac-macros/src/instruction/security.rs:196-203`, which generates a real `is_signer()` check, not just a
parsed-and-ignored flag): `pump` gained a new `pump_fees_authority` PDA (`[b"pump-fees-authority"]`) that
`migrate_bonding_curve_creator` requires as `#[account(signer, seeds = [...], seeds::program = PUMP_FEES_PROGRAM_ID, bump)]`
— since only `pump_fees` can ever produce a valid `invoke_signed` signature for a PDA seeded under its own
program ID, this is a complete proof-of-origin. `pump_fees::create_fee_sharing_config` was updated to pass this
account and CPI via `migrate_bonding_curve_creator_signed` (the CPI's own already-generated signed variant),
signing with `[PUMP_FEES_AUTHORITY_SEED, &[ctx.bumps.pump_fees_authority]]`.

**Also fixed the same day**, once the pattern was established: `distribute_creator_fees`/
`distribute_creator_fees_v2` (medium severity — fund-timing/griefing, not theft, since payout destinations are
fixed by `sharing_config`) now require the same `pump_fees_authority` signer (reused, not a new PDA, since it's
the same calling direction), signed by all four `pump_fees` callers
(`reset_fee_sharing_config[_v2]`/`update_fee_shares[_v2]`). `pump_fees::get_fees` (low severity, read-only) now
requires a new `pump`-owned `pump_authority` PDA (opposite calling direction — `pump` → `pump_fees` — so it
needed its own seed), signed by `buy.rs`/`sell.rs` via `systems/fee_cpi.rs::get_fees_via_cpi`.

## 2. `mint_authority` for the SPL mint `create` produces — RESOLVED (2026-08-06)

Real `pump::create` mints supply using a PDA (`mint_authority`, `[b"mint-authority"]`) as the SPL mint's
authority. This was originally reasoned to have "no in-scope behavioral effect" since `create` didn't mint
anything yet — that reasoning no longer applies: `create` was later extended to mint the full supply, and at
that point it briefly used `user` as a permanent mint authority instead (a real divergence, since it lets the
human `user` mint unlimited additional supply forever via a plain SPL Token call, breaking the bonding curve's
fixed-supply assumption). Fixed: `create.rs` now uses the real `mint_authority` PDA (`[b"mint-authority"]`,
matching real `pump` exactly), signed via `ctx.bumps.mint_authority` for the `mint_to` CPI.

## 3. ~~Exact field `reset_fee_sharing_config(_v2)` / `update_fee_shares(_v2)` read off `bonding_curve`~~ — RESOLVED

**Resolved 2026-07-31.** `pump_fees.json`'s account entries for all four instructions show `bonding_curve` with no
`relations` array at all — `pump_fees` itself never reads any of its fields directly, it's only passed through so
the inner `pump::distribute_creator_fees(_v2)` CPI can re-derive `creator_vault` from `bonding_curve.creator` on
`pump`'s own side (confirmed via `pump.json`'s real `distribute_creator_fees` account list: `creator_vault`'s PDA
seeds are `[b"creator-vault", bonding_curve.creator]`, an `account`-kind seed reading that field directly — see
`bonding-curve-03-instructions.md` #4/#5). No `pump`-side behavior depends on this; it only affects how the
`pump_fees`-side instructions are implemented, which is why this was originally deferred here.

## 4. Does `init` zero-initialize the rest of `Global` automatically?

Resolved by existing precedent: `pump_fees::initialize_buyback`'s own comment states plainly that "a freshly
`init`'d account is already all-zero, so there's nothing to write here" for exactly this situation (leaving
non-explicitly-set fields at their zero default). Same applies to `Global`'s fields beyond `initialized`/
`authority` — no explicit zeroing code needed.

## 5. Bump handling for `bonding_curve`'s runtime-derived seeds (`[b"bonding-curve", mint]`)

Resolved by existing precedent: `pump_fees::create_social_fee_pda`/`initialize_buyback` already establish the
pattern for any PDA whose seeds include a runtime (non-literal) component — the instruction takes an explicit
`<name>_bump: u8` argument, the client computes it off-chain, and `#[account(seeds = [...], bump = <name>_bump)]`
verifies it on-chain via `create_program_address` (naclac bans on-chain `find_program_address` outright). Same
pattern applies directly to `bonding_curve`'s `create`/`migrate_bonding_curve_creator` accounts — nothing new.

## 6. Can naclac create a brand-new (non-PDA, keypair-signed) SPL mint via CPI, not just reference an existing one?

`create`'s `mint` account is a fresh keypair (`signer`), not a PDA — needs actual on-chain mint creation, not
just an already-existing `Account<Mint>` reference. Resolved by existing precedent:
`tests/token/programs/token/src/instructions/create_mint.rs` already does exactly this —
`#[account(init, mint::decimals = ..., mint::authority = ...)]`, routed through `init_cpi.rs`'s real CPI-based
mint creation, backed by `naclac_token::token::initialize_mint_signed` (a genuine `InitializeMint2` CPI wrapper,
`naclac-token/src/token.rs:797`). Directly reusable for `create`'s mint account.

## 7. Today's scoped `Global`/`BondingCurve` are not the real, full-field accounts — devnet implications — RESOLVED (2026-08-19)

`Global` currently only has `initialized`/`authority`/`bump` (not the real ~24 fields); `BondingCurve` has the
real field order but most fields are zero-init only. This is fine for litesvm tests — state resets every run, so
`initialize` is always a fresh call. It is **not** fine to treat as final on devnet: `initialize` can only
succeed once per deployment (it's a singleton `init` PDA — a second call fails because the account already
exists), so an account created now is allocated at only today's small size. Growing it to the real field set
later requires either reallocating it first or closing and recreating it — it can't just gain fields in place.

This mirrors the real program's own approach, not a workaround: `extend_account` is one of the ~32 out-of-scope
instructions in `bonding-curve-01-overview.md`'s full list, i.e. real `pump` also grows its accounts over time
via realloc rather than allocating full size on day one. `pump_fees::extend_fee_config` already establishes the
realloc pattern in this framework for the same reason.

**Resolved 2026-08-19** — `extend_account` was built, and along the way it drove two new naclac-macros-level
framework features (not `pump`-specific):

- **`naclac-core::realloc::resize_with_rent`** — the rent/CPI resize primitive, shared between the existing
  `#[account(realloc = <expr>, realloc::payer = ...)]` constraint and manual calls, so the two paths can't drift
  apart. Early-returns as a no-op when the account is already the target size.
- **`realloc::any_of = [Type, ...]`** — a new constraint form for accounts whose runtime type isn't known until
  the discriminator is read (raw `UncheckedAccount`, never a typed `Account<T>` — a still-undersized account fails
  `Account<T>`'s own size check before the constraint or body ever runs, confirmed empirically). Generates the
  discriminator match itself; no user-authored expression, matching this codebase's stance against arbitrary code
  in constraint attributes.
- **`realloc::grow_only = true`** — closes a real permissionless-rent-theft gap: `any_of` has no dedicated
  authority account (any signer may call it against any account it matches, deliberately, to match the real
  program), so an unrestricted shrink would let any caller collect the freed rent via `realloc::payer` from an
  account they don't own, the moment any listed type's compiled size ever decreases. `grow_only` clamps the
  computed size to never go below the account's current length. Confirmed via live probes against the real,
  deployed pump.fun binary (`reference/fee-tier-probe/src/bin/probe_extend_account.rs` and
  `probe_extend_account_shrink.rs`, both run against real mainnet `pump.so` in LiteSVM, no real funds/network) that
  the real program behaves identically: permissionless (a stranger successfully grew someone else's real
  `UserVolumeAccumulator`) and grow-only by construction (an oversized `Global`/`UserVolumeAccumulator` both left
  untouched, logged "Account already has more than N bytes" rather than shrinking).
- **`realloc::payer` is now a required, compile-time-enforced companion** of `realloc = <expr>` /
  `realloc::any_of = [...]` — omitting it used to silently construct no `ReallocConfig` at all (space expression,
  `grow_only`, everything, silently dropped), the same class of gap `init`-without-`payer` had before its own
  guard (see #1/#2 above for the established pattern of fixing these).

`extend_account.rs` uses `realloc::any_of = [Global, BondingCurve, SharingConfig, GlobalVolumeAccumulator,
UserVolumeAccumulator]` with `realloc::grow_only = true`, `realloc::payer = user` — covers every component `pump`
owns. Verified: `programs/pump/tests/extend_account_test.rs` (LiteSVM, real fixtures captured off devnet via
`capture_devnet_fixtures.rs`, plus a closed-loop test that genuinely shrank `BondingCurve::_reserved_trailing`
and rebuilt to prove `grow_only` refuses a real post-shrink account, not just a synthetic stand-in); a full
`pump_lifecycle_test.rs` run against real devnet (real `Global` grew 1064→1096 bytes as its first instruction,
rest of the lifecycle — `initialize`, `create`/`create_v2`, `buy`/`sell`/`buy_v2`/`sell_v2` — completed
successfully afterward).

**Decision superseded**: `extend_account` is live and proven, so devnet `Global`/other component instances no
longer need to be treated as disposable — this instruction is exactly the intended path to grow them in place
when their compiled layout changes, matching the real `pump` program's own approach.

## 8. `naclac-client-gen`'s `cpi`/`offchain` feature ambiguity under Cargo feature unification — RESOLVED (2026-08-21)

`pump_lifecycle_test.rs`'s `CLUSTER` was switched to `"litesvm"` to verify the whole framework works identically
on litesvm, not just devnet (the actual point of this file — see its own module doc comment). That surfaced a
real, framework-level bug, not a `pump`-specific one: `pump/Cargo.toml` depends on `pump-amm-client`/
`pump-fees-client` with the `cpi` feature (for real on-chain CPI calls in `migrate.rs`/`migrate_v2.rs`/
`fee_cpi.rs`), and — once the litesvm-mode `pump_amm::GlobalConfig` bootstrap needed for `migrate_v2` to work on
litesvm was added — also as a `[dev-dependencies]` entry with the `offchain` feature (to call `build_create_config`/
`build_toggle_boost` from the test itself). Cargo unifies a package's features across `[dependencies]` and
`[dev-dependencies]` for a single `cargo test` build, so both crates ended up compiled with `cpi` and `offchain`
active simultaneously.

`naclac-client-gen`'s generated `typedefs.rs`/`components.rs`/`events.rs`/`constants.rs` assumed `cpi` and
`offchain` were mutually exclusive: several items (`CreatePoolArgs`, `Fees`, event structs, `PROGRAM_ID`) were
emitted as a single shared name, cfg-gated `feature = "offchain"` vs `not(feature = "offchain"))` (or, for
per-type structs, a plain-name-to-`XCpi`-alias gated `all(cpi, not(offchain))`). Under unification the `not(...)`
side of every such pair goes false, so the plain name silently resolves to the *offchain* flavor even in code that
needs the cpi one — no duplicate-definition error, just a wrong type days later. Confirmed empirically (not
guessed): reproduced via the exact compile errors (`expected CreatePoolArgsCpi, found CreatePoolArgs`, etc.),
traced to the generator source, fixed at the generator level rather than worked around locally.

**Fix**: every such item in `naclac-client-gen` (`types/typedefs.rs`, `components.rs`, `types/events.rs`,
`types/constants.rs`) now always emits two independently named, independently gated definitions — bare name under
`feature = "offchain"`, `X`-suffixed (`XCpi` for types/events, `X_CPI` for constants) under `feature = "cpi"` —
never an alias between them. This mirrors the pattern `instructions/mod.rs` already used correctly (`{Ix}IxArgs`/
`{Ix}CpiIxArgs`) and what `crank_donation_fee_pda.rs` was already hand-written to expect
(`DonatePubkeyConfigIdWithPayerV1ArgsCpi`) before this fix touched anything. Every hand-written on-chain consumer
across the repo that relied on the now-removed alias was found via repo-wide grep and updated to the explicit
`Cpi`-suffixed name: `pump/src/instructions/migrate.rs`, `migrate_v2.rs` (`CreatePoolArgs` →
`CreatePoolArgsCpi`), `pump/src/systems/fee_cpi.rs` (`Fees` → `FeesCpi`, imported as `Fees` locally so the rest
of that file is unchanged). No other hand-written file in the repo referenced an affected ambiguous name (verified
by grep, not assumed).

**Also added** (`pump_lifecycle_test.rs`): litesvm now loads `pump_amm.so` in `setup()` and, in `full_lifecycle`
(gated `provider.cluster == RpcCluster::Litesvm`, never touching the real-cluster path), bootstraps
`pump_amm::GlobalConfig` itself via `create_config` + `toggle_boost(true)` before `migrate_v2` — litesvm has no
state shared with a separate `pump_amm_lifecycle_test.rs` run, unlike a real cluster where that file's own
`ensure_global_config` is assumed to have run first. `ensure_fee_config_fixture`'s litesvm branch also now
populates `stable_fee_tiers` (previously only `fee_tiers`), matching what `pump_fees_lifecycle_test.rs` populates
for real on devnet — needed because non-SOL-quote trades (`is_new_quote_mint = true`) read `stable_fee_tiers`.

**Status**: `full_lifecycle` confirmed passing end-to-end on **both** litesvm and real devnet (`test full_lifecycle
... ok` on each, `CLUSTER` flipped and rerun). Devnet run went all the way through the real `migrate_v2` CPI into
the actual deployed `pump_amm` program with no fixture injection. Closes out the original ask: the same code now
works identically regardless of which provider `CLUSTER` is set to.

## 9. Admin instructions — in progress (started 2026-08-21)

Restructured `programs/pump/src/instructions/` to hold an `admin/` subfolder (verified safe first: naclac-syn's
instruction discovery recursively walks the whole `src/` tree with no flat-path assumption, and matches purely by
function name — not by qualified path — so nesting doesn't affect IDL generation or discriminators; confirmed by
reading `naclac-syn/src/lib.rs`/`instruction.rs` directly, not assumed). `lib.rs` needed zero changes: it only
ever does `use instructions::*;`, and each level's `pub mod x; pub use x::*;` chain keeps that glob resolving the
same bare names regardless of nesting depth. `admin_set_creator.rs`/`add_quote_mint.rs`/etc. moved into `admin/`
first as the initial 5, `naclac build` confirmed clean before any new instruction work started.

**Real full instruction inventory** (`bonding-curve-01-overview.md`'s own "~35" list, recounted exactly: **40**
real instructions). 19 already matched real names before this session; `set_buyback_fee_recipients` doesn't match
any real name in that list (the real list has `update_buyback_config` instead — not yet confirmed whether these
are the same instruction under a different name or genuinely two separate ones; still open).

**Implemented this session** (all in `instructions/admin/`, real discriminators/events verified against
`pump-public-docs/idl/pump.json` before writing, not guessed):

- `update_global_authority` — real event `UpdateGlobalAuthorityEvent{global, authority, new_authority, timestamp}`
  added to `events.rs`. `new_authority` is a bare `UncheckedAccount` (its address is the new value, not an arg — matches
  real IDL exactly, no `args` at all for this instruction).
- `admin_set_creator` — gated on `Global.admin_set_creator_authority` (**not** `Global.authority` — the real doc
  comment confirms this is deliberate: "Allows `Global::admin_set_creator_authority` to override the bonding
  curve creator"). This is the first instruction in the codebase to check an authority field other than
  `Global.authority`, which is why `PumpError::NotAuthorized`'s doc comment (`errors.rs`) was widened from
  "Signer does not match the global authority" to the generic wording real error 6000 actually has ("The given
  account is not authorized to execute this instruction") — it was already too narrow the moment a second
  authority field needed reusing it. Real event `AdminSetCreatorEvent` added to `events.rs`.
- `toggle_create_v2` / `toggle_mayhem_mode` / `toggle_cashback_enabled` — straightforward `Bool` flag flips onto
  `Global.create_v2_enabled`/`mayhem_mode_enabled`/`is_cashback_enabled` (all three fields already existed).
  Confirmed via the real IDL's full 23-event list that none of the three (nor `update_buyback_config`) has a
  dedicated real event — matches this codebase's existing no-event precedent for `add_quote_mint`/
  `remove_quote_mint`, so none of these three emit one either.

**Flagged, not implemented — genuine unresolved gaps, not guessed past**:

- **`admin_set_idl_authority`** — real accounts include `idl_account`/`program_signer`, tied to Anchor's on-chain
  IDL-buffer-account mechanism (itself built on the BPF Loader Upgradeable's `ProgramData` PDA convention). Naclac
  has no on-chain IDL-account concept at all — its own IDL is a purely off-chain build-time JSON artifact
  (`naclac-idl`), never stored on-chain. Confirmed via repo-wide grep for `program_signer`/`IdlAccount`/
  `ProgramData` — no hits anywhere in naclac itself. This isn't a missing feature to build; it manages state this
  framework's model doesn't have an equivalent for. Needs a decision, not an implementation.
- **`admin_update_token_incentives`** — account/arg shape maps cleanly onto `GlobalVolumeAccumulator`'s existing
  fields (`start_time`/`end_time`/`seconds_in_a_day`/`mint`/`total_token_supply: [u64; 30]`, day-indexed), but the
  real program has 5 dedicated validation errors for this instruction (`EndTimeBeforeCurrentDay`,
  `SupplyUpdateForFinishedRange`, `DayIndexAfterEndIndex`, `DayInActiveRange`, `InvalidIncentiveMint`), all with
  `msg: undefined` in the real IDL (undocumented) and never probed in this repo. Implementing without knowing their
  real trigger conditions risks compiling code that silently diverges from real behavior on edge cases. Needs a
  probe against real `pump.so` before writing this one.
- **`set_creator`** / **`set_metaplex_creator`** — linked pair, same missing capability. `set_creator`'s own real
  doc comment says it sets the creator "from Metaplex metadata **or** input argument" (implying a branch on some
  sentinel value, never confirmed), and `set_metaplex_creator`'s entire purpose (per its own doc comment) is
  reading Metaplex metadata's creator back out. This program currently only ever *creates* Metaplex metadata
  (`create.rs`/`create_v2.rs`), never reads/deserializes it back — no existing precedent to build on. No probe
  exists for either instruction's exact branching/parsing logic.
- **`set_reserved_fee_recipients`** — real event emits `reserved_fee_recipient` + `reserved_fee_recipients[7]`
  (both already exist as `Global` fields), but the instruction's only arg is `whitelist_pda: pubkey` — no account
  or arg obviously supplies those addresses. Structurally similar to `set_params`'s own `remaining_accounts[0]`/
  `remaining_accounts[1..8]` → `fee_recipient`/`fee_recipients[7]` convention (confirmed there via `probe21.rs`),
  and now also to `update_buyback_config`'s own confirmed `remaining_accounts[0..8]` convention (see below) — that
  probe's own rejection error, `WrongBuybackFeeRecipientsCount`, was thrown from a source file named
  `set_reserved_fee_recipients.rs` in the real program, suggesting the two share implementation. Suggestive, not
  proof — no dedicated probe of `set_reserved_fee_recipients` itself exists yet, so this is still not implemented
  on inference alone.

### `update_buyback_config` — RESOLVED (2026-08-22)

Real arg is `Option<u64>` (`buyback_basis_points`), `Global.buyback_basis_points` is a plain `u64` — what `None`
means (leave unchanged vs. reset to 0) wasn't confirmed anywhere, and the real instruction wasn't even known to
touch `buyback_fee_recipients` at all going in. Resolved via two real mainnet transactions (decoded directly with
`getTransaction`, not Solscan's rendered UI) plus a new local probe run against the real deployed `pump.so`
(`reference/fee-tier-probe/src/bin/probe65.rs`, 5 sequential calls against one litesvm-injected `Global`):

- Confirmed the real discriminator `[251,224,171,146,160,26,113,233]` and that `Some(u64)` uses standard Borsh
  `Option<u64>` encoding (1-byte tag + 8-byte LE value) — both already visible in the raw transaction data.
- **New finding neither the real IDL nor any prior investigation showed**: one of the two real transactions had
  12 accounts in its `UpdateBuybackConfig` inner instruction, not the 4 the real IDL declares — 8 extra, read-only,
  non-signer bare pubkeys. The probe confirmed exactly what these are: `remaining_accounts`, optionally 0 or 8,
  writing `Global.buyback_fee_recipients[8]` when 8 are given (any other count is rejected with the real
  `WrongBuybackFeeRecipientsCount` error, confirmed live). This resolves the earlier flagged naming mismatch too
  — this project's own `set_buyback_fee_recipients` never had a real counterpart because the real protocol folds
  recipient management into `update_buyback_config` instead of a separate instruction.
- `buyback_basis_points: None` **leaves `Global.buyback_basis_points` unchanged** — confirmed directly (set to
  7777, then called with `None`, stayed 7777) — not the "reset to 0" alternative.
- The 8 `remaining_accounts` get **no owner/seeds/rent-exemption check** at this instruction (unlike `set_params`'s
  own `fee_recipients`, which does enforce rent-exemption) — the probe's marker accounts were never funded or
  created at all and the calls still succeeded.
- The recipients-update is independent of `buyback_basis_points`'s own `Some`/`None` — confirmed via a `None` +
  8-accounts call that still replaced `buyback_fee_recipients`.

**Security follow-up, also resolved (2026-08-22, `probe66.rs`)**: does real `pump.so` independently verify
`buyback_fee_recipient` at trade time (`buy_v2`/`sell`), the way this project's own `buy_v2.rs` does via a
`seeds = [BUYBACK_VAULT_SEED, &[index]]` constraint? **No** — confirmed empirically, not assumed from the real
IDL's silence (the IDL shows no `pda`/`seeds`/`relations` on `buyback_fee_recipient` at all, but that alone
doesn't prove no internal check exists; a hand-written `require!()` wouldn't show up in the IDL either). Method:
fetched the real, currently-deployed `Global` from mainnet, locally patched only `buyback_fee_recipients[0]` to a
freshly generated address with zero prior association with anything, then ran a real `sell` against the actual
`pump.so` bytecode with that address as `buyback_fee_recipient`. Result: real fee lamports landed in it
(`before=1000000000 after=1000003320`), no rejection. So on real mainnet, whoever controls `global.authority`
can redirect buyback fees to any wallet with nothing but the admin signer check standing in the way — this
project's own `buy_v2.rs`/`sell.rs` seeds constraint is a deliberate improvement over real behavior, not
something to weaken to match it.

Given that, `update_buyback_config` was hardened further, deliberately diverging from real `pump.so`: it now
verifies each of the 8 `remaining_accounts` (when present) against the real `pump_fees::BuybackVault` PDA
derivation before accepting them, rejecting anything else with `PumpError::InvalidBuybackFeeRecipient`. New arg
`buyback_vault_bumps: [u8; 8]` (caller-supplied, naclac bans on-chain `find_program_address`).

**Real framework gap found and fixed while building this check, not worked around**: verifying an arbitrary
`UncheckedAccount` (one of `ctx.remaining_accounts`) against a PDA had no first-class naclac primitive — the hash-and-
compare formula only existed twice, duplicated: once hand-inlined in `naclac-macros`' generated code for the
declarative `#[account(seeds=...,bump=...)]` constraint (only reachable for a *named* struct field, not a
`remaining_accounts` entry), and once again in `naclac-token::associated_token::derive_ata_address` (ATA-specific).
Fixed at the framework level: added `naclac_core::prelude::derive_program_address(seeds, bump, program_id) ->
Address` — the one canonical implementation, exported through `naclac_lang::prelude` so any program can call it
directly. Both existing call sites refactored to delegate to it instead of each hashing independently
(`derive_ata_address`; `naclac-macros/src/instruction/security.rs`'s generated seeds-constraint code). Zero
behavior change — same hashv/`sol_sha256` formula, same input order, both pinocchio/non-pinocchio branches
preserved exactly.

**Implemented**: `set_buyback_fee_recipients.rs` deleted; `update_buyback_config.rs` added in its place
(`instructions/admin/`), taking over recipient management too, plus the vault-PDA verification above. New
`PumpError::WrongBuybackFeeRecipientsCount`/`InvalidBuybackFeeRecipient` (the latter reused from its existing
trade-time-check role in `buy_v2.rs`/`sell.rs`/etc.). Every test call site across `pump_test.rs`/
`pump_lifecycle_test.rs` updated (imports, the two dedicated unit tests renamed/rewritten, `setup_tradeable_bonding_curve`/
`ensure_buyback_vaults`'s shared setup call sites, all now also passing real vault bumps), plus two new tests
covering behavior this repo had never exercised before: the exactly-0-or-8 rejection and `None`-leaves-unchanged.

### Second real framework bug found while testing `update_buyback_config` — RESOLVED (2026-08-22)

After the `derive_program_address` fix above, `update_buyback_config`'s new PDA-verification check failed all 9
tests exercising it in litesvm (all `Custom(6012)` = `InvalidBuybackFeeRecipient`), while the equivalent devnet
flow passed. Root cause traced to `naclac-client-gen/src/rust/mod.rs`, not the instruction itself — a genuine
offchain-client-side arg-serialization bug affecting every `Option<T>` instruction arg in the framework, not just
this one:

- `is_type_pod` (decides whether an arg/struct-field's Rust type can be blob-cast via `bytemuck::bytes_of` rather
  than serialized field-by-field) treated `Option<T>` as pass-through to `T`'s own pod-ness, on the reasoning that
  "does this type ever contain a String/Vec". That's the wrong question for `Option<T>`: `NaclacPod`'s `Option<T>`
  impl (`naclac-core/src/prelude.rs`) defines its own wire format (1-byte tag + `T::naclac_size()` bytes, always
  `1 + T::naclac_size()` total regardless of the tag) that does not match whatever in-memory layout the compiler
  picks for a native `Option<T>` value. Blob-casting it sent the wrong bytes.
- This fed two consumers, both wrong for the same reason: `is_pod_only_args`'s whole-args-struct blob-cast fast
  path (`generate_zero_copy_arg_bytes`), and the "safe" per-field fallback (`write_field_bytes`/
  `classify_arg_wire_kind`), which had no `option` case at all and fell through to the generic Pod branch — a raw
  `bytemuck::bytes_of` on just that field. Neither path was actually safe for `Option<T>`.
- It "worked" for the *original* `update_buyback_config(buyback_basis_points: Option<u64>)` — the only/last arg —
  because trailing unread bytes from an oversized native blob are harmless when nothing follows. It broke the
  moment a second arg (`buyback_vault_bumps: [u8; 8]`) was added after it, since the actual consumed byte length
  disagreed between the offchain encoder and the onchain per-arg sequential parser (`NaclacArgs::naclac_deserialize`,
  confirmed via `naclac-macros/src/program.rs` to always read args in order, never as one blob).
- Audited every other `NaclacPod` impl to confirm `Option<T>` is the *only* type with this problem: the blanket
  primitive impl, `[u8; N]`, and `Span<T>` (explicitly `naclac_size() = 0`, already excluded via the existing
  `Vec`/`String` exclusions) all use the type's native memory layout as-is as the wire format, by construction —
  no divergence possible.
- Also found, while auditing `is_type_pod`'s other consumer (`types/typedefs.rs`): a defined struct with an
  `Option<T>` field was, before this fix, getting `unsafe impl bytemuck::Pod`/`Zeroable` generated for it — not
  just a wire-format bug but genuine undefined behavior, since not every byte pattern is a valid `Option<T>`
  discriminant per Rust's actual enum layout. Fixed for free by the same change (no separate edit needed).
- Confirmed `Option<T>` can only ever wrap a `NaclacPod`-leaf `T` in this framework (the blanket impl requires
  `T: NaclacPod`, and there is no `NaclacPod` derive for structs) — so `size_of::<T>() == T::naclac_size()` always
  holds and a direct `bytemuck` cast (tag byte + `T`'s bytes, zero-padded to `size_of::<T>()` for `None` so
  offsets stay aligned for any args after it) is exactly correct, not a narrowed special case.
- Checked for a parallel issue elsewhere: on-chain component/account layouts (`components.rs`) don't support
  `Option<T>` fields at all (accounts are read via a single raw `bytemuck` cast of the whole struct, which
  couldn't accommodate a variable-tag field either way) — this bug was only ever reachable through instruction
  args. The TypeScript generator (`typescript/`) has no parallel Pod/blob-cast fast path at all — it only maps
  IDL types to TS type names, so it was never affected.

**Fix**: `is_type_pod` now returns `false` unconditionally for any `option`-wrapped type (never eligible for a
blob-cast, at any nesting level). Added `ArgWireKind::OptionPod` and a `write_field_bytes` case for it: writes a
1-byte Some/None tag, then either `T`'s own bytes (`Some`) or `size_of::<T>()` zero bytes (`None`) — matching
`NaclacPod`'s read-side format exactly. **Confirmed by the user's own rebuild (2026-08-22)**: `naclac test` — no
warnings/errors, all 17 tests pass including all 4 `update_buyback_config_*` tests that were previously failing.

### `set_reserved_fee_recipients` — RESOLVED (2026-08-22)

Real IDL's only declared arg is `whitelist_pda: pubkey`; only declared accounts are `global(mut)`,
`authority(signer, relations=[global])`, `event_authority`, `program` — nothing that could directly supply
`Global.reserved_fee_recipient`/`reserved_fee_recipients[7]`. But the real `ReservedFeeRecipientsEvent` type (in
the real IDL's `types`, and separately declared in `events` with discriminator `[43,188,250,18,221,75,187,95]`)
has fields `reserved_fee_recipient: pubkey` / `reserved_fee_recipients: [pubkey; 7]` — not `whitelist_pda` at all.
Resolved via a new probe against real deployed `pump.so`
(`reference/fee-tier-probe/src/bin/probe68.rs`), following the exact same undocumented-`remaining_accounts`
pattern `probe21.rs` found for `set_params` (`fee_recipient`/`fee_recipients[7]`) and `probe65.rs` found for
`update_buyback_config` (`buyback_fee_recipients[8]`):

- `whitelist_pda` stores literally into `Global.whitelist_pda` — confirmed.
- Exactly 8 `remaining_accounts` required (`NotEnoughRemainingAccounts`, 6027, otherwise) — confirmed for 0, 7,
  and 3 accounts, all rejected the same way.
- Each of the 8 must be rent-exempt (`ConstraintRentExempt`, 2005) — confirmed via the real error naming the
  failing account `reserved_fee_recipients[0]`, revealing the real accounts-struct field name too.
- `remaining_accounts[0]` -> `Global.reserved_fee_recipient`, `remaining_accounts[1..8]` ->
  `Global.reserved_fee_recipients[7]` — confirmed directly off the post-call account bytes, exactly mirroring
  `set_params`'s own 1+7 split. No PDA/seeds derivation involved anywhere in this instruction.

**Implemented**: `set_reserved_fee_recipients.rs` added to `instructions/admin/`, mirroring `set_params.rs`'s
structure. New `ReservedFeeRecipientsEvent` added to `events.rs` matching the real type exactly (emitted with the
same three values just written to `Global`, since the real IDL declares an emitter-less event only this
instruction plausibly owns). No new error variants needed — reuses `PumpError::NotEnoughRemainingAccounts`/
`FeeRecipientNotRentExempt`.

**Framework idiom change, going forward only (not retrofitted)**: this is the first instruction in the pump
program to use naclac's declarative relation-check mechanism (`#[account(authority = authority @
PumpError::NotAuthorized)]` on `global`, checking `global.authority == authority.address()`) instead of a manual
`require!()` in the instruction body. Confirmed via `naclac-macros/src/instruction/security.rs`'s
`generate_relational_checks` and real, tested usage in `tests/accounts-constraints/` (`related_vault.rs`,
`related_vault_custom_error.rs`) that this is a genuine, working framework feature — not previously used anywhere
in this pump program simply because earlier admin instructions were each modeled off the prior one, and none had
reconsidered it. Per explicit user direction: use the declarative form for new admin instructions from here on;
existing ones (`set_params.rs`, the `toggle_*` instructions, `update_buyback_config.rs`, etc.) keep their manual
`require!()` checks as-is, not retrofitted.

### `admin_update_token_incentives` — DEFERRED, likely dead instruction (2026-08-22)

User searched Solscan's transaction history for real pump.so (discriminator `[209,11,115,87,213,23,124,204]`) and
found **zero real transactions ever** — not one successful call, not one failed one. Combined with the 5
undocumented validation errors (`EndTimeBeforeCurrentDay`, `SupplyUpdateForFinishedRange`, `DayIndexAfterEndIndex`,
`DayInActiveRange`, `InvalidIncentiveMint`) that have never fired on real mainnet either, there is no real-world
usage anywhere to ground an implementation against — probing it would mean guessing at 5 unknown validation
conditions with no anchor point, which is exactly the kind of unverified implementation this project's rules
forbid. Deferred indefinitely, not implemented. If real usage ever surfaces (a future mainnet tx), revisit then.

### `set_creator` / `set_metaplex_creator` — investigation in progress (2026-08-22)

Real Metaplex `Metadata`/`Key`/`Creator` struct layout confirmed directly from the pinned `mpl-token-metadata`
crate source (`5.1.2-alpha.2`, matching `reference/pump-rust-client/Cargo.lock`), fetched from the real GitHub tag
`mpl-token-metadata-v5.1.2-alpha.2` via `gh api` — not guessed from general Metaplex knowledge. `key(Key enum,
MetadataV1=4), update_authority(32), mint(32), name(String), symbol(String), uri(String),
seller_fee_basis_points(u16), creators(Option<Vec<Creator>>), primary_sale_happened(bool), is_mutable(bool),
edition_nonce(Option<u8>), token_standard/collection/uses/collection_details/programmable_config (all Option,
left `None` in every probe account since only `creators` is plausibly relevant here)`.
`Creator { address: Pubkey(32), verified: bool(1), share: u8(1) }`.

Real transactions decoded directly via `getTransaction` (not Solscan's rendered UI):
- `set_creator`: `63bj2xAZwTrtCtC95ZM8hX44SKErX8uW3ystoKZprfkUFBdgxghjTsud1hJkLt2SNsbhdcfq3wk9vHBCroRRmnZJ`,
  `3uff6JK6SgkpkDK3Bmp1KYRK2CPrUx375EbEFAmM5NH3jdqYXZdMpiZQUETShwP5Ywu6jUVt13xmvfKRCwcqRYv9`. Both decode to a
  `SetCreatorEvent { timestamp: i64, mint: Address, bonding_curve: Address, creator: Address }`, and in both, the
  emitted `creator` field is byte-for-byte identical to the raw `creator` arg passed in — the arg is written
  directly, at least when there's no competing "already set" state to skip past.
- `set_metaplex_creator`: `2L7gzcbhgxwurHkjArWXpjrmRh4NXsGKB6DGTjsGTFoKS19nWM5AqQoHB3nNJAhkd2BQjjs7oRuESL5Wdz3WZmj2`
  (part of a larger maintenance-bot transaction bundling `ExtendAccount`→`CreateFeeSharingConfig`→
  `MigrateBondingCurveCreator`→`UpdateFeeShares`→`DistributeCreatorFees` right after it — looks like an automated
  backfill for an old coin that never got a creator set). Decodes to `SetMetaplexCreatorEvent { timestamp: i64,
  mint: Address, bonding_curve: Address, metadata: Address, creator: Address }` — the emitted `creator` differs
  from every account in the tx, confirming it's read out of the metadata account's own `creators` data (this
  instruction takes no args at all, so it can't come from anywhere else).
- **User's direct, live-tested finding** (ground truth, not inferred): calling either instruction against a
  bonding curve that **already has a creator set** succeeds as a no-op, logging "Bonding curve has creator
  already set" rather than overwriting or failing. This is the real branching logic — not a zero-arg sentinel on
  `set_creator` as originally hypothesized.

`probe69.rs` fully settled every open question against real deployed `pump.so` (9 scenarios, all run, all
matched): metadata must exist and be owned by the real Metaplex program and be the exact canonical PDA for the
specific mint (`ConstraintSeeds` rejection confirmed via a wrong-mint substitution test) or the call fails
outright; already-set `bonding_curve.creator` short-circuits to a no-op for both instructions; `creators[0]` wins
literally (not "whichever is verified" — confirmed via a deliberately unverified-first fixture); for
`set_creator`, metadata's creator wins outright over the `creator` arg when present, and the arg is used verbatim
(including writing `Address::default()`) only when metadata has no creators at all.

**Implemented** (2026-08-23): `set_metaplex_creator.rs`/`set_creator.rs`, both under `instructions/admin/`, using
naclac's real Metaplex-crate-verified Borsh layout (`systems/metadata_cpi.rs`'s new
`read_first_metaplex_creator`) and declarative `seeds`/`bump`/`owner` constraints on a raw `UncheckedAccount` for
`metadata` (not `Account<T>` — Metaplex's format isn't a naclac component). `set_creator` uses the same new
declarative relation-check idiom as `set_reserved_fee_recipients.rs`. Both need two framework-required bump args
(`metadata_bump`, `bonding_curve_bump`) beyond the real IDL's own args, matching `admin_set_creator.rs`'s existing
precedent — naclac bans on-chain PDA derivation, so any dynamically-seeded PDA needs its bump precomputed and
passed in. `naclac check`/`naclac build`/`naclac test` all clean; 6 new `pump_test.rs` tests
(`set_metaplex_creator_syncs_first_creator_from_real_metadata`, `set_metaplex_creator_noops_when_creators_missing`,
`set_metaplex_creator_noops_when_already_set`, `set_creator_prefers_metadata_creator_over_arg`,
`set_creator_falls_back_to_arg_when_metadata_has_no_creators`, `set_creator_rejects_non_authority_signer`) all
pass, alongside the pre-existing 3 `set_reserved_fee_recipients_*` tests — 26/26 total.

`pump_lifecycle_test.rs` (real devnet, `full_lifecycle`) also updated and passing end-to-end: `ensure_admin_setup`
now backfills `global.set_creator_authority` to the payer (same independent-of-`token_total_supply` idempotent
pattern as the earlier `create_v2_enabled` fix, for the same reason -- a stale pre-existing devnet `Global`
otherwise never gets it); new `ensure_reserved_fee_recipients` (same tier/pattern as `ensure_buyback_vaults`,
called once as global admin config); `create_pool_v1` now creates with `creator = Address::default()` and
`full_lifecycle` calls `set_creator` right after to backfill it, before any trading -- the real-mainnet-observed
usage placement, and the only realistic way to exercise `set_creator`'s actual sync logic here since `create`'s
own metadata CPI always encodes `creators: None`. `set_metaplex_creator` deliberately left out of this file since
it would only ever hit the no-op path against our own `create`'s empty-creators metadata (already covered in
`pump_test.rs`). Required a devnet redeploy (`naclac deploy`) to pick up this session's program changes before it
would pass -- the first run failed with a framework-level `NaclacError::InvalidInstructionData`, traced to a stale
already-deployed `pump.so` predating these instructions, not a code bug.

All three `set_reserved_fee_recipients`/`set_creator`/`set_metaplex_creator` admin instructions are now fully
implemented, tested (litesvm + real devnet), and documented. Remaining deferred items from this investigation:
`admin_update_token_incentives` (no real usage ever found, deferred indefinitely) and `admin_set_idl_authority`
(decided not implementable -- no on-chain-IDL-account equivalent in naclac).

**Also fixed along the way**: a real `naclac-client-gen` type-inference bug in `set_reserved_fee_recipients.rs`
(`recipients[1..8].try_into().unwrap()` written inline inside an `emit!` field failed with `E0282: type
annotations needed` — the macro's expansion context doesn't give that expression's `TryInto` target type the same
inference hint a direct struct-field assignment gets; fixed by binding it to an explicitly-typed local variable
once and reusing it for both the `Global` assignment and the event).

**Next step for `admin_set_idl_authority`**: real accounts include `idl_account`/`program_signer`, tied to
Anchor's on-chain IDL-buffer-account mechanism (itself built on the BPF Loader Upgradeable's `ProgramData` PDA
convention). Naclac has no on-chain IDL-account concept at all — confirmed via repo-wide grep for
`program_signer`/`IdlAccount`/`ProgramData`, no hits anywhere in naclac itself; naclac's own IDL is a purely
off-chain build-time JSON artifact (`naclac-idl`). This isn't a missing feature to build — it manages state this
framework's model has no equivalent for. **Decision: not implemented**, documented here as the reason rather than
silently skipped.

### `user_volume_accumulator` group — `init`/`close` implemented, `sync` deliberately skipped (2026-08-26)

**`init_user_volume_accumulator`/`close_user_volume_accumulator`**: implemented directly from the real IDL's account
lists (both fully permissionless — `init` needs only a `payer` signer with `user` as plain seed material; `close`
needs only `user`'s own signature). `close_user_volume_accumulator` is confirmed **genuinely unconditional** against
the real deployed `pump.so` (`reference/fee-tier-probe/src/bin/probe75.rs`): closes successfully regardless of
nonzero `total_unclaimed_tokens`/`cashback_earned`/`total_cashback_claimed`/`stable_cashback_earned`/
`total_stable_cashback_claimed` — no error variant anywhere in the real error list gates this. Any pending
unclaimed/cashback value is simply forfeited by the user's own choice to close early; the real
`CloseUserVolumeAccumulatorEvent` itself only reports the volume-tracking fields, not the cashback ones, consistent
with this.

**`sync_user_volume_accumulator` — deliberately NOT implemented.** Its real event
(`SyncUserVolumeAccumulatorEvent{user, total_claimed_tokens_before, total_claimed_tokens_after, timestamp}`) implies
it recomputes `total_claimed_tokens` from something, but that trigger condition could not be determined: 7 varied
synthetic scenarios against the real deployed `pump.so` (`reference/fee-tier-probe/src/bin/probe76.rs`, varying
`needs_claim`, day-elapsed timing relative to `GlobalVolumeAccumulator.start_time`/`seconds_in_a_day`,
`current_sol_volume`, and pre-existing `total_claimed_tokens`) all logged the identical `"No changes in accumulator
for user=..."` and left every field unchanged. The user independently checked ~10 real mainnet transactions calling
this instruction and found the exact same log/no-op outcome in every one — real-world confirmation, not just
synthetic litesvm data, that this instruction is a no-op in every observed case. Given the mutating branch's actual
trigger condition is unconfirmed and apparently never observed firing in practice, implementing it would mean
guessing at unverified reward-accounting logic — exactly what this project's rules forbid. **Decision: not
implemented at all** (not even a no-op-only stub) — the user's call: an instruction that provably never does
anything isn't worth the file/compile cost. If real usage ever surfaces a transaction where it visibly changes
`total_claimed_tokens`, revisit then.

**Also unresolved, deferred rather than guessed at**: `UnableToDistributeCreatorFeesToExecutableRecipient`'s
neighbor in the real error list, `UnableToDistributeCreatorFeesToUninitializedAccount`, was never triggered —
neither an uninitialized shareholder recipient nor a never-funded `creator_vault` reproduced it
(`reference/fee-tier-probe/src/bin/probe74.rs`, two scenarios). Filtering real failed mainnet transactions for this
specific error was judged too costly to pursue (no practical way to search Solscan by program-specific error code).
Left unimplemented in `distribute_creator_fees(_v2)`; revisit if a real failing transaction naming this error ever
surfaces.
