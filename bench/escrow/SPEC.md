# Escrow: behaviour every implementation must match

Each implementation (Naclac x5, Anchor v1, Anchor v2, Quasar) does exactly
this and nothing more. The harness drives all of them with the same inputs and
checks the same outcomes. Token handling is the SPL Token program only.

## State

`EscrowState` account, PDA with the seeds `[b"escrow", maker, id]` under the
program id: `maker` is the 32-byte address of the maker and `id` is the `u64`
instruction argument as 8 little-endian bytes. The seeds contain an address and
an argument, so no framework can compute the PDA at compile time. `make`
derives it at run time with the canonical bump search; `take` and `cancel`
verify it with the stored bump.

| Field | Type | Bytes |
| --- | --- | --- |
| discriminator | `[u8; 8]` = `[19,90,148,111,55,130,229,108]` | 8 |
| `maker` | 32-byte address | 32 |
| `mint_a` | 32-byte address | 32 |
| `mint_b` | 32-byte address | 32 |
| `amount_a` | `u64` little-endian | 8 |
| `amount_b` | `u64` little-endian | 8 |
| `bump` | `u8`, the canonical bump of the PDA | 1 |

Account data length is 121. The harness uses a maker whose canonical bump is
255 for the id it uses, so the search in `make` succeeds on its first attempt in
every framework.

## Instructions

Instruction data is the 8-byte discriminator followed by the arguments, all
`u64` little-endian.

| Instruction | Discriminator | Arguments |
| --- | --- | --- |
| `make` | `[138,227,232,77,223,166,96,197]` | `id`, `amount_a`, `amount_b` (32 bytes in all) |
| `take` | `[149,226,52,104,6,142,230,39]` | `id` (16 bytes in all) |
| `cancel` | `[232,219,223,41,219,236,220,190]` | `id` (16 bytes in all) |

Accounts, in this order:

| `make` | Flags |
| --- | --- |
| `maker` | signer, writable |
| `mint_a` | read-only |
| `mint_b` | read-only |
| `escrow_state` | writable, PDA, created by the instruction |
| `vault_token_account` | writable, an existing token account |
| `maker_token_account_a` | writable |
| `token_program` | the SPL Token program |
| `system_program` | |

| `take` | Flags |
| --- | --- |
| `taker` | signer, writable |
| `maker` | writable, not a signer |
| `mint_a` | read-only |
| `mint_b` | read-only |
| `escrow_state` | writable, PDA |
| `vault_token_account` | writable |
| `taker_token_account_a` | writable |
| `taker_token_account_b` | writable |
| `maker_token_account_b` | writable |
| `token_program` | |
| `system_program` | |

| `cancel` | Flags |
| --- | --- |
| `maker` | signer, writable |
| `mint_a` | read-only |
| `escrow_state` | writable, PDA |
| `vault_token_account` | writable |
| `maker_token_account_a` | writable |
| `token_program` | |
| `system_program` | |

### Token account requirements

A token account is valid for a role only if it has the required mint and
owner (the token authority):

| Account | Mint | Authority |
| --- | --- | --- |
| `vault_token_account` | `mint_a` | `escrow_state` |
| `maker_token_account_a` | `mint_a` | `maker` |
| `taker_token_account_a` | `mint_a` | `taker` |
| `taker_token_account_b` | `mint_b` | `taker` |
| `maker_token_account_b` | `mint_b` | `maker` |

The vault is not created by the program: it must already exist.

### `make`

1. Requires `amount_a > 0` and `amount_b > 0`, else error `ZeroAmount`.
2. Rejects `mint_a` and `mint_b` being the same account.
3. Creates `escrow_state` with the PDA and layout above, owned by the program,
   with `maker`, `mint_a`, `mint_b`, `amount_a`, `amount_b` and the canonical
   `bump`. Fails if the account already exists.
4. Transfers `amount_a` of `mint_a` from `maker_token_account_a` to
   `vault_token_account`, signed by `maker`, with the decimals of `mint_a`
   (`transfer_checked`).
5. Emits `EscrowCreated`.

### `take`

1. Rejects `taker` and `maker` being the same account.
2. `escrow_state` must be the PDA for `[b"escrow", maker, id]` at its stored
   bump, and its `mint_a` and `mint_b` must equal the `mint_a` and `mint_b`
   accounts, else error `InvalidMint`.
3. Transfers `amount_b` of `mint_b` from `taker_token_account_b` to
   `maker_token_account_b`, signed by `taker` (`transfer_checked`).
4. Transfers `amount_a` of `mint_a` from `vault_token_account` to
   `taker_token_account_a`, signed by `escrow_state` (`transfer_checked`).
5. Closes `vault_token_account`, sending its lamports to `maker`, signed by
   `escrow_state`.
6. Closes `escrow_state`, sending its lamports to `maker`.
7. Emits `EscrowExchanged`.

### `cancel`

1. `escrow_state` must be the PDA for `[b"escrow", maker, id]` at its stored
   bump, and its `mint_a` must equal the `mint_a` account, else error
   `InvalidMint`.
2. Transfers `amount_a` of `mint_a` from `vault_token_account` to
   `maker_token_account_a`, signed by `escrow_state` (`transfer_checked`).
3. Closes `vault_token_account`, sending its lamports to `maker`, signed by
   `escrow_state`.
4. Closes `escrow_state`, sending its lamports to `maker`.
5. Emits `EscrowCancelled`.

## Errors

| Variant | Code |
| --- | --- |
| `InvalidMint` | 6000 |
| `ZeroAmount` | 6001 |

A rejected duplicate account (same account for `mint_a` and `mint_b`, or for
`taker` and `maker`) fails with whatever error the framework raises for it; the
spec requires only that the transaction fails.

## Events

One `sol_log_data` call per event, payload = 8-byte discriminator followed by
the fields in order, integers little-endian, addresses as 32 bytes.

| Event | Discriminator | Fields |
| --- | --- | --- |
| `EscrowCreated` | `[70,127,105,102,92,97,7,173]` | `maker`, `amount_a`, `amount_b` (56 bytes in all) |
| `EscrowExchanged` | `[227,173,205,57,1,154,129,42]` | `taker`, `amount_a`, `amount_b` (56 bytes in all) |
| `EscrowCancelled` | `[98,241,195,122,213,0,162,161]` | `maker`, `amount_a` (48 bytes in all) |

## Build profile

Every workspace: `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`,
`panic = "abort"`, `strip = true`, `overflow-checks = true`.

Every program is built one at a time with
`cargo build-sbf --tools-version v1.58 --arch v2`.

## Why arch v2

The Counter bench is built with `--arch v3`. The Escrow bench uses `--arch v2`
for every framework, because Anchor's SPL crates (`anchor-spl`) do not link for
SBPF v3: the build fails with an incompatible object from
`spl_token_confidential_transfer_proof_extraction`, a dependency of
`spl-token-2022-interface`. It builds on v2 and v1, and it happens on both
`release-bump/2.0.0-rc.4` and `anchor-next`, for Anchor v1 and v2. When Anchor
fixes it, the Escrow bench moves to `--arch v3` and is measured again. All
frameworks always use the same architecture inside one program's results.

## Deviations

Anything a framework cannot match goes here, with the reason.

- Duplicate accounts. Naclac and Quasar reject an account that appears twice
  among the declared accounts unless its field is marked `dup`, so they reject
  the two cases above while parsing the accounts. Anchor v1 checks duplicates
  only among mutable fields of types that write back on exit. Anchor v2
  resolves a repeated account to the earlier one without an error and only
  refuses a second borrow of an account that is already exclusively borrowed.
  Neither Anchor version rejects either case by itself, so both Anchor
  programs add an explicit comparison for each case.
- Account and event encoding follows each framework's own layout, as in the
  Counter bench. The bytes the harness checks are identical in all of them.
- Anchor uses its default features (for v2, `guardrails` on). The one change
  from an `anchor init` project is the `no-log-ix-name` feature, on by default
  in the bench programs, so Anchor does not log the instruction name. Naclac
  and Quasar log nothing outside events, and the spec only compares events.
