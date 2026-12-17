# Treasury: behaviour every implementation must match

Each implementation (Naclac x5, Anchor v1, Anchor v2, Quasar) does exactly
this and nothing more. The harness drives all of them with the same inputs and
checks the same outcomes.

## Defined by behaviour, not by stored bytes

Counter and Escrow fix the exact bytes of their accounts. Treasury cannot: the
bytemuck layouts hold the member list as a fixed-capacity vector and a
zero-copy enum, while the borsh and wincode layouts and the Anchor v1 program
hold an ordinary `Vec`, a plain enum and a `bool`, and their bytes differ. Each
implementation stores its state with the types its layout and framework use. The
harness never decodes an account. It checks state through what the program does
when it is called again (for example a second `add_member` with the same address
must fail with `AlreadyMember`), and it reads directly only what does not depend
on the layout: lamports, return data, events, closed accounts and the data
length of the note.

Every account is created at its maximum size (a treasury and a proposal hold up
to 5 addresses), so no instruction other than `resize_note` changes an account's
size. A note's data is 57 bytes.

## Accounts and addresses

All discriminators are the 8-byte sha256 defaults (`global:<instruction>`,
`account:<Name>`, `event:<Name>`).

| Account | Discriminator | PDA seeds | Holds |
| --- | --- | --- | --- |
| `Treasury` | `[238,239,123,238,89,1,168,253]` | `[b"treasury", admin]` | admin, bump, vault bump, threshold, status (`Active` or `Paused`), next proposal id, total deposited, up to 5 members |
| `Proposal` | `[26,94,189,187,116,136,53,33]` | `[b"proposal", treasury, id]` | treasury, id, proposer, recipient, amount, deadline, executed, bump, up to 5 approvals |
| `Note` | `[203,75,252,196,81,210,122,126]` | `[b"note", authority, id]` | authority, id, count, bump |
| vault | none (no data, system-owned) | `[b"vault", treasury]` | lamports only |
| event authority | none | `[b"__event_authority"]` | signs the `execute` event self-CPI |

`id` is a `u64` as 8 little-endian bytes. The treasury, proposal and note store
their canonical bump; the treasury also stores the vault's canonical bump. After
creation every PDA is verified with the stored bump. The harness uses keys whose
canonical bump is 255 for every PDA a measured instruction searches for.

## Instructions

Instruction data is the 8-byte discriminator followed by the arguments in order.
`u8`, `u64`, `i64` and addresses are little-endian fixed size, with no padding
and no length prefix.

| # | Instruction | Discriminator | Arguments |
| --- | --- | --- | --- |
| 1 | `create_treasury` | `[254,98,217,51,25,88,140,45]` | `vault_bump: u8`, `threshold: u8` |
| 2 | `add_member` | `[13,116,123,130,126,198,57,34]` | `member: address` |
| 3 | `remove_member` | `[171,57,231,150,167,128,18,55]` | `member: address` |
| 4 | `set_status` | `[181,184,224,203,193,29,177,224]` | `status: u8` (0 `Active`, 1 `Paused`) |
| 5 | `deposit` | `[242,35,198,137,82,225,242,182]` | `amount: u64` |
| 6 | `propose` | `[93,253,82,168,118,33,102,90]` | `id: u64`, `recipient: address`, `amount: u64`, `deadline: i64` |
| 7 | `approve` | `[69,74,217,36,115,117,97,76]` | none |
| 8 | `execute` | `[130,221,242,154,13,193,189,29]` | none |
| 9 | `close_proposal` | `[213,178,139,19,50,191,82,245]` | none |
| 10 | `init_note` | `[210,21,99,159,132,44,76,125]` | `id: u64` |
| 11 | `resize_note` | `[144,107,128,182,103,49,187,31]` | `new_space: u64` |
| 12 | `merge_notes` | `[64,216,100,8,81,192,32,98]` | `amount: u64` |

Accounts, in order (S = signer, W = writable):

| Instruction | Accounts |
| --- | --- |
| `create_treasury` | `admin` (S, W), `treasury` (W), `vault`, `system_program` |
| `add_member`, `remove_member`, `set_status` | `admin` (S), `treasury` (W) |
| `deposit` | `depositor` (S, W), `treasury` (W), `vault` (W), `system_program` |
| `propose` | `proposer` (S, W), `treasury` (W), `proposal` (W), `note` (W, optional), `system_program` |
| `approve` | `treasury`, `proposal` (W), then each approver as an extra account |
| `execute` | `executor` (S), `treasury` (W), `proposal` (W), `vault` (W), `recipient` (W), `system_program`, `event_authority`, `program` |
| `close_proposal` | `proposer` (S, W), `proposal` (W) |
| `init_note` | `authority` (S, W), `note` (W), `system_program` |
| `resize_note` | `authority` (S, W), `note` (W), `system_program` |
| `merge_notes` | `authority` (S), `from` (W), `to` (W) |

An absent optional `note` in `propose` is passed as the program's own address.
`event_authority` and `program` are the two accounts the event self-CPI needs;
`program` is the program's own address.

## Rules

Checks run in the order listed; the first failing check decides the error. A
custom error is a `TreasuryError` (below). A "framework error" is the error the
framework itself raises for a failed account constraint; the harness holds the
exact code of each framework per case and prints the real code of any case not
yet known.

### `create_treasury`
1. `treasury` is the PDA for `[b"treasury", admin]`, created by the instruction,
   with the canonical bump. `vault` is the PDA for `[b"vault", treasury]`.
2. `vault_bump` must equal the canonical vault bump, else a framework error (a
   seeds error).
3. `threshold` must be 1 to 5, else `InvalidThreshold`.
4. Sets admin, bumps, threshold, status `Active`, next id 0, total deposited 0,
   no members. Emits `TreasuryCreated`.

### `add_member`, `remove_member`, `set_status`
`treasury.admin` must equal `admin`, else a framework error. `admin` must sign.
- `add_member`: `AlreadyMember` if present, then `MembersFull` at 5, then adds.
- `remove_member`: `NotAMember` if absent, then `BelowThreshold` if the member
  count is not above the threshold, then removes it and keeps the order of the
  others.
- `set_status`: a `status` other than 0 or 1 fails with a framework error;
  `SameStatus` if it equals the current status; else sets it.

### `deposit`
`vault` must be the PDA for the treasury at the stored vault bump, else a
framework error. `ZeroAmount` if `amount` is 0, then `Paused` if the treasury is
paused. Transfers `amount` lamports from `depositor` to `vault` with the system
program, adds it to `total_deposited` (`Overflow` on overflow), and emits
`Deposited`.

### `propose`
`proposal` is the PDA for `[b"proposal", treasury, id]`, created by the
instruction with the canonical bump (a second `propose` with the same id fails
with a framework error, since the account exists). Then, in order:
`Paused`, `NotAMember` (the proposer must be a member), `InvalidProposalId`
(`id` must equal the treasury's next id), `ZeroAmount`, `DeadlinePassed`
(`deadline` must be greater than the clock's unix timestamp). Sets the next id to
`id + 1` (`Overflow`), stores the proposal with `executed` false and no
approvals, and, if `note` is present, requires `note.authority == proposer`
(`NotNoteAuthority`) and adds 1 to `note.count` (`Overflow`).

### `approve`
`proposal.treasury` must equal `treasury`, else a framework error. `AlreadyExecuted`
if the proposal is executed. Then for each extra account in order: it must be a
signer, else the program error `MissingRequiredSignature`; a member, else
`NotAMember`; not already an approver, else `AlreadyApproved`. Each is recorded.

### `execute`
`proposal.treasury` must equal `treasury` and `proposal.recipient` must equal
`recipient`, else framework errors. `vault` must be the PDA at the stored vault
bump, else a framework error. `recipient` and `vault` must be different accounts,
else a framework error. Then: `Paused`; `NotAMember` if `executor` is not a
current member; `AlreadyExecuted`; `NotEnoughApprovals` (the approvals that
belong to current members, fewer than the threshold: an approval by a member who
has since been removed does not count); `DeadlinePassed` (the clock's unix
timestamp must not exceed `deadline`). Subtracts `amount` from `total_deposited`
(`InsufficientFunds` on underflow), marks the proposal executed, transfers
`amount` lamports from `vault` to `recipient` signed by the vault PDA, emits
`ProposalExecuted` through the self-CPI, and sets the return data to the vault's
lamports after the transfer as 8 little-endian bytes.

### `close_proposal`
`proposal.proposer` must equal `proposer`, else a framework error.
`NotExecuted` if the proposal is not executed. Closes the proposal and sends its
lamports to `proposer`.

### `init_note`
Creates the note PDA for `[b"note", authority, id]` with 57 bytes of data,
authority, id and count 0, canonical bump. A second call fails with a framework
error.

### `resize_note`
`note.authority` must equal `authority`, else a framework error. `new_space`
must be at least 57, the size of a note: a smaller size is rejected by the
framework's own `AccountDataTooSmall` check in Naclac, Anchor v2 and Quasar,
which therefore carry no explicit check. Anchor v1 has no such check, so its
handler rejects it with `InvalidSpace`. Changes the note's data length to
`new_space` and keeps its lamports at the rent-exempt minimum for that size, as
the VM's Rent sysvar computes it, with `authority` paying any increase.

### `merge_notes`
`from.authority` and `to.authority` must equal `authority`, else framework
errors. `from` and `to` must be different accounts, else a framework error.
`InsufficientCount` if `from.count < amount`; subtracts `amount` from
`from.count` and adds it to `to.count` (`Overflow`).

## Errors

Custom error codes, same in every implementation, in this order from 6000:

| Variant | Code | Variant | Code |
| --- | --- | --- | --- |
| `InvalidThreshold` | 6000 | `AlreadyApproved` | 6011 |
| `MembersFull` | 6001 | `AlreadyExecuted` | 6012 |
| `AlreadyMember` | 6002 | `NotExecuted` | 6013 |
| `NotAMember` | 6003 | `NotEnoughApprovals` | 6014 |
| `BelowThreshold` | 6004 | `InsufficientFunds` | 6015 |
| `Paused` | 6005 | `NotNoteAuthority` | 6016 |
| `SameStatus` | 6006 | `InsufficientCount` | 6017 |
| `ZeroAmount` | 6007 | | |
| `Overflow` | 6008 | `InvalidSpace` (Anchor v1 only) | 6018 |
| `InvalidProposalId` | 6009 | | |
| `DeadlinePassed` | 6010 | | |

## Events

One `sol_log_data` call per event for `TreasuryCreated` and `Deposited`; payload
is the 8-byte discriminator followed by the fields in order, integers
little-endian, addresses as 32 bytes. `ProposalExecuted` is emitted through a
self-CPI instead: the program invokes itself, with `event_authority` signing as
its PDA, and the inner instruction's data ends with the event discriminator and
its fields. The bytes before the discriminator are the framework's own event
tag, which differs between frameworks; the harness checks only the end.

| Event | Discriminator | Fields |
| --- | --- | --- |
| `TreasuryCreated` | `[190,59,58,105,76,234,21,199]` | `admin`, `threshold: u8` (41 bytes in all) |
| `Deposited` | `[111,141,26,45,161,35,100,57]` | `depositor`, `amount: u64` (48 bytes in all) |
| `ProposalExecuted` | `[92,213,189,201,101,83,111,83]` | `id: u64`, `amount: u64`, `recipient` (56 bytes in all) |

## Build profile

Every workspace: `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`,
`panic = "abort"`, `strip = true`, `overflow-checks = true`.

Every program is built one at a time with
`cargo build-sbf --tools-version v1.58 --arch v3`.

## Differences from `examples/Treasury`

A security review of the Naclac example added four rules that the example does
not have yet: `execute` requires a member as executor, `execute` counts only
current members' approvals, `execute` rejects a recipient equal to the vault, and
`resize_note` requires at least 57 bytes. They apply to every implementation in
this bench; the first three are explicit checks, and the fourth is the
framework's own check everywhere except Anchor v1.

## Deviations

Anything a framework cannot match goes here, with the reason.

- State follows each layout's own types, as described at the top: bytemuck uses
  `FixedVec`, `ZcEnum` and `Bool`; borsh and wincode use `Vec`, a plain enum and
  `bool`; Anchor v1 uses `Vec`, an enum and `bool`; Anchor v2 and Quasar use
  their fixed-capacity pod types.
- The exact framework error codes (seeds, relation, signer, duplicate account,
  invalid argument) are each framework's own and are recorded per framework in
  the harness.
- Anchor uses its default features plus `no-log-ix-name`. Quasar at upstream
  `b0de7db` has no Treasury example, so its program is written against that
  commit's API.
