# Pump Fees Program — Security Considerations

This file is **original security analysis**, not reverse-engineered fact — it applies standard Solana-program
audit heuristics to the instructions/accounts documented in `fees-02` and `fees-03`. Where a check is *confirmed*
present (via `relations`/`address`/`pda` constraints visible in the IDL), it is stated as fact. Where it is a
*recommendation* for the naclac reimplementation because the IDL doesn't prove either way, it is phrased as such.

## Cross-cutting concerns (apply to most/all instructions)

1. **PDA re-derivation, not client-trust.** Every `pda`-typed account in the IDL (e.g. `fee_config`,
   `sharing_config`, `fee_program_global`, `creator_vault`, ATAs) must be **re-derived on-chain** from its stated
   seeds and compared against the caller-supplied account key — this is what Anchor's `#[account(seeds = ...,
   bump)]` does automatically, and the naclac equivalent macro must do the same. The one exception worth calling
   out explicitly: `crank_donation_fee_pda`'s `donation_fee_pda` seeds are derived from **the account's own stored
   fields** (`donation_fee_pda.base_mint`, `donation_fee_pda.config_id`) rather than from separate caller-supplied
   `base_mint`/`config_id` accounts. This is *more* secure than accepting fresh seed inputs (it forecloses an
   attacker passing a *different* `donation_fee_pda` than the one implied by fresh `base_mint`/`config_id` args),
   but it also means the instruction must **first deserialize and discriminator-check** `donation_fee_pda` before
   trusting its fields as seed material — a naive implementation that reads fields before verifying the account's
   Anchor discriminator/owner is vulnerable to a spoofed account of the same size with attacker-controlled
   `base_mint`/`config_id` bytes at the right offsets.
2. **Owner checks on every account read as fees-program state.** `FeeConfig`, `FeeProgramGlobal`, `SharingConfig`,
   `SocialFeePda`, `DonationFeePda`, `BuybackVault` must all be checked to have `owner == pump_fees::ID` (Anchor's
   `Account<'info, T>` does this automatically via `Owner`/`Discriminator`). Any naclac account wrapper used here
   must replicate that discriminator+owner check, not just deserialize raw bytes.
3. **Cross-program mirrored types (`Global`, `BondingCurve`, `Pool`) are read-only and must be re-validated for
   owner/PDA correctness against the *other* program's ID, not `pump_fees`'s own.** E.g. `pump_global` in
   `initialize_fee_program_global` must be checked to be owned by the **`pump`** program and to actually equal PDA
   `[b"global"]` under `pump`'s program ID — a naive implementation that only checks "does this deserialize as a
   `Global` struct" without an owner/PDA check would let an attacker pass a fake, self-crafted `Global`-shaped
   account (owned by an attacker program) with an `authority` field of the attacker's choosing, defeating the
   `relations: ["pump_global"]` signer check entirely (the relation only checks that the transaction signer equals
   *whatever* `pump_global.authority` says — it doesn't help if `pump_global` itself is forged).
4. **`relations` constraints are signer-equality checks, not authorization-graph checks.** Every `relations:
   ["fee_program_global"]` / `relations: ["fee_config"]` / `relations: ["sharing_config"]` / `relations:
   ["buyback_vault"]` in the IDL means "the marked signer account's pubkey must equal
   `<related_account>.<field_of_the_same_name_as_the_signer_account>`" — e.g. `authority` with `relations:
   ["fee_program_global"]` means `authority.key() == fee_program_global.authority`. This is correct **only if**
   concern #3's PDA/owner check on the related account also holds; otherwise an attacker-forged
   `fee_program_global`-shaped account with `authority` set to the attacker's own key defeats the check completely.
   The naclac reimplementation must apply PDA-seed + owner constraints on `fee_program_global`/`fee_config`/etc.
   *before or alongside* any `relations`-style equality check, never as a substitute for it.
5. **Integer overflow/underflow in fee math.** `fee_amount`'s `amount * basis_points` multiply must happen in a
   width that cannot overflow (`u128`, per `fees-04`) — a plain `u64 * u64` multiply would overflow for large trade
   amounts and large-enough (still ≤10_000) bps. `MathOverflow` (error 6025) exists in the error table, confirming
   the real program does guard against this somewhere; the naclac reimplementation must use checked/widening
   arithmetic throughout, not just in the top-level fee formula but in every summation of `Shareholder.share_bps`,
   every accumulation of vault balances, and every market-cap multiplication (`reserves * supply` can itself
   approach `u128` limits for pathological/adversarial reserve values — worth an explicit `checked_mul`).
6. **Rent-exemption and lamport draining.** Every instruction that transfers native SOL out of a PDA-owned vault
   (`creator_vault`, `buyback_vault`, `donation_fee_pda`-adjacent flows) must leave the source account
   rent-exempt, per the documented behavior in `COLLECT_CREATOR_FEE.md` ("leaving the vault rent-exempt"). A naive
   "drain full balance" implementation would make the PDA account get garbage-collected / fail on next use.
   Compute `lamports_to_transfer = balance - rent_exempt_minimum`, never `balance` outright, for every native-SOL
   vault drain.
7. **`Vec<T>` length-based DoS / account-size bounds.** `FeeConfig.fee_tiers`/`stable_fee_tiers` and
   `SharingConfig.shareholders` are unbounded `Vec`s at the type level, but the program enforces bounds via
   `TooManyFeeTiers` (6003) and `TooManyShareholders` (6011) — the naclac reimplementation must enforce the same
   hard caps *before* attempting to realloc/write the account, both to bound compute-unit cost of the tier-scan
   loop (`fees-04`'s linear scan is O(n) per lookup) and to bound rent cost of `extend_fee_config`/account resizes.
8. **Discriminator-only differentiation between near-identical accounts.** `BuybackVault` (u64 rate limit sibling)
   vs its own `i64` `claim_rate_limit` field, and `FeeProgramGlobal`/`SocialFeePda` (`u64` rate limits) are
   type-inconsistent across the codebase (see `fees-02`). A naclac implementation must not accidentally reuse a
   single "rate limit" newtype/deserializer across both without matching signedness exactly, or a serialized
   `i64::MIN` style negative value could silently become a huge `u64` (or vice versa) on a mismatched reinterpret.

## Per-instruction analysis

### `initialize_fee_config`
- **Hardcoded admin key is a single point of failure/trust.** The `admin` account's `address` constraint pins the
  *only* pubkey ever allowed to bootstrap a `FeeConfig` — losing that keypair permanently blocks creating new
  `FeeConfig`s for any not-yet-configured `config_program_id`. No on-chain rotation path is visible for this
  bootstrap key (only `update_admin`, which requires an *existing* `fee_config.admin` to already be set — a
  chicken-and-egg irrelevant once the first `FeeConfig` exists, but relevant if this hardcoded key needs to
  bootstrap a *third* program's `FeeConfig` in the future).
- Must confirm `config_program_id` is a real, expected program (e.g. `pump` or `pump_amm`'s program ID) rather than
  an arbitrary attacker-supplied pubkey — otherwise anyone could get the hardcoded admin to (harmlessly, since it
  still requires the admin's signature) create `FeeConfig` PDAs for arbitrary "programs" that don't matter. Low
  severity since it still needs the admin signer, but worth a naclac-side allowlist check for defense in depth.

### `update_fee_config` / `update_stable_fee_config` / `upsert_fee_tiers` / `upsert_stable_fee_tiers`
- **`admin` relation must be checked against the correctly-derived `fee_config` PDA**, not just "any `FeeConfig`
  the caller happens to pass with a matching `.admin` field" — reinforces cross-cutting concern #3/#4: re-derive
  `fee_config` from `[b"fee_config", config_program_id]` and check its owner before trusting `.admin`.
- `InvalidFeeTotal` (per-tier `lp+protocol+creator <= 10_000`) must be checked for **every** tier in the vector, not
  just the first/last — an off-by-one loop bound is an easy bug that would let a malicious or buggy admin push a
  tier whose combined bps exceeds 100%, potentially making trades revert (self-DoS) or, worse, if fee computation
  doesn't itself re-clamp, extract more value than the trade amount.
- `upsert_*`'s `offset` must be checked `<= existing_len` (not `< existing_len`) to allow pure appends, and the
  post-upsert array must be re-validated for full ascending sort order across the **splice boundary**, not just
  within the newly-written slice (a subtle bug: tier `[offset-1]` must be `<` tier `[offset]` after the write, and
  tier `[offset + new.len() - 1]` must be `<` whatever was previously at `[offset + new.len()]` if the upsert didn't
  extend the vector).

### `extend_fee_config`
- Permissionless (any `user` signer pays), which is appropriate for a pure realloc/rent-topup instruction — but the
  naclac implementation must ensure the realloc target size (`FeeConfig::CURRENT_SIZE`) is a **fixed, hardcoded**
  constant matching the current program's expected `FeeConfig` layout, not something influenced by caller input,
  or an attacker could grow the account arbitrarily (rent-cost griefing against `user`, or — more seriously — if
  the size is caller-influenced and later code doesn't re-validate deserialized length, a buffer/layout confusion
  bug).

### `get_fees`
- Two-account, no-signer "view" instruction. If genuinely invoked via CPI (see `fees-01` open question), a naclac
  implementation must ensure this instruction is **read-only** (no account mutation) so it's safe to call
  frequently and cannot be abused to mutate `fee_config` state through an unexpected code path. If it's only meant
  for off-chain simulation, the on-chain program should not rely on its return value having any authorization
  significance.

### `initialize_fee_program_global`
- Bootstraps trust from `pump::Global.authority` — this is intentional decentralization-of-bootstrap-key design
  (fees-program admin key mirrors bonding-curve admin key at genesis) but means a naclac implementation must fetch
  and validate `pump`'s `Global` **from the correct, hardcoded `pump` program ID**, never from a caller-suppliable
  program ID, or the entire bootstrap becomes spoofable.

### `set_authority` / `set_claim_rate_limit` / `set_disable_flags` / `set_social_claim_authority`
- All four are correctly gated by `relations: ["fee_program_global"]` in the IDL — straightforward, low risk,
  **provided** cross-cutting concern #2 (owner+discriminator check on `fee_program_global` before reading
  `.authority`) holds.
- `set_disable_flags` accepting a raw `u8` bitmask with **no documented bit-meaning** anywhere in available source
  material is itself an audit smell for the *original* program (opaque authority over unspecified feature toggles);
  for the naclac reimplementation, define the bit layout explicitly and exhaustively rather than leaving it a magic
  number, once the true bit semantics are sourced (see `fees-06-open-questions.md`).

### `create_social_fee_pda` / `claim_social_fee_pda` / `claim_social_fee_pda_v2`
- **Creation is permissionless** (any `payer`) but **claiming requires `social_claim_authority` co-signature** —
  i.e. the security model here is "anyone can create the ledger slot, but only the centralized claim authority can
  authorize a payout out of it." This means `social_fee_pda`'s *balance* must be funded by some other,
  presumably-admin-only or program-internal mechanism (not shown in this IDL) — a naclac implementation must not
  assume `create_social_fee_pda` implies any balance exists; underflow-check the claimed amount against actual
  balance regardless.
- `claim_social_fee_pda`(v1)'s seed derivation for `social_fee_pda` is **not proven** by the IDL (plain, non-`pda`
  account) — see `fees-02`/`fees-06`. Until the true seed formula is confirmed, a naclac implementation MUST NOT
  assume `[SOCIAL_FEE_PDA_SEED, user_id_bytes, platform_byte]` (or any other guessed composition) is correct; doing
  so risks either (a) rejecting all legitimate accounts because the derivation doesn't match production, or (b), if
  ever ported back to a compatible chain state, an attacker crafting a *different* preimage that happens to collide
  under a wrong/looser derivation.
- `UserIdTooLong` (6022) must be enforced **before** attempting to write `user_id` into the account buffer — Borsh
  string serialization of an over-length string into a fixed-size buffer without a prior length check is a classic
  serialization-overflow bug.

### `create_donation_fee_pda` / `crank_donation_fee_pda`
- `crank_donation_fee_pda` is described as permissionless (any `payer`) but rate-limited via `epoch_tracker` /
  `debouncer`. A naclac implementation must ensure the debounce check happens **before** any CPI into the donation
  relay program executes (check-then-act), not after, to prevent a burst of concurrent transactions all passing the
  rate-limit check against a stale `epoch_tracker`/`debouncer` state before any of them commits an update
  (a classic TOCTOU race within a single instruction is not possible on Solana due to sequential execution within a
  transaction, but **across multiple transactions in the same slot/block** a naive read-modify-write without an
  atomic "claim" step could allow more cranks per epoch than intended if the debounce state update isn't the very
  first side effect).
- `mint_whitelist` gating (referenced but unchecked-typed in the IDL) implies not all quote mints are eligible for
  donation relay — a naclac implementation must actually validate `quote_mint` against this whitelist account's
  contents, not merely accept whatever `donation_fee_pda.quote_mint` says (the account itself could have been
  created before a mint was removed from the whitelist, or the whitelist check might need to happen at crank-time,
  not just at creation-time, depending on the real program's intent — unconfirmed, flag as open question if
  unresolvable).
- The `payer`-funds/receives-rent pattern for a `temp_wsol_token_account` (create → relay CPI → close) must ensure
  the close happens in **all** code paths, including error/early-return paths, or a naclac implementation could
  leak rent-locked temp accounts on every failed crank attempt (Anchor's `close = payer` constraint pattern handles
  this automatically when used correctly; a hand-rolled naclac equivalent must replicate the same all-paths-closed
  guarantee).

### `initialize_buyback` / `sweep_buyback` / `update_buyback_authority` / `update_buyback_claim_rate_limit`
- **`initialize_buyback` has no visible authority check** — anyone can create a `BuybackVault` slot for any `index`
  0..8 and any `mint`. This means `BuybackVault.authority` is presumably set from an instruction arg or from the
  `payer` at creation time (not shown in the IDL's account-only view) — a naclac implementation must ensure
  whoever's pubkey ends up as `authority` is deliberately chosen (e.g. required to equal a global admin, or
  required to be the `payer` themselves with no way to set an arbitrary third party as `authority` at creation,
  unless that's the intended design) — this is exactly the kind of gap that, if wrong, lets an attacker `sweep`
  funds nobody consented to their controlling. Flag for explicit confirmation before implementing.
- **`update_buyback_authority` is gated by the *global* `fee_program_global.authority`, not the current
  `buyback_vault.authority`.** This is a deliberate admin-override/recovery path (per `fees-03`'s note), but it
  means the global fee-program admin can unilaterally reassign control of *any* buyback vault at any time —
  a centralization risk worth calling out explicitly to whoever reviews the naclac reimplementation's trust
  assumptions, and worth confirming (not guessing) whether this asymmetry (vs. `sweep_buyback`'s
  vault-authority-gated model) is intentional in the real program or an artifact of IDL misreading.
- `sweep_buyback`'s `destination`/`destination_ata` are fully caller-chosen (no relation constraint shown) — by
  design (the vault authority should be able to sweep anywhere), but means the naclac implementation must not
  add an unintended allowlist here; the *only* required check is the `authority` signer relation.

### `create_fee_sharing_config` / `update_fee_shares_v2` / `reset_fee_sharing_config(_v2)`
- **`payer`/`authority` authorization for `create_fee_sharing_config` is "admin_set_creator_authority OR the coin
  creator"** per docs — this is an *OR*, meaning either of two distinct keys can trigger migration of a coin's
  creator-fee vault away from the wallet-based model into `sharing_config`. A naclac implementation must check
  **both** allowed identities explicitly (not just one), and must fetch the coin's *current* creator correctly
  depending on graduation state (`bonding_curve.creator` pre-graduation, `pool.coin_creator` post-graduation, per
  `CREATOR_FEE_SHARING.md`) — using the wrong one lets the wrong party trigger migration.
- **`update_fee_shares_v2` is a one-shot, admin-revoking operation** (`admin_revoked = true` after success). Any
  bug that lets this be called twice, or lets `admin_revoked` be reset, permanently breaks the "shareholders are
  fixed forever after the first update" guarantee that downstream integrators (and the coin's original creator, who
  gave up single-party control) are relying on. The naclac implementation must treat `admin_revoked` as an
  irreversible one-way latch and check it **before** applying any new shareholder list, with no admin bypass path.
- Before applying new shares, this instruction **sweeps pending fees to the OLD shareholder list first** — a
  naclac implementation must get this ordering exactly right (sweep-then-write, not write-then-sweep), or a
  reordering bug would silently redirect fees that accrued under the old split to the new shareholders instead
  (a real fund-misdirection bug, not just a state-consistency nicety).
- `sharing_config.shareholders` validation (non-empty, ≤10, no dupes, all `share_bps > 0`, sum == 10_000) must be
  enforced **atomically with** the write — a partial/torn write (e.g. writing shareholders before validating the
  sum) risks leaving an invalid on-chain state if a later check fails and the transaction doesn't fully revert
  (Solana instructions are atomic per-transaction so this is a non-issue if using Solana's native constraints,
  but worth stating explicitly as a design requirement, not an assumption, for the naclac implementation).
- `distribute_creator_fees_v2`'s **remaining-accounts** shareholder/ATA list (documented in `CREATOR_FEE_SHARING.md`
  and referenced from `update_fee_shares_v2`'s inner CPI) must be validated to **exactly match** (same addresses,
  same order, same count) `sharing_config.shareholders` — `ShareholderAccountMismatch` (6020) and
  `NotEnoughRemainingAccounts` (6013) exist precisely because a caller could otherwise supply a shorter list, a
  reordered list, or substitute a different address at one position to redirect that shareholder's cut elsewhere.
  This is the single most fund-critical validation in the entire fee-sharing lifecycle and must be implemented with
  an exact, ordered, length-checked comparison — never a set/membership check, since ordering matters for pairing
  ATAs correctly with wallet addresses.
- **Front-running / MEV on `distribute_creator_fees_v2` and the sweep instructions is low-severity** since they are
  explicitly permissionless-by-design ("anyone can call it for a given creator") and simply move already-accrued,
  deterministically-computed balances to fixed destinations — there is no economic incentive to front-run a
  transaction whose outcome doesn't depend on transaction ordering relative to other *distribute* calls (though
  ordering relative to *trade* transactions that are still accruing fees does matter for *when* funds become
  available, which is expected/benign).

### `revoke_fee_sharing_authority` / `transfer_fee_sharing_authority`
- **Cannot be security-reviewed meaningfully** given the IDL declares empty account lists and no args for both —
  any naclac implementation of these two must not proceed until their true account/arg shape is sourced (see
  `fees-06-open-questions.md`); implementing them as literal no-ops (matching the empty IDL) would silently violate
  the "revoke"/"transfer" semantics implied by their names, while guessing a plausible shape risks diverging from
  the real program's actual authorization logic — either way a wrong implementation here is a security-relevant gap
  in the fee-sharing admin-control lifecycle, not just a cosmetic omission.
