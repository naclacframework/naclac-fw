# Pump Fees Program — Open Questions

Everything below could **not** be determined with confidence from the IDL (`pump_fees.json`/`.ts`), the public docs
(`FEE_PROGRAM_README.md`, `FEE_RECIPIENTS.md`, `BREAKING_FEE_RECIPIENT.md`, `PUMP_CREATOR_FEE_README.md`,
`PUMP_SWAP_CREATOR_FEE_README.md`, `docs/instructions/*.md`, `CPI_README.md`), or the reference Rust client
(`pump-rust-client`). Do not treat anything stated as fact elsewhere in `fees-01` through `fees-05` as covering
these gaps — they are explicitly called out inline wherever they matter, and collected here for a human to resolve
before final naclac implementation.

## 1. ~~CPI vs direct-read: does `pump`/`pump_amm` actually invoke `pump_fees::get_fees` at trade time?~~ — RESOLVED

**Resolved 2026-07-21 via live on-chain evidence.** Fetched real mainnet transaction
`2YEw9feRfWCiZ6gJShsMWtUJfyPD6tEg1KrCmH9isbPFRMSqbtQ7sWgKg6S7aa46aG9vATBQwf1rTNYEk2zTAbfv` via
`getTransaction` against `api.mainnet-beta.solana.com`. Its inner-instruction trace shows `pump`'s `SellV2`
(invoke depth 2) making a genuine nested CPI into `pump_fees`'s `GetFees` (invoke depth 3), which returns a
Borsh-encoded `Fees{lp_fee_bps:0, protocol_fee_bps:95, creator_fee_bps:30}` via Anchor return-data. Confirmed: it
IS a real CPI, not a shared-crate direct-read. Full trace and implication recorded in `fees-01-overview.md`.

## 2. ~~`stable_fee_tiers` selection condition~~ — RESOLVED for current on-chain state

**Resolved 2026-07-21 via direct on-chain execution.** Built a minimal `litesvm`-based harness
(`examples/pump-fun-program/reference/fee-tier-probe/`) that loads the REAL compiled `pump_fees.so` and the REAL
`fee_config` PDA (`8Wf5TiAheLUqBrKXeYg2JtAFFMWtKdG2BSFgqUcPVwTt`, fetched live from mainnet) and calls `get_fees`
directly and in-process — no need for `pump.so`, `Global`, or any bonding curve, since `get_fees`'s selection
inputs (`is_pump_pool`, `market_cap_lamports`, `trade_size_lamports`, `is_new_quote_mint`) are all plain
instruction args. Ran all 24 combinations of 6 market caps (1,000,000 to 50,000,000,000,000 lamports — 0.001 SOL
to 50,000 SOL) × `is_pump_pool` (false/true) × `is_new_quote_mint` (false/true) against the real program binary.

**Result: every single combination returned the identical `Fees{lp_fee_bps:0, protocol_fee_bps:95,
creator_fee_bps:30}`.** Cross-checked by manually parsing the raw `fee_config` account bytes against the `FeeConfig`
layout in `fees-02-accounts-and-state.md`: `flat_fees`, `fee_tiers` (1 entry, `threshold=0`), and
`stable_fee_tiers` (1 entry, `threshold=0`) are all three byte-identical right now. **`pump_fees` is currently
deployed with exactly one flat 125bps tier in both tables — there is nothing to differentiate yet.** This fully
explains the flat probe results and is a definitive, verified answer for the program's *current* live state.

**Residual uncertainty — NOW FULLY RESOLVED (2026-07-23) via `reference/fee-tier-probe/src/bin/probe5.rs`.** Since
both tables held identical single entries at the time of the original probe, that first pass couldn't distinguish
which table `get_fees` actually reads. Fixed by cloning the real `fee_config` bytes and patching `stable_fee_tiers[0]`
to an impossible-on-mainnet `{lp:11, protocol:22, creator:33}` and `flat_fees` to `{lp:44, protocol:55, creator:66}`,
leaving `fee_tiers[0]` at its real `{0, 95, 30}` — then calling `get_fees` against the real `pump_fees.so` across all
four `is_pump_pool` x `is_new_quote_mint` combinations and reading which fingerprint came back for each:

| `is_pump_pool` | `is_new_quote_mint` | Returned `Fees` | Source table |
|---|---|---|---|
| `false` | `false` | `{44, 55, 66}` | `flat_fees` |
| `false` | `true` | `{44, 55, 66}` | `flat_fees` |
| `true` | `false` | `{0, 95, 30}` | `fee_tiers` |
| `true` | `true` | `{11, 22, 33}` | `stable_fee_tiers` |

**Confirmed selection logic** (matches the "stable = stablecoin-quoted" hypothesis in `fees-04-fee-math-and-formulas.md`
§5 exactly):

```rust
if is_pump_pool {
    let table = if is_new_quote_mint { &cfg.stable_fee_tiers } else { &cfg.fee_tiers };
    calculate_fee_tier(table, market_cap_lamports)
} else {
    cfg.flat_fees
}
```

`is_new_quote_mint` only matters when `is_pump_pool` is true; when `is_pump_pool` is false, `get_fees` always returns
`flat_fees` regardless of `is_new_quote_mint`. This is ground truth from the real deployed bytecode, not inference —
safe to implement `get_fees` exactly as shown above.

**Also worth noting for `naclac-syn`/account-layout work going forward**: this probe's first attempt used the wrong
byte offsets for `stable_fee_tiers`, having assumed each `Vec<FeeTier>` field is pre-padded to `MAX_FEE_TIERS=50`
slots (mirroring how naclac's zero-copy `#[component]` has to represent fixed-capacity arrays). The **real** Anchor/
Borsh-serialized account is compact — a `Vec<T>` field is exactly `4-byte len + len actual entries`, with
`extend_fee_config`'s reserved capacity sitting as unused trailing bytes at the **end** of the account, not
interleaved between fields. A sanity assertion in the probe caught the wrong offsets (read back `{0,0,0}` instead of
the expected `{0,95,30}`) before any misleading transactions were sent — worth remembering as a general trap when
reverse-engineering real Anchor account layouts from naclac's fixed-capacity zero-copy mental model.

## 3. ~~Buyback fee bps / how the protocol fee splits~~ — RESOLVED: it doesn't split, it's independent

**Resolved 2026-07-21 by reading `pump.json` directly** (already on disk under `pump-public-docs/idl/`, no
empirical testing needed — this was a quick, low-cost check, not a deep investigation). Confirmed:

- `Global.buyback_basis_points: u64` — a completely independent bps value on `pump`'s own `Global` singleton
  (bounded ≤ 10,000 via `BuybackBasisPointsOutOfRange`), set via its own dedicated `update_buyback_config`
  instruction (`args: { buyback_basis_points: Option<u64> }`) — nothing to do with `pump_fees`'s `Fees` struct.
- `Global.buyback_fee_recipients: [pubkey; 8]` — its own separate 8-slot recipient pool (matches the
  `WrongBuybackFeeRecipientsCount` error: *"buyback fee recipients require exactly 8 remaining accounts (or
  none)"*), distinct from `Fees`/`fee_recipient`.
- The trade event struct carries `buyback_fee_basis_points: u64` and `buyback_fee: u64` as their own fields,
  parallel to (not derived from) the `pump_fees`-sourced protocol/creator fee amounts, alongside separately-tracked
  `cashback_fee_basis_points`/`cashback`.

**Confirmed: buyback is a wholly independent, additional fee** configured entirely on `pump`'s `Global`, computed
and applied on top of whatever `pump_fees::get_fees` returns — **not** a sub-split of `protocol_fee_bps`. For
naclac: implement buyback as its own separate bps calculation reading from the bonding-curve program's own
`Global.buyback_basis_points`, wired independently from the `pump_fees` CPI call.

## 4. ~~`SocialFeePda` PDA seed composition~~ — RESOLVED

**Resolved 2026-07-21 via direct on-chain execution** (`examples/pump-fun-program/reference/fee-tier-probe/src/bin/deep_probe.rs`).
Since the IDL's "plain account" framing for `init`-type accounts almost always means the *real* program still
enforces a `seeds=[...]` constraint that the IDL generator simply failed to capture (common when one seed component
is a runtime `String` arg), tried 3 candidate seed layouts against the real `pump_fees.so` bytecode by calling
`create_social_fee_pda` with each candidate PDA as the target account:

- `[SEED, user_id_bytes]` → `ConstraintSeeds` (2006), wrong
- **`[SEED, user_id_bytes, platform_byte]` → SUCCESS**
- `[SEED, platform_byte, user_id_bytes]` → `ConstraintSeeds` (2006), wrong

**Confirmed seed formula: `[b"social-fee-pda", user_id.as_bytes(), platform]`** (raw UTF-8 bytes of `user_id`, no
length prefix, followed by the single `platform` byte). This is ground truth from the deployed bytecode's own
`ConstraintSeeds` check, not inference.

## 5. ~~`BuybackVault` PDA seed composition and `authority`-at-creation source~~ — RESOLVED

**Resolved 2026-07-21 via direct on-chain execution**, same harness as #4. Tried 3 candidate seed layouts for
`initialize_buyback` (`index=0`):

- **`[SEED, index_byte]` → SUCCESS**
- `[SEED, mint, index_byte]` → `ConstraintSeeds` (2006), wrong
- `[SEED, index_byte, mint]` → `ConstraintSeeds` (2006), wrong

**Confirmed seed formula: `[b"buyback-vault", index]`** — no mint component, confirming the vault is genuinely
per-index only (a single `BuybackVault` slot can apparently hold different mints' balances across its lifetime,
since the seed doesn't pin it to one mint).

**`authority`-at-creation, also resolved and unexpected**: after a successful `initialize_buyback`, read back
`BuybackVault.authority` directly from the account bytes. **It is `11111111111111111111111111111111` (the all-zero
/ System-Program-ID pubkey, i.e. `Pubkey::default()`) — NOT the payer.** `initialize_buyback` does not set an
authority at all; it's left at the zero value. This means a freshly-initialized `BuybackVault` has no valid
authority that can sign for it directly — **but this is NOT a permanent-lock footgun**: per `fees-03-instructions.md`,
`update_buyback_authority`'s relation check is against `fee_program_global.authority` (the *global* fee-program
admin), not the vault's own current `authority` — confirmed directly in the IDL account table, no ambiguity. So the
global admin can always assign a fresh authority to any vault regardless of its current (possibly zero) value; this
is an intentional admin-bootstrap design, not a bug. Still worth noting in `fees-05-security-considerations.md` as
a centralization point (the global admin — not each vault's own authority — ultimately controls who can ever claim
from any given vault), but the "unauthorizable forever" concern is resolved: it does not exist. Implement
`update_buyback_authority` in naclac exactly as specified — gated on `fee_program_global.authority`, not on the
vault's own `authority` field.

## 6. `Donation` support-account PDA seeds beyond their byte-string constants

**Correction (2026-07-21): `donation_fee_pda` itself is NOT in scope here** — its seed is already fully known:
`[b"donation-fee-pda", base_mint, config_id]`, confirmed both at creation (`create_donation_fee_pda`'s account
table) and at re-derivation (`crank_donation_fee_pda` re-derives it from the account's own stored `base_mint`/
`config_id` fields) — see `fees-03-instructions.md`. This question is only about the *other* satellite accounts
`crank_donation_fee_pda` touches: `epoch_tracker`, `debouncer` / `debouncer_ata`, `mint_whitelist`,
`donation_relay_event_authority`. These are owned by the separate `donation_relay_program` (a distinct on-chain
program CPI'd from `crank_donation_fee_pda`, per its account list), not by `pump_fees` itself — so their PDA seeds
are genuinely outside `pump_fees`'s own program logic. Their associated constants (`EPOCH_TRACKER_V1`,
`DEBOUNCER_V1`, `MINT_WHITELIST_V1`) are known byte strings, but whether/what additional seed components (e.g.
per-mint, per-epoch, per-payer) combine with them is not shown. **Needs**: the `donation_relay_program`'s own IDL
(not present in any source material examined so far — would need to be located separately, e.g. by finding that
program's ID on-chain and checking if it has a published IDL account of its own).

## 7. ~~`revoke_fee_sharing_authority` and `transfer_fee_sharing_authority` — empty IDL declarations~~ — RESOLVED

**Resolved 2026-07-21 via direct on-chain execution.** Called both instructions against the real `pump_fees.so`
with literally zero accounts and zero extra args (exactly matching the IDL's empty declaration). Both reverted
identically:

```
Error Code: DeprecatedInstruction. Error Number: 6023. Error Message: Instruction is deprecated.
```

confirmed at consistent low compute-unit cost (~1720 CU) with no account-deserialization attempt beforehand,
meaning the check fires as the very first thing the handler does — before touching any accounts. **The empty IDL
declaration is accurate, not a bug**: these are genuinely disabled/deprecated stubs on the live deployed program.
**For naclac**: safe to implement these as no-op / always-`DeprecatedInstruction`-reverting instructions (matching
production behavior exactly), with zero accounts and zero args — no guessing required, this is now verified ground
truth from the real bytecode, not inference.

## 8. `FeeProgramGlobal.disable_flags` bit semantics — PARTIALLY RESOLVED

**Resolved 2026-07-21 via direct on-chain execution** (`examples/pump-fun-program/reference/fee-tier-probe/src/bin/probe3.rs`),
run twice for stability — identical results both times. Tried all 8 single-bit values (`0x01`..`0x80`) of
`FeeProgramGlobal.disable_flags` against `claim_social_fee_pda` and `create_social_fee_pda`:

| Bit | Flag | Effect |
|---|---|---|
| 0 | `0x01` | Disables `create_social_fee_pda` — log: `"CreateSocialFeePda is currently disabled"`, reverts `FeatureDeactivated`(6021) |
| 1 | `0x02` | Disables `claim_social_fee_pda`(and presumably `_v2`, same underlying check) — log: `"ClaimSocialFeePda is currently disabled"`, reverts `FeatureDeactivated`(6021) |
| 2-7 | `0x04`..`0x80` | No effect on either instruction |

**Confirmed mechanism**: `disable_flags` is a per-instruction bitmap, one bit per gated instruction, checked early
(before other account validation) with a distinct log message naming the disabled instruction.

**Follow-up 2026-07-21 (`probe4.rs`)**: tested bits 2-7 against `initialize_buyback` and `sweep_buyback` (both
fully self-contained within `pump_fees`, no external CPI needed) — **zero effect on either instruction across all
6 remaining bits.** So of the 8 possible bits, only 0/1 are confirmed to gate anything (create/claim social fee),
and buyback is now confirmed NOT gated by any bit. **Still genuinely unmapped**: bits 2-7 against
`create_donation_fee_pda`/`crank_donation_fee_pda`/`create_fee_sharing_config`/`update_fee_shares_v2` — these need
`bonding_curve`/`pool`/`sharing_config`/external-relay-program context that's more natural to test once building
against `pump.so`, consistent with `#6`'s and `#10`'s deferral. It's also possible some of bits 2-7 are simply
unused/reserved for future features and don't gate anything at all — can't distinguish that from "gates an
untested instruction" without testing the remaining instructions specifically.

## 9. `FeeProgramGlobal.claim_rate_limit` enforcement formula — FULLY RESOLVED (both paths, genuinely different from each other)

**Resolved 2026-07-21 via direct on-chain execution**, same harness, run twice for stability (identical results).
Set `claim_rate_limit = 3600`, `SocialFeePda.last_claimed = 1_000_000`, and tested `claim_social_fee_pda` at 4
distinct `Clock.unix_timestamp` values (each in its own transaction, distinct `user_id`/recipient to avoid
dedup collisions):

| Elapsed (`now - last_claimed`) | Result |
|---|---|
| `limit - 1` (3599) | Rate-limited: logs `"Claim rate limit exceeded"`, returns `Option::None`, **transaction still succeeds** (no revert) |
| `limit` (3600) exactly | **Succeeds** — real payout/event data returned |
| `limit + 1` (3601) | Succeeds |
| `0` (no time elapsed) | Rate-limited, same as `limit - 1` case |

**Confirmed formula: `(now_unix_timestamp - last_claimed) >= claim_rate_limit`** — inclusive boundary at exactly
`limit`, unit is **seconds** (manipulating `Clock.unix_timestamp` directly produced the expected behavior change,
ruling out a slot-based unit). **Also confirmed and important for naclac fidelity**: unlike most other validation
failures in this program (which throw `AnchorError`s and revert the whole transaction), a rate-limited claim is a
**soft failure** — the instruction logs a message, returns `Option::None`, and the transaction succeeds normally.
Do NOT implement this as a `require!`/revert in naclac; implement it as an early-return-`None` no-op path.

**Follow-up 2026-07-21 (`probe4.rs`): `BuybackVault.claim_rate_limit` (signed `i64`, via `sweep_buyback`) tested and
resolved — it is a GENUINELY DIFFERENT formula from the SocialFeePda path, not the same mechanism with a different
type:**

| Elapsed (`now - last_claimed`) | `claim_rate_limit=3600` | Result |
|---|---|---|
| `limit - 1` (3599) | | **Hard revert**: `AnchorError ClaimRateLimitExceeded (6027)` |
| `limit` (3600) exactly | | **Also reverts** (unlike SocialFeePda, which succeeds at exactly `limit`) |
| `limit + 1` (3601) | | Succeeds |
| `0` | | Reverts |
| `0` (zero elapsed) | `claim_rate_limit = -1` | **Succeeds** |

**Confirmed formula: `(now - last_claimed) > claim_rate_limit`** (strict, exclusive boundary — the opposite of
`SocialFeePda`'s inclusive `>=`), enforced as a **hard `AnchorError` revert** (opposite of `SocialFeePda`'s soft
`Option::None` no-op). **Confirmed: negative `claim_rate_limit` means "no rate limit"** — the check is bypassed
entirely, exactly as the original signed-vs-unsigned type-mismatch observation predicted.

**Summary — these are two deliberately different enforcement styles, not one formula with a type quirk.** For
naclac: implement `SocialFeePda`'s rate limit as `>=` + soft-return-`None`-on-fail, and `BuybackVault`'s rate limit
as `>` + hard-revert-`ClaimRateLimitExceeded`-on-fail, with negative `claim_rate_limit` treated as "unlimited" for
the buyback path specifically (not applicable to `SocialFeePda`'s unsigned field, which cannot be negative).

## 10. Behavior on division-by-zero in market-cap formulas — OUT OF SCOPE for pump_fees, deferred

**Scoping note (2026-07-21)**: this formula lives in `pump`/`pump_amm`'s own market-cap computation (which produces
the `market_cap_lamports` value that gets passed as a plain arg into `pump_fees::get_fees` — confirmed via the
`fee-tier-probe` harness above, `get_fees` takes `market_cap_lamports` directly as an instruction arg and does no
reserve-based division itself). This question therefore belongs to the bonding-curve (`pump.json`) investigation
phase, not this fees-only pass. Restating the original question for continuity:

`bonding_curve_market_cap`/`pool_market_cap` divide by `virtual_token_reserves`/`base_reserve` respectively. The
Rust reference client only guards this with a `debug_assert!` (compiled out in release), while the TS reference in
`FEE_PROGRAM_README.md` throws an explicit error. **The actual on-chain program's behavior (checked division that
returns a program error, an unchecked division that would trigger a Solana runtime panic/abort, or something else)
is unconfirmed.** This matters for the naclac reimplementation's error-handling contract. **Needs**: closed-source
program, or a devnet transaction against a bonding curve with zero `virtual_token_reserves` (likely unreachable in
practice since a bonding curve initializes with non-zero virtual reserves, but the *code path's defined behavior*
still matters for defensive implementation).

## 11. ~~`FeeConfig::CURRENT_SIZE` / `TooManyFeeTiers` cap~~ — RESOLVED (FeeConfig side); `SharingConfig::MAX_SIZE`/`TooManyShareholders` still open

**Resolved 2026-07-21 via direct on-chain execution**, same `deep_probe.rs` harness. Grew `FeeConfig.fee_tiers` via
`upsert_fee_tiers` in steps (5, 10, 20, 30, 50 — all succeeded; 75, 100, 150, 200 — all failed) against a
REAL 4073-byte cloned `fee_config` account (patched only in the `admin` field so the test harness could sign):

```
50 tiers  -> SUCCESS
75 tiers  -> AnchorError: TooManyFeeTiers (6003). Left: 50, Right: 75
```

**Confirmed: `MAX_FEE_TIERS = 50`.** This also resolves `FeeConfig::CURRENT_SIZE` as a byproduct — computing the
Borsh size for a `FeeConfig` with both `fee_tiers` and `stable_fee_tiers` at their 50-entry max:
`8 (disc) + 1 (bump) + 32 (admin) + 24 (flat_fees) + [4 + 50×40] (fee_tiers) + [4 + 50×40] (stable_fee_tiers) =
4073 bytes` — which is **exactly** the size of the real `fee_config` account fetched from mainnet in the `#2`
investigation. So the live account is already pre-sized for max capacity in both tables; **`FeeConfig::CURRENT_SIZE
= 4073`**, cross-validated by two independent pieces of evidence (real account size + computed max-tier layout).

**Still open**: `SharingConfig::MAX_SIZE` (a *stated* number per `CREATOR_FEE_SHARING.md`: 1024 bytes — already
effectively known, just not independently re-derived here) and `TooManyShareholders`'s cap — though `fees-02`
already states the real constraint from `CREATOR_FEE_SHARING.md` is **≤ 10 shareholders**, so `TooManyShareholders`
is very likely just `> 10`, making this a low-priority residual gap (not re-tested empirically since it requires
setting up `create_fee_sharing_config`'s CPI into `pump::migrate_bonding_curve_creator`, which needs `pump.so` +
a real bonding curve — deferred to the bonding-curve investigation phase like `#3`/`#10`).

## 12. ~~Exact meaning of `SocialFeePda.platform` values beyond 0/1~~ — RESOLVED (unvalidated)

**Resolved 2026-07-21 via direct on-chain execution**, same harness/run as #4. `create_social_fee_pda` was called
with `platform=99` (well outside the documented 0=pump/1=twitter range) and **succeeded with no validation error**.
**Confirmed: `platform` is NOT validated on-chain at all** — it's accepted and stored as an opaque `u8`, with
meaning (if any) enforced entirely off-chain/at the application layer, not by `pump_fees` itself. **For naclac**:
implement `platform: u8` with no range check, matching the real program's permissive behavior — do not add
validation the real program doesn't have (would break benchmark parity and could reject legitimately-constructed
transactions a real client might send with an unrecognized-but-valid platform code).

## 13. ~~Whether `DeprecatedInstruction` (error 6023) applies to `claim_social_fee_pda`(v1)~~ — RESOLVED: no

**Resolved 2026-07-21 via direct on-chain execution.** Called v1 `claim_social_fee_pda` against the real
`pump_fees.so` (self-controlled `FeeProgramGlobal` + correctly-seeded `SocialFeePda`, per `#4`'s confirmed seed
formula) and it **succeeded** — full logs, event emission (`Program data: ...`), and a real return value
(`Option<SocialFeePdaClaimed>`), no `DeprecatedInstruction` or any other error.

**Confirmed: `claim_social_fee_pda` v1 is NOT deprecated** — it remains a fully live, callable code path on the
real deployed program, contrary to the *_v2-naming-implies-deprecation hypothesis. Combined with `#7`'s result
(where `revoke_fee_sharing_authority`/`transfer_fee_sharing_authority` genuinely ARE hard-deprecated via this same
error code), the picture is now precise: `DeprecatedInstruction`(6023) applies **only** to those two specific
instructions, not to any v1-vs-v2 pairing in general. **For naclac**: implement `claim_social_fee_pda` v1 as a
fully functional instruction (not a stub), same as `_v2`.

## 14. ~~`claim_social_fee_pda`'s payout amount — where does it come from?~~ — RESOLVED

**Resolved 2026-07-23 via `reference/fee-tier-probe/src/bin/probe6.rs`.** `SocialFeePda` has no stored "claimable
balance" field, and the real instruction's args are only `user_id`/`platform` — no amount. Hypothesis: the
instruction pays out `social_fee_pda`'s entire native SOL balance (down to rent-exemption), mirroring
`sweep_buyback`'s shape. Verified directly: seeded `social_fee_pda` with `5,000,000,000` lamports, called
`claim_social_fee_pda` against the real `pump_fees.so` with a rate limit of `0` (always eligible), and diffed
balances before/after:

```
BEFORE: recipient=1_000_000       social_fee_pda=5_000_000_000
AFTER:  recipient=4_998_863_280   social_fee_pda=2_136_720
DELTA:  recipient=+4_997_863_280  social_fee_pda=-4_997_863_280
```

`recipient`'s gain exactly equals `social_fee_pda`'s loss, and the `2_136_720` lamports left behind is exactly this
account's rent-exempt minimum for its size. **Confirmed: `claim_social_fee_pda` drains `social_fee_pda`'s entire
native SOL balance down to rent-exemption and transfers all of it to `recipient`** — `amount_claimed =
social_fee_pda.lamports() - rent_exempt_minimum`, the same full-balance-sweep shape as `sweep_buyback`. This is
ground truth from the real bytecode's actual lamport movement, not inference from logs/return-data alone.

**Follow-up 2026-07-23 (`probe7.rs`): `_v2` uses the identical full-balance-sweep shape, this time of SPL tokens.**
Seeded a real SPL mint plus `associated_social_fee_pda`/`associated_recipient` ATAs (750,000,000 tokens held by
`associated_social_fee_pda`, 0 held by `associated_recipient`), called `claim_social_fee_pda_v2` against the real
bytecode, and decoded the resulting `SocialFeePdaClaimed` event: `amount_claimed = 750_000_000`,
`recipient_balance_before = 0`, `recipient_balance_after = 750_000_000` — an exact full-balance transfer, no partial
claim. **Confirmed, not just hypothesized: both v1 and v2 fully drain their respective claimable balance
(native-lamports for v1, `associated_social_fee_pda`'s SPL balance for v2) to `recipient`.**

**Also discovered while decoding both probes' event payloads byte-by-byte**: the real emitted `SocialFeePdaClaimed`
event is **8 bytes shorter than its own IDL-declared type** — 199 bytes in both v1 and v2, ending at `quote_mint`,
with **no `lifetime_stable_claimed` field ever present in the actual byte stream**, despite the IDL's `events`
section declaring it as a 13th field. Verified independently in two separate on-chain payloads (v1 and v2), not a
one-off decoding error — every field through `quote_mint` matched known values exactly (`amount_claimed`,
`recipient_balance_before`/`_after`, etc.), and there are exactly zero trailing bytes left for a 13th `u64` field in
either payload. Most likely explanation: the IDL type was extended (field added to the Rust struct) without the
real `emit!` call site ever being updated to populate it — a stale/inaccurate IDL declaration relative to the
deployed bytecode's actual behavior. **For naclac**: `SocialFeePdaClaimed` in `events.rs` has been corrected to 12
fields (dropped `lifetime_stable_claimed`), matching the real emitted bytes rather than the IDL's type declaration.

**Also resolved as a byproduct**: v1's `quote_mint` field (no real mint account exists in the native-SOL path) is
the **zero address** (`Address::default()`), not the WSOL mint as originally assumed — confirmed directly from the
decoded bytes (all-zero in v1's payload, a real distinct pubkey in v2's).

**Still not independently verified**: whether v2 also respects token-account rent-exemption the way the native-SOL
path respects lamport rent-exemption (SPL token accounts have their own fixed rent-exempt minimum, but there's no
equivalent of "leave some tokens behind" — a full token balance transfer doesn't need to preserve anything, so this
concern may not even apply to the token case at all).

## 15. ~~`reset_fee_sharing_config`'s exact resulting `SharingConfig` state~~ — RESOLVED

**Resolved 2026-07-31 via `reference/fee-tier-probe/src/bin/probe11.rs`**, the first probe in this repo to chain
three real mainnet binaries (`pump.so`, `pump_amm.so`, `pump_fees.so`) together in one `litesvm` instance rather
than testing `pump_fees.so` alone — needed because `reset_fee_sharing_config` genuinely CPIs through both other
programs. `docs/instructions/CREATOR_FEE_SHARING.md` documents `create_fee_sharing_config`/`update_fee_shares_v2`/
`transfer_creator_fees_to_pump_v2`/`distribute_creator_fees_v2` in detail but never mentions `reset_fee_sharing_config`
at all, so its exact effect on `SharingConfig` was previously only inferable from its docstring
("Reset Fee Sharing Config and distribute pending fees first") and its account-list similarity to
`update_fee_shares_v2`.

Seeded a self-controlled `Global`/`BondingCurve`/`SharingConfig`/vault state (real byte layouts per
`bonding-curve-02-accounts-and-state.md` and `pump_fees.json`'s `SharingConfig`/`ConfigStatus`/`Shareholder` type
defs) and called the real `reset_fee_sharing_config` (v1, WSOL-only) instruction end-to-end. Iterating against the
real bytecode's own revert messages (not guesses) resolved three sub-questions along the way:

1. **Authorization source**: the `authority` signer must equal `Global.admin_set_creator_authority` — **not**
   `sharing_config.admin` as first assumed. Confirmed by a real `AnchorError NotAuthorized (6016)` caused by the
   `global` account when seeded with a mismatched value.
2. **`transfer_creator_fees_to_pump` (v1, pump_amm) needs no separate `payer` account.** It sweeps
   `coin_creator_vault_ata` via a genuine **close → recreate → forward** sequence, observed directly in the CPI
   trace: `Token::CloseAccount` (forwards the WSOL ATA's full lamports, including the wrapped balance, to
   `coin_creator_vault_authority`) → `AssociatedToken::Create` (recreates a fresh zero-balance ATA at the same
   address, self-funded from those same lamports) → a plain `System::Transfer` forwarding the remainder to
   `pump_creator_vault`. Confirmed self-funding: the probe never provided any account beyond the fixed 19-account
   list from `pump_fees.json`, and it succeeded.
3. **The shared payout path needs `remaining_accounts`.** Hit a real `AnchorError NotEnoughRemainingAccounts (6013)`
   whose log line leaked the real source path `programs/pump-fees/src/instructions/fee_sharing/update_fee_shares.rs:177`
   — proof `reset_fee_sharing_config` and `update_fee_shares` share one handler for the CPI'd
   `distribute_creator_fees`-style payout, not separate implementations. Fixed by appending one remaining account
   per **current** shareholder (bare pubkey for the WSOL path, matching `CREATOR_FEE_SHARING.md`'s documented
   `distribute_creator_fees_v2` remaining-accounts shape).

**With all three fixed, the call succeeded end-to-end. Confirmed, from the real emitted `ResetFeeSharingConfigEvent`
and the raw post-call `SharingConfig` bytes (not inferred):**

- `sharing_config.admin` becomes `new_admin` (the account passed as such, not derived from anything else).
- `sharing_config.shareholders` becomes exactly `[(new_admin, 10_000)]` — a single 100%-share entry, discarding
  the prior shareholder list entirely (that list is only used transiently, to know who the *pending* fees being
  swept in this same call should be distributed to).
- `sharing_config.admin_revoked` stays `false` (unlike `update_fee_shares_v2`, which the docs already confirm sets
  it to `true` — `reset_fee_sharing_config` does not revoke, consistent with it being usable again later).
- **`sharing_config.version` is bumped from `1` to `2`** as a side effect — genuinely non-obvious and not stated
  anywhere in the docs. This is the real mechanism by which a legacy v1 `SharingConfig` becomes eligible for
  `update_fee_shares_v2`'s documented `version != 1` gate: calling the v1 `reset_fee_sharing_config` is what
  performs that migration, not a separate upgrade path.
- `pump_creator_vault` and `coin_creator_vault_ata` both end fully drained (down to the real Solana rent-exempt
  minimum for a 0-byte account, `890,880` lamports, and `0` tokens respectively) — full-sweep, not partial,
  matching the `sweep_buyback`/`claim_social_fee_pda` pattern already confirmed elsewhere in this doc.

**For naclac**: implement `reset_fee_sharing_config`'s handler to (a) require `authority == pump_global.admin_set_creator_authority`
(a cross-program read of `pump::Global`, already the pattern `initialize_fee_program_global` uses), (b) CPI into
`pump_amm::transfer_creator_fees_to_pump` and `pump::distribute_creator_fees` passing `remaining_accounts` straight
through matched against the *current* `shareholders` list, (c) after both CPIs succeed, overwrite
`admin = new_admin`, `shareholders = [(new_admin, 10_000)]`, leave `admin_revoked` untouched at `false`, and bump
`version` to `2`, then (d) emit `ResetFeeSharingConfigEvent` with the real pre/post field values. `update_fee_shares`
(v1)/`update_fee_shares_v2` share the identical dual-CPI-sweep-then-payout mechanism per finding #3 above — the only
differences (already documented for `_v2` in `CREATOR_FEE_SHARING.md`) are that they take a caller-supplied
`shareholders: Vec<Shareholder>` arg instead of resetting to `new_admin`, and set `admin_revoked = true`.
