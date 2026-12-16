# Counter: behaviour every implementation must match

Each implementation (Naclac x5, Anchor v1, Anchor v2, Quasar) does exactly
this and nothing more. The harness drives all of them with the same inputs and
checks the same outcomes.

## State

`Counter` account, PDA with the seeds `[b"counter", authority]` under the program
id, where `authority` is the 32-byte address of the signer (the payer in
`initialize`). One counter per authority.

The seed contains an account address, so no framework can compute the PDA at
compile time; every implementation derives it at run time. The harness uses a
payer whose canonical bump is 255, so each derivation succeeds on its first
attempt in every framework.

| Field | Type | Bytes |
| --- | --- | --- |
| discriminator | `[u8; 8]` = `[255,176,4,245,188,253,124,25]` | 8 |
| `count` | `u64` little-endian | 8 |
| `authority` | 32-byte address | 32 |

Account data length is 48. No bump is stored.

## Instructions

Instruction data is the 8-byte discriminator and nothing else (no arguments).

| Instruction | Discriminator | Accounts, in order |
| --- | --- | --- |
| `initialize` | `[175,175,109,31,13,152,155,237]` | `payer` (signer, writable), `counter` (writable, PDA), `system_program` |
| `increment` | `[11,18,104,9,104,174,59,33]` | `authority` (signer, writable), `counter` (writable, PDA) |
| `decrement` | `[106,227,168,59,248,27,150,101]` | `authority` (signer, writable), `counter` (writable, PDA) |

- `initialize`: creates the `counter` PDA owned by the program with the
  account data length above, sets `count = 0` and `authority = payer`. Fails
  if the account already exists.
- `increment`: requires `counter.authority == authority`, else error
  `Unauthorized`. Sets `count = count.checked_add(1)`, else error `Overflow`.
  Emits `CounterIncremented`.
- `decrement`: requires `counter.authority == authority`, else error
  `Unauthorized`. Requires `count > 0`, else error `Underflow`. Sets
  `count = count - 1`. Emits `CounterDecremented`.
- In `increment` and `decrement` the `counter` address must equal the PDA for
  `[b"counter", authority]`.

## Errors

Custom error codes, same in every implementation:

| Variant | Code |
| --- | --- |
| `Unauthorized` | 6000 |
| `Underflow` | 6001 |
| `Overflow` | 6002 |

## Events

One `sol_log_data` call per event, payload = 8-byte discriminator followed by
`new_count: u64` LE and `timestamp: i64` LE (24 bytes). `timestamp` is
`Clock::unix_timestamp`.

| Event | Discriminator |
| --- | --- |
| `CounterIncremented` | `[219,181,183,220,88,58,114,198]` |
| `CounterDecremented` | `[226,125,172,123,14,241,63,92]` |

## Build profile

Every workspace: `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`,
`panic = "abort"`, `strip = true`, `overflow-checks = true`.

Every program is built one at a time with
`cargo build-sbf --tools-version v1.58 --arch v3`.

## Deviations

Anything a framework cannot match goes here, with the reason.

- Account and event encoding follows each framework's own layout: Naclac
  bytemuck, wincode or borsh as named; Anchor v1 borsh; Anchor v2 zero-copy
  (`PodU64`, `#[event(bytemuck)]`); Quasar zero-copy. The bytes the harness
  checks are identical in all of them (little-endian `u64`/`i64`, 32-byte
  address).
- Anchor uses its default features (for v2, `guardrails` on). The one change
  from an `anchor init` project is the `no-log-ix-name` feature, on by default
  in the bench programs, so Anchor does not log the instruction name. Naclac
  and Quasar log nothing outside events, and the spec only compares events.
- How each framework verifies the counter PDA is its own: Anchor derives with
  `seeds`/`bump`, Naclac with `seeds` and `bump`, Quasar with
  `address = Counter::seeds(..)`. The spec only requires that an account that
  is not the PDA is rejected. A constant seed was avoided on purpose: Naclac
  and Anchor v2 compute the bump of an all-constant PDA at compile time.
- Anchor v2 and Quasar `has_one`/`address` failures are mapped to the spec's
  `Unauthorized` code through their `@ Error` syntax.
