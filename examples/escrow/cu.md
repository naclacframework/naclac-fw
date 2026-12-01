# Escrow: compute units and binary sizes

Compute units are from the `naclac test` lifecycle run. The tests use ids whose escrow PDA bump is 255 (one
search attempt), so `make` is identical in both flows.

Sizes are of the deployed (stripped) `.so`, built with
`cargo build-sbf --tools-version v1.58 --arch v3`, the flags the naclac CLI passes. The exact
size in KB is the byte count divided by 1024. File Explorer rounds up to the next whole KB, so
it shows slightly more.

## escrow

Pinocchio runtime, bytemuck layout.

- make: 3688 CU
- cancel: 3266 CU
- take: 4730 CU
- Size: 25,032 bytes (24.45 KB). File Explorer shows 25 KB.

## escrow_zc

Solana runtime, bytemuck layout.

- make: 5264 CU
- cancel: 5111 CU
- take: 7493 CU
- Size: 30,920 bytes (30.20 KB). File Explorer shows 31 KB.

## escrow_borsh

Solana runtime, borsh layout.

- make: 6076 CU
- cancel: 5877 CU
- take: 8484 CU
- Size: 61,176 bytes (59.74 KB). File Explorer shows 60 KB.

## escrow_wincode

Solana runtime, wincode layout.

- make: 5932 CU
- cancel: 5712 CU
- take: 8371 CU
- Size: 39,568 bytes (38.64 KB). File Explorer shows 39 KB.

## escrow_wincode_pinocchio

Pinocchio runtime, wincode layout.

- make: 4202 CU
- cancel: 3730 CU
- take: 5474 CU
- Size: 34,640 bytes (33.83 KB). File Explorer shows 34 KB.
