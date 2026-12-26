# Treasury benchmark results

Compute units (CU) per instruction and deployed `.so` size, for the same
multisig treasury program written in Naclac, Anchor v1, Anchor v2 and Quasar.
Lower is better. Every implementation does exactly the same thing; the harness
checks that behaviour, including every rejected case and the exact error each
framework returns, before it records a number, so a framework that differs
cannot get a result.

The raw numbers, as machine-readable JSON, are in [results.json](results.json).

## How the numbers were produced

- CI run: `Bench` workflow, run 51984187704, commit `e91e127` of `pending`.
- Every program is built one at a time with
  `cargo build-sbf --tools-version v1.58 --arch v3`, the flags `naclac build`
  passes.
- Release profile in every workspace: `opt-level = 3`, `lto = "fat"`,
  `codegen-units = 1`, `panic = "abort"`, `strip = true`,
  `overflow-checks = true`.
- CU come from litesvm 0.18.0 (`compute_units_consumed`) and are
  deterministic: the same build gives the same numbers.
- `.so` size is the size in bytes of the stripped file in `target/deploy`.
- The treasury, proposal and note PDAs use runtime seeds, and the harness uses
  an admin whose canonical bump is 255, so each framework's PDA derivation
  succeeds on its first attempt.
- Each layout uses its own natural types for the same state: the bytemuck
  programs use fixed-capacity vectors and zero-copy enums, the borsh and
  wincode programs use `Vec` with a maximum length and a plain enum.
- `resize_note` rejects a size below the account's own size. Naclac, Anchor v2
  and Quasar do that in the framework; Anchor v1 has no such check, so its
  handler does it.
- `migrate_note` uses each framework's own `Migration` account type. Anchor v2
  has none, so its program has one instruction fewer, which also makes its
  `.so` smaller.
- Anchor uses its default features, plus `no-log-ix-name`.

| Framework | Source                                               | Revision                                   |
| :-------- | :--------------------------------------------------- | :----------------------------------------- |
| Naclac    | `naclacframework/naclac-fw`, branch `pending`        | `e91e127db89b8cddb7db8efd8c9ab341daf1c7a4` |
| Anchor v1 | crates.io `anchor-lang`                              | `=1.2.2`                                   |
| Anchor v2 | `otter-sec/anchor`, branch `release-bump/2.0.0-rc.4` | `abde9c2e06048594c9d88bc6a28a8f23fa283967` |
| Quasar    | `blueshift-gg/quasar`, branch `master`               | `b0de7db4cd271654a2dcf78807dd865e98e0b339` |

## Solana runtime: Naclac against Anchor v1

Anchor v1 uses borsh only.

| Instruction            | Naclac bytemuck | Naclac wincode | Naclac borsh | Anchor v1 (borsh) |
| :--------------------- | --------------: | -------------: | -----------: | ----------------: |
| `create_treasury`      |           3,278 |          3,627 |        3,869 |             7,907 |
| `add_member`           |             468 |            831 |        1,188 |             1,947 |
| `remove_member`        |             550 |            847 |        1,627 |             2,288 |
| `set_status`           |             448 |            782 |        1,399 |             2,077 |
| `deposit`              |           2,433 |          2,816 |        3,391 |             5,902 |
| `propose`              |           3,015 |          3,777 |        4,723 |             8,231 |
| `approve`              |             867 |          1,574 |        2,345 |             3,009 |
| `execute`              |           4,540 |          5,338 |        6,585 |            10,516 |
| `close_proposal`       |             542 |            774 |        1,045 |             1,698 |
| `init_note`            |           2,493 |          2,645 |        2,819 |             5,610 |
| `resize_note`          |           2,045 |          2,144 |        2,347 |             3,974 |
| `merge_notes`          |             593 |            850 |        1,205 |             2,577 |
| `migrate_note`         |           2,093 |          2,144 |        2,389 |             4,013 |
| **`.so` size (bytes)** |          41,712 |         56,360 |       89,648 |           277,232 |

## Pinocchio runtime: Naclac against Anchor v2 and Quasar

| Instruction            | Naclac bytemuck | Naclac wincode | Anchor v2 | Quasar |
| :--------------------- | --------------: | -------------: | --------: | -----: |
| `create_treasury`      |           2,572 |          2,940 |     2,648 |  2,537 |
| `add_member`           |             129 |            485 |       201 |    192 |
| `remove_member`        |             211 |            497 |       282 |    253 |
| `set_status`           |              99 |            430 |       182 |    183 |
| `deposit`              |           1,778 |          2,161 |     3,604 |  1,965 |
| `propose`              |           2,269 |          3,030 |     2,344 |  2,201 |
| `approve`              |             353 |          1,037 |       460 |    399 |
| `execute`              |           3,157 |          3,972 |     5,793 |  3,594 |
| `close_proposal`       |             123 |            359 |       201 |    157 |
| `init_note`            |           1,891 |          1,983 |     1,979 |  1,892 |
| `resize_note`          |           1,478 |          1,523 |     1,611 |  1,518 |
| `merge_notes`          |             158 |            396 |       278 |    238 |
| `migrate_note`         |           1,514 |          1,649 |       n/a |  1,571 |
| **`.so` size (bytes)** |          39,704 |         57,072 |    74,352 | 48,504 |

## What each column is

| Column                      | Directory                                     | Program                                                    |
| :-------------------------- | :-------------------------------------------- | :--------------------------------------------------------- |
| Naclac bytemuck (Solana)    | `naclac/programs/treasury_zc`                 | solana runtime, bytemuck                                   |
| Naclac wincode (Solana)     | `naclac/programs/treasury_wincode`            | solana runtime, wincode                                    |
| Naclac borsh (Solana)       | `naclac/programs/treasury_borsh`              | solana runtime, borsh                                      |
| Anchor v1                   | `anchor-v1`                                   | borsh accounts and events                                  |
| Naclac bytemuck (Pinocchio) | `naclac/programs/treasury`                    | pinocchio runtime, bytemuck                                |
| Naclac wincode (Pinocchio)  | `naclac/programs/treasury_wincode_pinocchio`  | pinocchio runtime, wincode                                 |
| Anchor v2                   | `anchor-v2`                                   | zero-copy accounts, `#[event(bytemuck)]`, default features |
| Quasar                      | `quasar`                                      | zero-copy accounts and events                              |

## Known differences between the frameworks

- State follows each layout's own types: bytemuck uses `FixedVec`, `ZcEnum` and
  `Bool`; borsh and wincode use `Vec`, a plain enum and `bool`; Anchor v1 uses
  `Vec`, an enum and `bool`; Anchor v2 and Quasar use their fixed-capacity pod
  types. The harness never decodes an account, it checks state through what the
  program does when it is called again.

## Reproduce

Run from the repository root, with the Solana CLI installed.

```bash
OUT=bench/treasury

for p in treasury treasury_zc treasury_borsh treasury_wincode treasury_wincode_pinocchio; do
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
  $OUT bench-results/treasury.json
```

The branches above move. A fresh build resolves to whatever the branch head is
at that time, so its numbers can differ from the ones recorded here. The
`Bench` workflow writes the resolved revisions next to every result.
