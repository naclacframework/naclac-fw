# Cross-Program Shared Account Layouts

Records decisions about `pump_fees` reading account state owned by other programs in this same benchmark
(`pump`, and later `pump_amm`), since these are naclac reimplementations we build ourselves — not the real
deployed Solana programs — so their exact zero-copy byte layout is a decision we make once and must keep
consistent across programs, not something we can look up from real IDL bytes.

## `pump_fees::initialize_fee_program_global` reads `pump::Global.authority`

**Why**: per `fees-05-security-considerations.md`, `FeeProgramGlobal`'s bootstrap trust is anchored to
`pump`'s own `Global.authority` — whoever controls the bonding-curve program's global authority can bootstrap
the fee program's global authority too. This requires `pump_fees` to read a field out of an account owned by
`pump`, a different program.

**This is a plain account-data read, not a CPI.** Solana hands every program in a transaction read access to
every account's raw bytes regardless of ownership — CPI is only needed to invoke another program's instruction
logic or to write to an account you don't own. Reading `pump_global.authority` needs neither; it's an
owner-checked, PDA-checked, read-only account load, exactly like reading any other non-owned account.

**The real program's approach** (confirmed via `pump-public-docs/idl/pump_fees.json`): the real Anchor
`pump_fees` doesn't import `pump`'s crate either — its own IDL independently re-declares the `Global` type
under its own `types` array. We do the same, deliberately.

**Our approach**: `pump_fees` keeps a local, minimal mirror of `pump::Global` —
`examples/pump-fun-program/pump-fees/programs/pump_fees/src/components/pump_global.rs`:

```rust
#[component]
pub struct Global {
    pub _reserved_leading: [u8; 1],
    pub authority: Address,
}
```

Only `authority` is modeled — the one field `initialize_fee_program_global` actually reads. The leading
`[u8; 1]` placeholder exists so `authority` lands at the same byte offset the real `pump.json` IDL shows
(`initialized: bool` at offset 0, `authority: pubkey` immediately after) — kept even though we don't reimplement
`initialized` itself, purely to preserve the offset.

**Binding constraint on the future `pump` build**: when `pump`'s own `Global` component is actually built
(`examples/pump-fun-program/pump-bonding-curve`), its `authority` field must be positioned so this mirror keeps
reading the right bytes — i.e. `authority` must be the field immediately following whatever 1-byte-or-larger
field(s) precede it, matching this mirror's offset. Since both programs are ours to design, there's no real risk
of drift as long as this file is updated in lockstep if `pump::Global`'s leading layout ever changes. If `pump`'s
real `Global` ends up needing a different leading layout than one reserved byte, update
`_reserved_leading`'s size here to match — `AccountLoader<T>::load`'s size check is `data.len() >= size_of::<Self>()
+ disc_len`, so a mirror smaller than the real struct is always safe; a mirror that's the wrong *shape* (fields
in the wrong order) is not.

**Reading it — account struct** (`initialize_fee_program_global.rs`):

```rust
#[account(seeds = [PUMP_GLOBAL_SEED], seeds::program = PUMP_PROGRAM_ID, owner = PUMP_PROGRAM_ID)]
pub pump_global: Account<Global>,
```

`owner = PUMP_PROGRAM_ID` is required and deliberately overrides naclac's default same-program owner check
(which would otherwise wrongly expect `pump_global` to be owned by `pump_fees` itself).

## Framework fix this required: PDA precompute now works for foreign `seeds::program`

naclac bans on-chain `find_program_address` outright. For same-program PDAs with fully literal seeds (like
`pump_global`'s `[b"global"]`), naclac-macros already had a proc-macro-time precompute path
(`naclac-macros/src/instruction/security.rs`) that resolves the PDA once at compile time via a text-scan of
`Naclac.toml` — but it *unconditionally* skipped precompute whenever `seeds::program = X` (a foreign program
override) was present, forcing a fallback to a dynamic hash-and-compare check that still needs an explicit,
manually-supplied bump value.

Generalized 2026-07-23: precompute now also applies when `X` resolves to a literal address via the same kind
of best-effort source-scan already used for literal seed bytes — e.g. `seeds::program = PUMP_PROGRAM_ID` where
`PUMP_PROGRAM_ID` is declared elsewhere in the crate's `src/` as `const PUMP_PROGRAM_ID: Address =
address!("...")`. New function: `resolve_program_id_literal` in `security.rs`. Any `pda_program` expression
that isn't resolvable this way (a runtime value, a method call, a genuinely cross-crate constant) still falls
through to the dynamic path unchanged — this only ever *adds* cases that get precomputed, never changes what an
already-successful precompute verifies. This is why `pump_global`'s account attribute needs no `bump` at all —
precompute means the address comparison alone is the whole check.

## Instructions still blocked on `pump` being built

Beyond `initialize_fee_program_global` (now unblocked via the mirror above), these `pump_fees` instructions also
read `pump`'s `global`/`bonding_curve` PDAs and remain deferred until `pump` itself exists:
`create_fee_sharing_config`, `reset_fee_sharing_config` / `_v2`, `update_fee_shares` / `_v2`. They'll likely need
their own minimal mirrors (`bonding_curve.creator`, at minimum) following the same pattern once reached.
