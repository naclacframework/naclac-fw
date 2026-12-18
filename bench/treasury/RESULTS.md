# Treasury benchmark results

Compute units (CU) per instruction and deployed `.so` size, for the same
multisig treasury program written in Naclac, Anchor v1, Anchor v2 and Quasar.
Lower is better. Every implementation does exactly the same thing; the harness
checks that behaviour, including every rejected case and the exact error each
framework returns, before it records a number, so a framework that differs
cannot get a result.

The raw numbers, as machine-readable JSON, are in [results.json](results.json).

## How the numbers were produced

- CI run: `Bench` workflow, run 49944488292, commit `0738ad6` of `pending`.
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
- Anchor uses its default features, plus `no-log-ix-name`.

| Framework | Source                                               | Revision                                   |
| :-------- | :--------------------------------------------------- | :----------------------------------------- |
| Naclac    | `naclacframework/naclac-fw`, branch `pending`        | `0738ad6baf3b75afbfe9f63eb36dc18979338f82` |
| Anchor v1 | crates.io `anchor-lang`                              | `=1.2.2`                                   |
| Anchor v2 | `otter-sec/anchor`, branch `release-bump/2.0.0-rc.4` | `abde9c2e06048594c9d88bc6a28a8f23fa283967` |
| Quasar    | `blueshift-gg/quasar`, branch `master`               | `b0de7db4cd271654a2dcf78807dd865e98e0b339` |

## Solana runtime: Naclac against Anchor v1

Anchor v1 uses borsh only.

| Instruction            | Naclac bytemuck | Naclac wincode | Naclac borsh | Anchor v1 (borsh) |
| :--------------------- | --------------: | -------------: | -----------: | ----------------: |
| `create_treasury`      |           3,261 |          3,614 |        3,850 |             7,909 |
| `add_member`           |             477 |            835 |        1,193 |             1,943 |
| `remove_member`        |             561 |            868 |        1,619 |             2,290 |
| `set_status`           |             451 |            801 |        1,393 |             2,077 |
| `deposit`              |           2,463 |          2,859 |        3,415 |             5,902 |
| `propose`              |           3,012 |          3,791 |        4,716 |             8,233 |
| `approve`              |             878 |          1,587 |        2,330 |             3,007 |
| `execute`              |           4,585 |          5,394 |        6,600 |            10,512 |
| `close_proposal`       |             608 |          1,104 |        1,652 |             1,698 |
| `init_note`            |           2,491 |          2,642 |        2,813 |             5,610 |
| `resize_note`          |           2,111 |          2,229 |        2,427 |             3,976 |
| `merge_notes`          |             612 |            875 |        1,222 |             2,575 |
| **`.so` size (bytes)** |          42,848 |         55,488 |       87,648 |           264,880 |

## Pinocchio runtime: Naclac against Anchor v2 and Quasar

| Instruction            | Naclac bytemuck | Naclac wincode | Anchor v2 | Quasar |
| :--------------------- | --------------: | -------------: | --------: | -----: |
| `create_treasury`      |           2,463 |          2,871 |     2,648 |  2,537 |
| `add_member`           |             116 |            471 |       201 |    192 |
| `remove_member`        |             197 |            483 |       282 |    252 |
| `set_status`           |              96 |            414 |       182 |    182 |
| `deposit`              |           1,776 |          2,144 |     3,604 |  1,965 |
| `propose`              |           2,200 |          2,943 |     2,344 |  2,200 |
| `approve`              |             335 |            970 |       460 |    399 |
| `execute`              |           3,140 |          3,902 |     5,793 |  3,592 |
| `close_proposal`       |             107 |            600 |       201 |    155 |
| `init_note`            |           1,824 |          1,846 |     1,979 |  1,893 |
| `resize_note`          |           1,480 |          1,523 |     1,611 |  1,520 |
| `merge_notes`          |             143 |            323 |       278 |    238 |
| **`.so` size (bytes)** |          40,376 |         54,832 |    74,352 | 45,040 |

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
