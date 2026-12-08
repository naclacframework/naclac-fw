# Launchpad: compute units and binary sizes

Compute units are from the `naclac test` lifecycle runs (`test_amm_full_lifecycle` for the AMM, and
the classic-quote launch tests for the token creator). In the AMM lifecycle every PDA bump is 255
(one search attempt). With the pool and LP account bumps below 255, `initialize` costs 34,173 CU.

Sizes are of the deployed (stripped) `.so`, built with
`cargo build-sbf --tools-version v1.58 --arch v3`, the flags the naclac CLI passes. The exact
size in KB is the byte count divided by 1024. File Explorer rounds up to the next whole KB, so
it shows slightly more.

## amm

Pinocchio runtime, bytemuck layout.

- initialize: 30940 CU
- add_liquidity: 5668 CU
- swap: 4043 CU
- remove_liquidity: 5305 CU
- Size: 60,344 bytes (58.93 KB). File Explorer shows 59 KB.

## token_creator

Pinocchio runtime, bytemuck layout.

- launch_token: 56475 CU (classic quote mint below the new mint), 56480 CU (above it)
- Size: 21,616 bytes (21.11 KB). File Explorer shows 22 KB.
