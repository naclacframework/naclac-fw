# Escrow benchmark results

Compute units (CU) per instruction and deployed `.so` size, for the same
escrow program written in Naclac, Anchor v1, Anchor v2 and Quasar. Lower is
better. Every implementation does exactly the same thing; the harness checks
that behaviour before it records a number, so a framework that differs cannot
get a result.

The raw numbers, as machine-readable JSON, are in [results.json](results.json).

## Built with arch v2, not v3

Every program here is built with `--arch v2`. Anchor's SPL crates
(`anchor-spl`) currently fail to link for SBPF v3: the build stops with an
incompatible object from `spl_token_confidential_transfer_proof_extraction`, a
dependency of `spl-token-2022-interface`. That happens for Anchor v1 and
Anchor v2, on `release-bump/2.0.0-rc.4` and on `anchor-next`, and the same
programs link on v2 and v1. All frameworks use the same arch, so the columns
compare with each other. The Counter bench does not use SPL crates and is built
with `--arch v3`. When Anchor fixes this, the Escrow bench moves to `--arch v3`
and is measured again.

## How the numbers were produced

- CI run: `Bench` workflow, run 49920083117, commit `a9348cf` of `pending`.
- Every program is built one at a time with
  `cargo build-sbf --tools-version v1.58 --arch v2`.
- Release profile in every workspace: `opt-level = 3`, `lto = "fat"`,
  `codegen-units = 1`, `panic = "abort"`, `strip = true`,
  `overflow-checks = true`.
- CU come from litesvm 0.18.0 (`compute_units_consumed`) and are
  deterministic: the same build gives the same numbers. The token program
  that litesvm loads is the same for every framework.
- `.so` size is the size in bytes of the stripped file in `target/deploy`.
- The escrow PDA uses the runtime seeds `[b"escrow", maker, id]`, and the
  harness uses a maker whose canonical bump is 255, so each framework's PDA
  derivation succeeds on its first attempt.
- Anchor uses its default features, plus `no-log-ix-name`. The Anchor v1
  program uses `anchor-spl` with only the `token`, `mint` and `solana-v3`
  features (classic SPL Token, like the other escrows). The Quasar program
  pins `zeropod = "=0.3.3"`, because Quasar at that commit does not build from
  a fresh dependency resolve.

| Framework | Source                                               | Revision                                   |
| :-------- | :--------------------------------------------------- | :----------------------------------------- |
| Naclac    | `naclacframework/naclac-fw`, branch `pending`        | `a9348cfc0b57c17f531fc391e4db10357c7db105` |
| Anchor v1 | crates.io `anchor-lang`, `anchor-spl`                | `=1.2.2`                                   |
| Anchor v2 | `otter-sec/anchor`, branch `release-bump/2.0.0-rc.4` | `abde9c2e06048594c9d88bc6a28a8f23fa283967` |
| Quasar    | `blueshift-gg/quasar`, branch `master`               | `b0de7db4cd271654a2dcf78807dd865e98e0b339` |

## Solana runtime: Naclac against Anchor v1

Anchor v1 uses borsh only.

| Instruction            | Naclac bytemuck | Naclac wincode | Naclac borsh | Anchor v1 (borsh) |
| :--------------------- | --------------: | -------------: | -----------: | ----------------: |
| `make`                 |           5,509 |          6,090 |        6,318 |            11,064 |
| `take`                 |           7,840 |          8,600 |        8,822 |            15,791 |
| `cancel`               |           5,322 |          5,842 |        6,084 |             9,844 |
| **`.so` size (bytes)** |          30,472 |         39,128 |       61,560 |           213,448 |

## Pinocchio runtime: Naclac against Anchor v2 and Quasar

| Instruction            | Naclac bytemuck | Naclac wincode | Anchor v2 | Quasar |
| :--------------------- | --------------: | -------------: | --------: | -----: |
| `make`                 |           3,727 |          4,242 |     8,803 |  3,769 |
| `take`                 |           4,706 |          5,528 |    17,837 |  4,731 |
| `cancel`               |           3,253 |          3,774 |    11,870 |  3,313 |
| **`.so` size (bytes)** |          26,720 |         35,400 |    66,888 | 30,392 |

## What each column is

| Column                      | Directory                                     | Program                                                   |
| :-------------------------- | :-------------------------------------------- | :-------------------------------------------------------- |
| Naclac bytemuck (Solana)    | `naclac/programs/escrow_zc`                   | solana runtime, bytemuck                                  |
| Naclac wincode (Solana)     | `naclac/programs/escrow_wincode`              | solana runtime, wincode                                   |
| Naclac borsh (Solana)       | `naclac/programs/escrow_borsh`                | solana runtime, borsh                                     |
| Anchor v1                   | `anchor-v1`                                   | borsh accounts and events                                 |
| Naclac bytemuck (Pinocchio) | `naclac/programs/escrow`                      | pinocchio runtime, bytemuck                               |
| Naclac wincode (Pinocchio)  | `naclac/programs/escrow_wincode_pinocchio`    | pinocchio runtime, wincode                                |
| Anchor v2                   | `anchor-v2`                                   | zero-copy accounts, `#[event(bytemuck)]`, default features |
| Quasar                      | `quasar`                                      | zero-copy accounts and events                             |

## Known differences between the frameworks

- Duplicate accounts. Naclac and Quasar reject an account that appears twice
  among the declared accounts unless its field is marked `dup`, so they reject
  the same account being passed as `mint_a` and `mint_b`, and as `taker` and
  `maker`, while parsing the accounts. Anchor v1 checks duplicates only among
  mutable fields of types that write back on exit. Anchor v2 resolves a
  repeated account to the earlier one without an error and only refuses a
  second borrow of an account that is already exclusively borrowed. Neither
  Anchor version rejects either case by itself, so both Anchor programs add an
  explicit comparison for each case.
- Account and event encoding follows each framework's own layout, as in the
  Counter bench. The bytes the harness checks are identical in all of them.
- Anchor uses its default features. The one change from an `anchor init`
  project is the `no-log-ix-name` feature, so Anchor does not log the
  instruction name. Naclac and Quasar log nothing outside events, and only the
  events are compared.

## Reproduce

Run from the repository root, with the Solana CLI installed.

```bash
OUT=bench/escrow

for p in escrow escrow_zc escrow_borsh escrow_wincode escrow_wincode_pinocchio; do
  cargo build-sbf \
    --manifest-path $OUT/naclac/programs/$p/Cargo.toml \
    --tools-version v1.58 --arch v2 \
    --sbf-out-dir $OUT/naclac/target/deploy
done

for fw in anchor-v1 anchor-v2 quasar; do
  cargo build-sbf \
    --manifest-path $OUT/$fw/Cargo.toml \
    --tools-version v1.58 --arch v2 \
    --sbf-out-dir $OUT/$fw/target/deploy
done

mkdir -p bench-results
cargo run --release --manifest-path $OUT/harness/Cargo.toml -- \
  $OUT bench-results/escrow.json
```

The branches above move. A fresh build resolves to whatever the branch head is
at that time, so its numbers can differ from the ones recorded here. The
`Bench` workflow writes the resolved revisions next to every result.
