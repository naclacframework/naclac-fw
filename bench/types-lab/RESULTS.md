# Types lab benchmark results

What each field type and account feature costs in compute units (CU), and the
deployed `.so` size, in Naclac, Anchor v1, Anchor v2 and Quasar. Lower is
better. Every implementation does exactly what [SPEC.md](SPEC.md) says; the
harness checks that behaviour before it records a number, so a framework that
differs cannot get a result. A dash means the framework has no counterpart for
that type (see the Support table in the spec); that group is not built there.

The raw numbers, as machine-readable JSON, are in [results.json](results.json).

## How to read the numbers

Each group has its own small account and a baseline instruction, `touch_*`,
that loads the account read-only and does nothing else. The raw number is the
whole instruction: dispatch, account parsing and validation, plus the feature.
The number above the baseline subtracts the group's `touch_*`, which is the
cost of the feature itself. `init_*`, `noop` and the event instructions have
no baseline and are reported raw only; `bump_slot_present` is compared with
`bump_slot_absent`.

A few numbers above the baseline are negative on the Naclac Solana bytemuck
program (for example `set_u64`, -18). A writable account is cheaper to load
there than the read-only baseline. The harness measured it and it is
reproducible; the cause has not been investigated.

## How the numbers were produced

- CI run: `Bench` workflow, run 50011027891, commit `7df9d88` of `pending`.
- Every program is built one at a time with
  `cargo build-sbf --tools-version v1.58 --arch v3`, the flags `naclac build`
  passes.
- Release profile in every workspace: `opt-level = 3`, `lto = "fat"`,
  `codegen-units = 1`, `panic = "abort"`, `strip = true`,
  `overflow-checks = true`.
- CU come from litesvm 0.18.0 (`compute_units_consumed`) and are
  deterministic: the same build gives the same numbers.
- `.so` size is the size in bytes of the stripped file in `target/deploy`.
- Each group account is a PDA with the runtime seeds `[<seed>, authority]`, and
  the harness uses an authority whose canonical bump is 255 for every seed, so
  each framework's PDA derivation succeeds on its first attempt.
- Each layout uses its own natural types for the same state. Naclac's `[u16; 4]`
  argument (`set_array`, `check_array`) is passed in an `#[instruction_args]`
  struct, because the zero-copy layout did not yet accept a bare array of
  non-byte elements; those two rows will be measured again with a direct
  argument.
- Anchor uses its default features, plus `no-log-ix-name`.

| Framework | Source                                               | Revision                                   |
| :-------- | :--------------------------------------------------- | :----------------------------------------- |
| Naclac    | `naclacframework/naclac-fw`, branch `pending`        | `7df9d8805dde6d58858ef3a46df5e35570dd5ce8` |
| Anchor v1 | crates.io `anchor-lang`                              | `=1.2.2`                                   |
| Anchor v2 | `otter-sec/anchor`, branch `release-bump/2.0.0-rc.4` | `abde9c2e06048594c9d88bc6a28a8f23fa283967` |
| Quasar    | `blueshift-gg/quasar`, branch `master`               | `b0de7db4cd271654a2dcf78807dd865e98e0b339` |

## Solana runtime

### Raw compute units

| Instruction | Naclac bytemuck | Naclac wincode | Naclac borsh | Anchor v1 (borsh) |
| :--- | ---: | ---: | ---: | ---: |
| `touch_scalars` | 683 | 709 | 913 | 2,271 |
| `set_u64` | 665 | 808 | 1,290 | 3,302 |
| `check_u64` | 692 | 716 | 926 | 2,275 |
| `set_u128` | 665 | 806 | 1,292 | 3,304 |
| `check_u128` | 695 | 719 | 928 | 2,278 |
| `set_bool` | 668 | 808 | 1,287 | 3,301 |
| `check_bool` | 699 | 721 | 928 | 2,280 |
| `set_address` | 677 | 823 | 1,356 | 3,333 |
| `check_address` | 723 | 745 | 973 | 2,305 |
| `set_bytes` | 665 | 809 | 1,325 | 3,316 |
| `check_bytes` | 690 | 714 | 948 | 2,287 |
| `touch_colors` | 655 | 690 | 729 | 2,171 |
| `set_color` | 657 | 739 | 862 | 2,860 |
| `check_color` | 679 | 702 | 776 | 2,181 |
| `touch_actions` | 651 | 732 | 739 | 2,212 |
| `set_action` | 714 | 849 | 988 | 3,002 |
| `check_action` | 704 | 782 | 829 | 2,263 |
| `touch_maybes` | 683 | 692 | 698 | 2,170 |
| `set_some` | 668 | 791 | 856 | 2,904 |
| `clear_maybe` | 662 | 790 | 819 | 2,870 |
| `check_some` | 698 | 706 | 717 | 2,178 |
| `check_none` | 689 | 695 | 701 | 2,171 |
| `touch_scores` | 683 | 727 | 710 | 2,172 |
| `push_score` | 678 | 928 | 1,017 | 3,062 |
| `pop_score` | 697 | 875 | 1,043 | 3,105 |
| `check_scores` | 703 | 776 | 794 | 2,233 |
| `touch_labels` | 685 | 735 | 755 | 2,204 |
| `set_label` | 758 | 986 | 1,069 | 3,084 |
| `clear_label` | 684 | 962 | 1,083 | 3,117 |
| `check_label` | 726 | 883 | 1,006 | 2,418 |
| `noop` | 266 | 266 | 267 | 329 |
| `emit_log_event` | 552 | 590 | 629 | 633 |
| `emit_cpi_event` | 1,862 | 1,895 | 1,944 | 2,407 |
| `bump_slot_absent` | 401 | 401 | 410 | 564 |
| `bump_slot_present` | 647 | 691 | 795 | 2,860 |
| `check_slot` | 674 | 680 | 673 | 2,152 |
| `set_array` | 663 | 807 | 1,348 | 3,313 |
| `check_array` | 694 | 718 | 989 | 2,289 |
| `init_scalars` | 2,409 | 2,537 | 2,987 | 5,827 |
| `init_colors` | 2,405 | 2,475 | 2,576 | 5,363 |
| `init_actions` | 2,405 | 2,573 | 2,609 | 5,444 |
| `init_maybes` | 2,407 | 2,519 | 2,550 | 5,376 |
| `init_scores` | 2,407 | 2,575 | 2,576 | 5,404 |
| `init_labels` | 2,407 | 2,588 | 2,639 | 5,464 |
| `init_slot` | 2,407 | 2,477 | 2,536 | 5,361 |
| **`.so` size (bytes)** | 65,192 | 85,376 | 128,008 | 313,320 |

### Compute units above the group's baseline

| Instruction | Naclac bytemuck | Naclac wincode | Naclac borsh | Anchor v1 (borsh) |
| :--- | ---: | ---: | ---: | ---: |
| `set_u64` | -18 | +99 | +377 | +1,031 |
| `check_u64` | +9 | +7 | +13 | +4 |
| `set_u128` | -18 | +97 | +379 | +1,033 |
| `check_u128` | +12 | +10 | +15 | +7 |
| `set_bool` | -15 | +99 | +374 | +1,030 |
| `check_bool` | +16 | +12 | +15 | +9 |
| `set_address` | -6 | +114 | +443 | +1,062 |
| `check_address` | +40 | +36 | +60 | +34 |
| `set_bytes` | -18 | +100 | +412 | +1,045 |
| `check_bytes` | +7 | +5 | +35 | +16 |
| `set_color` | +2 | +49 | +133 | +689 |
| `check_color` | +24 | +12 | +47 | +10 |
| `set_action` | +63 | +117 | +249 | +790 |
| `check_action` | +53 | +50 | +90 | +51 |
| `set_some` | -15 | +99 | +158 | +734 |
| `clear_maybe` | -21 | +98 | +121 | +700 |
| `check_some` | +15 | +14 | +19 | +8 |
| `check_none` | +6 | +3 | +3 | +1 |
| `push_score` | -5 | +201 | +307 | +890 |
| `pop_score` | +14 | +148 | +333 | +933 |
| `check_scores` | +20 | +49 | +84 | +61 |
| `set_label` | +73 | +251 | +314 | +880 |
| `clear_label` | -1 | +227 | +328 | +913 |
| `check_label` | +41 | +148 | +251 | +214 |
| `bump_slot_present` | +246 | +290 | +385 | +2,296 |
| `set_array` | -20 | +98 | +435 | +1,042 |
| `check_array` | +11 | +9 | +76 | +18 |

## Pinocchio runtime

### Raw compute units

| Instruction | Naclac bytemuck | Naclac wincode | Anchor v2 | Quasar |
| :--- | ---: | ---: | ---: | ---: |
| `touch_scalars` | 293 | 329 | 534 | 346 |
| `set_u64` | 299 | 446 | 542 | 358 |
| `check_u64` | 308 | 341 | 547 | 359 |
| `set_u128` | 299 | 448 | 544 | 358 |
| `check_u128` | 312 | 344 | 548 | 363 |
| `set_bool` | 302 | 447 | 544 | 360 |
| `check_bool` | 315 | 345 | 552 | 366 |
| `set_address` | 311 | 471 | 554 | 363 |
| `check_address` | 325 | 374 | 567 | 370 |
| `set_bytes` | 299 | 446 | 544 | 356 |
| `check_bytes` | 307 | 340 | 549 | 358 |
| `touch_colors` | 290 | 296 | 534 | 344 |
| `set_color` | 285 | 352 | 547 | 362 |
| `check_color` | 311 | 311 | 557 | 363 |
| `touch_actions` | 286 | 333 | - | - |
| `set_action` | 308 | 491 | - | - |
| `check_action` | 336 | 387 | - | - |
| `touch_maybes` | 293 | 304 | - | 346 |
| `set_some` | 302 | 390 | - | 358 |
| `clear_maybe` | 300 | 362 | - | 351 |
| `check_some` | 302 | 324 | - | 363 |
| `check_none` | 298 | 307 | - | 350 |
| `touch_scores` | 293 | 363 | 532 | 346 |
| `push_score` | 320 | 554 | 555 | 368 |
| `pop_score` | 333 | 495 | 542 | 354 |
| `check_scores` | 309 | 407 | 558 | 369 |
| `touch_labels` | 295 | 372 | - | 370 |
| `set_label` | 403 | 608 | - | 483 |
| `clear_label` | 321 | 581 | - | 434 |
| `check_label` | 329 | 515 | - | 475 |
| `noop` | 26 | 25 | 88 | 71 |
| `emit_log_event` | 310 | 348 | 811 | 342 |
| `emit_cpi_event` | 1,147 | 1,173 | 1,989 | 1,457 |
| `bump_slot_absent` | 85 | 82 | 136 | 156 |
| `bump_slot_present` | 285 | 364 | 549 | 364 |
| `check_slot` | 287 | 289 | 543 | 357 |
| `set_array` | 297 | 444 | 542 | - |
| `check_array` | 311 | 345 | 566 | - |
| `init_scalars` | 1,820 | 1,837 | 1,883 | 1,857 |
| `init_colors` | 1,816 | 1,834 | 1,883 | 1,856 |
| `init_actions` | 1,816 | 1,930 | - | - |
| `init_maybes` | 1,818 | 1,878 | - | 1,857 |
| `init_scores` | 1,818 | 1,984 | 1,883 | 1,857 |
| `init_labels` | 1,818 | 1,993 | - | 1,881 |
| `init_slot` | 1,818 | 1,831 | 1,883 | 1,855 |
| **`.so` size (bytes)** | 50,840 | 73,088 | 55,712 | 78,936 |

### Compute units above the group's baseline

| Instruction | Naclac bytemuck | Naclac wincode | Anchor v2 | Quasar |
| :--- | ---: | ---: | ---: | ---: |
| `set_u64` | +6 | +117 | +8 | +12 |
| `check_u64` | +15 | +12 | +13 | +13 |
| `set_u128` | +6 | +119 | +10 | +12 |
| `check_u128` | +19 | +15 | +14 | +17 |
| `set_bool` | +9 | +118 | +10 | +14 |
| `check_bool` | +22 | +16 | +18 | +20 |
| `set_address` | +18 | +142 | +20 | +17 |
| `check_address` | +32 | +45 | +33 | +24 |
| `set_bytes` | +6 | +117 | +10 | +10 |
| `check_bytes` | +14 | +11 | +15 | +12 |
| `set_color` | -5 | +56 | +13 | +18 |
| `check_color` | +21 | +15 | +23 | +19 |
| `set_action` | +22 | +158 | - | - |
| `check_action` | +50 | +54 | - | - |
| `set_some` | +9 | +86 | - | +12 |
| `clear_maybe` | +7 | +58 | - | +5 |
| `check_some` | +9 | +20 | - | +17 |
| `check_none` | +5 | +3 | - | +4 |
| `push_score` | +27 | +191 | +23 | +22 |
| `pop_score` | +40 | +132 | +10 | +8 |
| `check_scores` | +16 | +44 | +26 | +23 |
| `set_label` | +108 | +236 | - | +113 |
| `clear_label` | +26 | +209 | - | +64 |
| `check_label` | +34 | +143 | - | +105 |
| `bump_slot_present` | +200 | +282 | +413 | +208 |
| `set_array` | +4 | +115 | +8 | - |
| `check_array` | +18 | +16 | +32 | - |
## What each column is

| Column                      | Directory                                       | Program                                                    |
| :-------------------------- | :---------------------------------------------- | :--------------------------------------------------------- |
| Naclac bytemuck (Solana)    | `naclac/programs/types_lab_zc`                  | solana runtime, bytemuck                                   |
| Naclac wincode (Solana)     | `naclac/programs/types_lab_wincode`             | solana runtime, wincode                                    |
| Naclac borsh (Solana)       | `naclac/programs/types_lab_borsh`               | solana runtime, borsh                                      |
| Anchor v1                   | `anchor-v1`                                     | borsh accounts and events                                  |
| Naclac bytemuck (Pinocchio) | `naclac/programs/types_lab`                     | pinocchio runtime, bytemuck                                |
| Naclac wincode (Pinocchio)  | `naclac/programs/types_lab_wincode_pinocchio`   | pinocchio runtime, wincode                                 |
| Anchor v2                   | `anchor-v2`                                     | zero-copy accounts, `#[event(bytemuck)]`, default features |
| Quasar                      | `quasar`                                        | zero-copy accounts and events                              |

## Reproduce

Run from the repository root, with the Solana CLI installed.

```bash
OUT=bench/types-lab

for p in types_lab types_lab_zc types_lab_borsh types_lab_wincode types_lab_wincode_pinocchio; do
  cargo build-sbf     --manifest-path $OUT/naclac/programs/$p/Cargo.toml     --tools-version v1.58 --arch v3     --sbf-out-dir $OUT/naclac/target/deploy
done

for fw in anchor-v1 anchor-v2 quasar; do
  cargo build-sbf     --manifest-path $OUT/$fw/Cargo.toml     --tools-version v1.58 --arch v3     --sbf-out-dir $OUT/$fw/target/deploy
done

mkdir -p bench-results
cargo run --release --manifest-path $OUT/harness/Cargo.toml --   $OUT bench-results/types-lab.json
```

The branches above move. A fresh build resolves to whatever the branch head is
at that time, so its numbers can differ from the ones recorded here. The
`Bench` workflow writes the resolved revisions next to every result.
