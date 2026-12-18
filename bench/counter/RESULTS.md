# Counter benchmark results

Compute units (CU) per instruction and deployed `.so` size, for the same
counter program written in Naclac, Anchor v1, Anchor v2 and Quasar. Lower is
better. Every implementation does exactly the same thing; the harness checks
that behaviour before it records a number, so a framework that differs cannot
get a result.

The raw numbers, as machine-readable JSON, are in [results.json](results.json).

## How the numbers were produced

- CI run: `Bench` workflow, run 49920083117, commit `a9348cf` of `pending`.
- Every program is built one at a time with
  `cargo build-sbf --tools-version v1.58 --arch v3`, the flags `naclac build`
  passes.
- Release profile in every workspace: `opt-level = 3`, `lto = "fat"`,
  `codegen-units = 1`, `panic = "abort"`, `strip = true`,
  `overflow-checks = true`.
- CU come from litesvm 0.18.0 (`compute_units_consumed`) and are
  deterministic: the same build gives the same numbers.
- `.so` size is the size in bytes of the stripped file in `target/deploy`.
- The counter PDA uses the runtime seeds `[b"counter", authority]`, and the
  harness uses a payer whose canonical bump is 255, so each framework's PDA
  derivation succeeds on its first attempt.

| Framework | Source                                               | Revision                                   |
| :-------- | :--------------------------------------------------- | :----------------------------------------- |
| Naclac    | `naclacframework/naclac-fw`, branch `pending`        | `a9348cfc0b57c17f531fc391e4db10357c7db105` |
| Anchor v1 | crates.io `anchor-lang`                              | `=1.2.2`                                   |
| Anchor v2 | `otter-sec/anchor`, branch `release-bump/2.0.0-rc.4` | `abde9c2e06048594c9d88bc6a28a8f23fa283967` |
| Quasar    | `blueshift-gg/quasar`, branch `master`               | `b0de7db4cd271654a2dcf78807dd865e98e0b339` |

## Solana runtime: Naclac against Anchor v1

Anchor v1 uses borsh only.

| Instruction            | Naclac bytemuck | Naclac wincode | Naclac borsh | Anchor v1 (borsh) |
| :--------------------- | --------------: | -------------: | -----------: | ----------------: |
| `initialize`           |           2,390 |          2,473 |        2,630 |             5,368 |
| `increment`            |             967 |          1,105 |        1,215 |             3,323 |
| `decrement`            |             964 |          1,102 |        1,212 |             3,325 |
| **`.so` size (bytes)** |          15,528 |         17,912 |       19,632 |           144,048 |

## Pinocchio runtime: Naclac against Anchor v2 and Quasar

| Instruction            | Naclac bytemuck | Naclac wincode | Anchor v2 | Quasar |
| :--------------------- | --------------: | -------------: | --------: | -----: |
| `initialize`           |           1,779 |          1,798 |     1,879 |  1,868 |
| `increment`            |             644 |            769 |       901 |    691 |
| `decrement`            |             646 |            773 |       903 |    694 |
| **`.so` size (bytes)** |           9,952 |         11,624 |    12,672 | 10,960 |

## What each column is

| Column                      | Directory                                   | Program                                                  |
| :-------------------------- | :------------------------------------------ | :------------------------------------------------------- |
| Naclac bytemuck (Solana)    | `naclac/programs/counter_zc`                | solana runtime, bytemuck                                 |
| Naclac wincode (Solana)     | `naclac/programs/counter_wincode`           | solana runtime, wincode                                  |
| Naclac borsh (Solana)       | `naclac/programs/counter_borsh`             | solana runtime, borsh                                    |
| Anchor v1                   | `anchor-v1`                                 | borsh accounts and events                                |
| Naclac bytemuck (Pinocchio) | `naclac/programs/counter`                   | pinocchio runtime, bytemuck                              |
| Naclac wincode (Pinocchio)  | `naclac/programs/counter_wincode_pinocchio` | pinocchio runtime, wincode                               |
| Anchor v2                   | `anchor-v2`                                 | zero-copy accounts, `#[event(bytemuck)]`, default features        |
| Quasar                      | `quasar`                                    | zero-copy accounts and events                            |

## Known differences between the frameworks

- Account and event encoding follows each framework's own layout: Naclac
  bytemuck, wincode or borsh as named; Anchor v1 borsh; Anchor v2 zero-copy
  (`PodU64`, `#[event(bytemuck)]`); Quasar zero-copy. The bytes the harness
  checks are identical in all of them (little-endian `u64` and `i64`, 32-byte
  address).
- Anchor uses its default features. The one change from an `anchor init`
  project is the `no-log-ix-name` feature, so Anchor does not log the
  instruction name. Naclac and Quasar log nothing outside events, and only the
  events are compared.
- Each framework verifies the counter PDA its own way (`seeds` and `bump` in
  Anchor and Naclac, `address = Counter::seeds(..)` in Quasar). All that is
  required is that an account that is not the PDA is rejected. A constant seed
  was avoided on purpose, because Naclac and Anchor v2 compute the bump of an
  all-constant PDA at compile time.
- Anchor v2 and Quasar report a failed owner check as the program's own
  `Unauthorized` error, through their `@ Error` syntax.

## Reproduce

Run from the repository root, with the Solana CLI installed.

```bash
OUT=bench/counter

for p in counter counter_zc counter_borsh counter_wincode counter_wincode_pinocchio; do
  cargo build-sbf \
    --manifest-path $OUT/naclac/programs/$p/Cargo.toml \
    --tools-version v1.58 --arch v3 \
    --sbf-out-dir $OUT/naclac/target/deploy
done

for fw in anchor-v1 anchor-v2 quasar; do
  cargo build-sbf \
    --manifest-path $OUT/$fw/Cargo.toml \
    --tools-version v1.58 --arch v3 \
    --sbf-out-dir $OUT/$fw/target/deploy
done

mkdir -p bench-results
cargo run --release --manifest-path $OUT/harness/Cargo.toml -- \
  $OUT bench-results/counter.json
```

The branches above move. A fresh build resolves to whatever the branch head is
at that time, so its numbers can differ from the ones recorded here. The
`Bench` workflow writes the resolved revisions next to every result.
