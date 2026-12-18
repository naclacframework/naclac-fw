# Types lab benchmark results

What each field type and account feature costs in compute units (CU), and the
deployed `.so` size, in Naclac, Anchor v1, Anchor v2 and Quasar. Lower is
better. Every implementation does exactly the same thing; the harness checks
that behaviour, including every rejected case and the exact error each
framework returns, before it records a number, so a framework that differs
cannot get a result. A dash means the framework has no counterpart for that
type (see "Known differences" below); that group is not built there.

The raw numbers, as machine-readable JSON, are in [results.json](results.json).

## How to read the numbers

Each group has its own small account and a baseline instruction, `touch_*`,
that loads the account read-only and does nothing else. The raw number is the
whole instruction: dispatch, account parsing and validation, plus the feature.
The number above the baseline subtracts the group's `touch_*`, which is the
cost of the feature itself. `init_*`, `noop` and the event instructions have
no baseline and are reported raw only; `bump_slot_present` is compared with
`bump_slot_absent`.

`touch_scalars_mut` is a diagnostic, not a feature: it loads the same account
writable and does nothing. On the other zero-copy implementations it costs the
same as `touch_scalars` (within 1 CU); on the heap layouts it costs more, because
a writable account is serialized again when the instruction exits. On the Naclac
Solana bytemuck program it costs 25 CU **less** (656
against 681), so a read-only zero-copy account load is 25 CU dearer there than a
writable one, and writes on that program come out below the read-only baseline
(for example `set_u64`, -18). The measurement is reproducible. litesvm's
instruction trace shows the program runs 514 instructions for the read-only call
and 489 for the writable one. Both hash the seeds once and compare the same
address; the compiler outlined the address comparison into a helper function for
the read-only instantiation (call, argument spills, a combined 4-word compare)
and inlined it with early-exit compares for the writable one. It is a code
generation difference, not different work. Measured against
`touch_scalars_mut`, `set_u64` costs +7 on that program, in line with the other
zero-copy implementations (+5 to +13).

## How the numbers were produced

- CI run: `Bench` workflow, run 50384899220, commit `5961535` of `pending`.
- Every program is built one at a time with
  `cargo build-sbf --tools-version v1.58 --arch v3`, the flags `naclac build`
  passes.
- Release profile in every workspace: `opt-level = 3`, `lto = "fat"`,
  `codegen-units = 1`, `panic = "abort"`, `strip = true`,
  `overflow-checks = true`.
- CU come from litesvm 0.18.0 (`compute_units_consumed`). The harness draws a
  new random authority on every run, and the numbers of two runs can differ by a
  few CU.
- `.so` size is the size in bytes of the stripped file in `target/deploy`.
- Each group account is a PDA with the runtime seeds `[<seed>, authority]`, and
  the harness uses an authority whose canonical bump is 255 for every seed, so
  each framework's PDA derivation succeeds on its first attempt.
- Each layout uses its own natural types for the same state.
- Anchor uses its default features, plus `no-log-ix-name`.

| Framework | Source                                               | Revision                                   |
| :-------- | :--------------------------------------------------- | :----------------------------------------- |
| Naclac    | `naclacframework/naclac-fw`, branch `pending`        | `5961535ffc3237d6df7bbfc0dd0742f2a9f59fdf` |
| Anchor v1 | crates.io `anchor-lang`                              | `=1.2.2`                                   |
| Anchor v2 | `otter-sec/anchor`, branch `release-bump/2.0.0-rc.4` | `abde9c2e06048594c9d88bc6a28a8f23fa283967` |
| Quasar    | `blueshift-gg/quasar`, branch `master`               | `b0de7db4cd271654a2dcf78807dd865e98e0b339` |

## Known differences between the frameworks

- A group is built only where the framework has an idiomatic type for it, and
  nothing is worked around. Data-carrying enums exist in Naclac and Anchor v1
  only; `Option` in an account and a fixed-capacity string are missing in
  Anchor v2 (it has no `PodOption` or `PodString`). Quasar has no array of
  integers wider than a byte, so its `set_array` and `check_array` are dashes;
  its `set_bytes` and `check_bytes` use `[u8; 8]`, which every framework has.
- State follows each layout's own types: bytemuck uses pod types, `ZcEnum`,
  `Opt`, `FixedVec` and `FixedString`; borsh and wincode use plain types with
  `#[max_len]`; Anchor v1 uses borsh types; Anchor v2 uses its pod types and
  `#[pod_wrapper]`; Quasar uses `zeropod` types. The harness never decodes an
  account.
- The unit enum `Color` is `repr(u8)` in every framework, because that is all
  Anchor v2's `#[pod_wrapper]` supports.
- Anchor uses its default features plus `no-log-ix-name`.

## Solana runtime

### Raw compute units

| Instruction | Naclac bytemuck | Naclac wincode | Naclac borsh | Anchor v1 (borsh) |
| :--- | ---: | ---: | ---: | ---: |
| `touch_scalars` | 681 | 707 | 911 | 2,269 |
| `touch_scalars_mut` | 656 | 797 | 1,273 | 3,295 |
| `set_u64` | 663 | 806 | 1,288 | 3,300 |
| `check_u64` | 692 | 716 | 926 | 2,275 |
| `set_u128` | 665 | 806 | 1,292 | 3,304 |
| `check_u128` | 695 | 719 | 928 | 2,278 |
| `set_bool` | 668 | 808 | 1,287 | 3,301 |
| `check_bool` | 697 | 719 | 926 | 2,278 |
| `set_address` | 677 | 823 | 1,356 | 3,333 |
| `check_address` | 723 | 745 | 973 | 2,305 |
| `set_bytes` | 665 | 809 | 1,325 | 3,316 |
| `check_bytes` | 694 | 718 | 952 | 2,291 |
| `set_array` | 667 | 811 | 1,360 | 3,317 |
| `check_array` | 694 | 718 | 989 | 2,289 |
| `touch_colors` | 655 | 690 | 729 | 2,171 |
| `set_color` | 657 | 739 | 862 | 2,860 |
| `check_color` | 677 | 700 | 774 | 2,179 |
| `touch_actions` | 651 | 732 | 739 | 2,212 |
| `set_action` | 714 | 849 | 988 | 3,002 |
| `check_action` | 708 | 786 | 833 | 2,267 |
| `touch_maybes` | 683 | 692 | 698 | 2,170 |
| `set_some` | 668 | 791 | 856 | 2,904 |
| `clear_maybe` | 662 | 790 | 819 | 2,870 |
| `check_some` | 696 | 704 | 715 | 2,176 |
| `check_none` | 687 | 693 | 699 | 2,169 |
| `touch_scores` | 683 | 727 | 710 | 2,172 |
| `push_score` | 678 | 928 | 1,017 | 3,062 |
| `pop_score` | 697 | 875 | 1,043 | 3,105 |
| `check_scores` | 703 | 776 | 794 | 2,233 |
| `touch_labels` | 683 | 733 | 753 | 2,202 |
| `set_label` | 760 | 988 | 1,071 | 3,086 |
| `clear_label` | 682 | 960 | 1,081 | 3,115 |
| `check_label` | 726 | 883 | 1,006 | 2,418 |
| `noop` | 266 | 266 | 267 | 329 |
| `emit_log_event` | 552 | 590 | 629 | 633 |
| `emit_cpi_event` | 1,866 | 1,899 | 1,948 | 2,409 |
| `bump_slot_absent` | 401 | 401 | 410 | 564 |
| `bump_slot_present` | 647 | 691 | 795 | 2,860 |
| `check_slot` | 674 | 680 | 673 | 2,152 |
| `init_scalars` | 2,407 | 2,535 | 2,985 | 5,825 |
| `init_colors` | 2,405 | 2,475 | 2,576 | 5,363 |
| `init_actions` | 2,405 | 2,573 | 2,609 | 5,444 |
| `init_maybes` | 2,407 | 2,519 | 2,550 | 5,376 |
| `init_scores` | 2,407 | 2,575 | 2,576 | 5,404 |
| `init_labels` | 2,411 | 2,592 | 2,643 | 5,468 |
| `init_slot` | 2,407 | 2,477 | 2,536 | 5,361 |
| **`.so` size (bytes)** | 65,376 | 86,320 | 128,560 | 313,968 |

### Compute units above the group's baseline

| Instruction | Naclac bytemuck | Naclac wincode | Naclac borsh | Anchor v1 (borsh) |
| :--- | ---: | ---: | ---: | ---: |
| `touch_scalars_mut` | -25 | +90 | +362 | +1,026 |
| `set_u64` | -18 | +99 | +377 | +1,031 |
| `check_u64` | +11 | +9 | +15 | +6 |
| `set_u128` | -16 | +99 | +381 | +1,035 |
| `check_u128` | +14 | +12 | +17 | +9 |
| `set_bool` | -13 | +101 | +376 | +1,032 |
| `check_bool` | +16 | +12 | +15 | +9 |
| `set_address` | -4 | +116 | +445 | +1,064 |
| `check_address` | +42 | +38 | +62 | +36 |
| `set_bytes` | -16 | +102 | +414 | +1,047 |
| `check_bytes` | +13 | +11 | +41 | +22 |
| `set_array` | -14 | +104 | +449 | +1,048 |
| `check_array` | +13 | +11 | +78 | +20 |
| `set_color` | +2 | +49 | +133 | +689 |
| `check_color` | +22 | +10 | +45 | +8 |
| `set_action` | +63 | +117 | +249 | +790 |
| `check_action` | +57 | +54 | +94 | +55 |
| `set_some` | -15 | +99 | +158 | +734 |
| `clear_maybe` | -21 | +98 | +121 | +700 |
| `check_some` | +13 | +12 | +17 | +6 |
| `check_none` | +4 | +1 | +1 | -1 |
| `push_score` | -5 | +201 | +307 | +890 |
| `pop_score` | +14 | +148 | +333 | +933 |
| `check_scores` | +20 | +49 | +84 | +61 |
| `set_label` | +77 | +255 | +318 | +884 |
| `clear_label` | -1 | +227 | +328 | +913 |
| `check_label` | +43 | +150 | +253 | +216 |
| `bump_slot_present` | +246 | +290 | +385 | +2,296 |

## Pinocchio runtime

### Raw compute units

| Instruction | Naclac bytemuck | Naclac wincode | Anchor v2 | Quasar |
| :--- | ---: | ---: | ---: | ---: |
| `touch_scalars` | 291 | 327 | 532 | 346 |
| `touch_scalars_mut` | 292 | 409 | 531 | 345 |
| `set_u64` | 297 | 445 | 544 | 358 |
| `check_u64` | 307 | 341 | 547 | 359 |
| `set_u128` | 299 | 448 | 544 | 358 |
| `check_u128` | 311 | 343 | 548 | 364 |
| `set_bool` | 302 | 446 | 544 | 361 |
| `check_bool` | 313 | 344 | 550 | 366 |
| `set_address` | 311 | 472 | 554 | 363 |
| `check_address` | 325 | 374 | 567 | 370 |
| `set_bytes` | 299 | 447 | 542 | 356 |
| `check_bytes` | 310 | 344 | 551 | 358 |
| `set_array` | 301 | 449 | 544 | - |
| `check_array` | 310 | 345 | 566 | - |
| `touch_colors` | 290 | 296 | 534 | 344 |
| `set_color` | 285 | 352 | 547 | 362 |
| `check_color` | 309 | 309 | 555 | 363 |
| `touch_actions` | 286 | 333 | - | - |
| `set_action` | 308 | 495 | - | - |
| `check_action` | 340 | 391 | - | - |
| `touch_maybes` | 293 | 304 | - | 346 |
| `set_some` | 302 | 390 | - | 358 |
| `clear_maybe` | 300 | 362 | - | 351 |
| `check_some` | 300 | 321 | - | 363 |
| `check_none` | 296 | 305 | - | 350 |
| `touch_scores` | 293 | 363 | 532 | 347 |
| `push_score` | 320 | 553 | 555 | 368 |
| `pop_score` | 333 | 494 | 542 | 354 |
| `check_scores` | 309 | 406 | 558 | 369 |
| `touch_labels` | 293 | 369 | - | 370 |
| `set_label` | 405 | 609 | - | 483 |
| `clear_label` | 319 | 579 | - | 434 |
| `check_label` | 329 | 514 | - | 475 |
| `noop` | 26 | 25 | 88 | 71 |
| `emit_log_event` | 310 | 348 | 813 | 342 |
| `emit_cpi_event` | 1,151 | 1,177 | 1,993 | 1,457 |
| `bump_slot_absent` | 85 | 82 | 136 | 156 |
| `bump_slot_present` | 285 | 362 | 549 | 364 |
| `check_slot` | 287 | 289 | 545 | 357 |
| `init_scalars` | 1,818 | 1,835 | 1,881 | 1,857 |
| `init_colors` | 1,816 | 1,834 | 1,883 | 1,856 |
| `init_actions` | 1,816 | 1,930 | - | - |
| `init_maybes` | 1,818 | 1,879 | - | 1,857 |
| `init_scores` | 1,818 | 1,984 | 1,883 | 1,857 |
| `init_labels` | 1,822 | 1,997 | - | 1,881 |
| `init_slot` | 1,818 | 1,831 | 1,883 | 1,855 |
| **`.so` size (bytes)** | 50,968 | 73,880 | 56,600 | 80,304 |

### Compute units above the group's baseline

| Instruction | Naclac bytemuck | Naclac wincode | Anchor v2 | Quasar |
| :--- | ---: | ---: | ---: | ---: |
| `touch_scalars_mut` | +1 | +82 | -1 | -1 |
| `set_u64` | +6 | +118 | +12 | +12 |
| `check_u64` | +16 | +14 | +15 | +13 |
| `set_u128` | +8 | +121 | +12 | +12 |
| `check_u128` | +20 | +16 | +16 | +18 |
| `set_bool` | +11 | +119 | +12 | +15 |
| `check_bool` | +22 | +17 | +18 | +20 |
| `set_address` | +20 | +145 | +22 | +17 |
| `check_address` | +34 | +47 | +35 | +24 |
| `set_bytes` | +8 | +120 | +10 | +10 |
| `check_bytes` | +19 | +17 | +19 | +12 |
| `set_array` | +10 | +122 | +12 | - |
| `check_array` | +19 | +18 | +34 | - |
| `set_color` | -5 | +56 | +13 | +18 |
| `check_color` | +19 | +13 | +21 | +19 |
| `set_action` | +22 | +162 | - | - |
| `check_action` | +54 | +58 | - | - |
| `set_some` | +9 | +86 | - | +12 |
| `clear_maybe` | +7 | +58 | - | +5 |
| `check_some` | +7 | +17 | - | +17 |
| `check_none` | +3 | +1 | - | +4 |
| `push_score` | +27 | +190 | +23 | +21 |
| `pop_score` | +40 | +131 | +10 | +7 |
| `check_scores` | +16 | +43 | +26 | +22 |
| `set_label` | +112 | +240 | - | +113 |
| `clear_label` | +26 | +210 | - | +64 |
| `check_label` | +36 | +145 | - | +105 |
| `bump_slot_present` | +200 | +280 | +413 | +208 |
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
