use {
    account_groups_client::{
        instructions::{
            build_announce, build_audit_receipt, build_close_receipt, build_pay_flat,
            build_pay_grouped, build_read_vault, build_resize_receipt, build_withdraw_direct,
            build_withdraw_grouped, AnnounceAccounts, AuditReceiptAccounts, CloseReceiptAccounts,
            PayFlatAccounts, PayGroupedAccounts, ReadVaultAccounts, ResizeReceiptAccounts,
            WithdrawDirectAccounts, WithdrawGroupedAccounts,
        },
        types::PROGRAM_ID,
        VAULT_DISCRIMINATOR,
    },
    naclac_client::*,
};

const ID: u64 = 7;
const BALANCE: u64 = 5_000_000;
const AMOUNT: u64 = 1_000_000;
/// The most two instructions of one program may differ by in finding their handler.
const DISPATCH_CU: u64 = 50;

type Outcome = Result<NaclacTransactionMetadata, NaclacClientError>;

struct Fixture {
    provider: NaclacProvider,
    vault: Address,
    receipt: Address,
    receiver: Address,
    system_program: Address,
}

impl Fixture {
    /// A vault of the payer with `BALANCE`, and a receiver that does not exist yet.
    fn new() -> Self {
        let payer = load_node_wallet().expect("Failed to load local Solana keypair");
        let provider =
            NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");
        let authority = provider.payer.address();
        let (vault, bump) = Address::find_program_address(
            &[b"vault", authority.as_ref(), &ID.to_le_bytes()],
            &PROGRAM_ID,
        );
        let (receipt, _) =
            Address::find_program_address(&[b"receipt", vault.as_ref()], &PROGRAM_ID);
        let fixture = Self {
            provider,
            vault,
            receipt,
            receiver: Address::new_from_array([7; 32]),
            system_program: Address::default(),
        };
        fixture.store_vault(&authority, bump);
        fixture
    }

    fn store_vault(&self, authority: &Address, bump: u8) {
        let mut data = VAULT_DISCRIMINATOR.to_vec();
        data.extend_from_slice(authority.as_ref());
        data.extend_from_slice(&ID.to_le_bytes());
        data.extend_from_slice(&BALANCE.to_le_bytes());
        data.push(bump);
        self.provider
            .set_account(&self.vault, data, &PROGRAM_ID, 1_000_000_000)
            .expect("the vault should be stored");
    }

    fn authority(&self) -> Address {
        self.provider.payer.address()
    }

    fn data(&self, address: &Address) -> Vec<u8> {
        self.provider
            .get_account(address)
            .expect("the account should exist")
            .data
    }

    fn pay_flat(&self) -> Outcome {
        build_pay_flat(
            &self.provider,
            PROGRAM_ID,
            ID,
            AMOUNT,
            PayFlatAccounts {
                authority: self.authority(),
                vault: self.vault,
                receiver: self.receiver,
                system_program: self.system_program,
                receipt: self.receipt,
            },
        )
        .send_and_confirm()
    }

    fn pay_grouped(&self) -> Outcome {
        build_pay_grouped(
            &self.provider,
            PROGRAM_ID,
            ID,
            AMOUNT,
            PayGroupedAccounts {
                authority: self.authority(),
                vault: self.vault,
                receiver: self.receiver,
                system_program: self.system_program,
                receipt: self.receipt,
            },
        )
        .send_and_confirm()
    }

    fn resize(&self, space: u64) -> Outcome {
        build_resize_receipt(
            &self.provider,
            PROGRAM_ID,
            ID,
            space,
            ResizeReceiptAccounts {
                authority: self.authority(),
                vault: self.vault,
                receipt: self.receipt,
                system_program: self.system_program,
            },
        )
        .send_and_confirm()
    }

    fn audit(&self, receipt: Option<Address>, rest: &[Address]) -> Outcome {
        let rest: Vec<AccountMeta> = rest
            .iter()
            .map(|address| AccountMeta {
                address: *address,
                is_signer: false,
                is_writable: false,
            })
            .collect();
        build_audit_receipt(
            &self.provider,
            PROGRAM_ID,
            ID,
            rest.len() as u64,
            AuditReceiptAccounts {
                authority: self.authority(),
                vault: self.vault,
                receipt,
                rest,
            },
        )
        .send_and_confirm()
    }

    /// The `total` stored in the receipt, after its discriminator and vault address.
    fn total(&self) -> u64 {
        let data = self.data(&self.receipt);
        u64::from_le_bytes(data[40..48].try_into().expect("a receipt holds a total"))
    }

    fn read(&self, balance: u64) -> Outcome {
        build_read_vault(
            &self.provider,
            PROGRAM_ID,
            ID,
            balance,
            ReadVaultAccounts {
                authority: self.authority(),
                vault: self.vault,
            },
        )
        .send_and_confirm()
    }
}

fn failure(outcome: Outcome) -> InstructionError {
    match outcome {
        Err(NaclacClientError::TransactionFailed {
            instruction_err, ..
        }) => instruction_err,
        other => panic!("expected a failed instruction, got {other:?}"),
    }
}

/// Both instructions must refuse what `change` does to the accounts, with the same error.
fn both_refuse(change: impl Fn(&mut Fixture)) -> InstructionError {
    let mut flat = Fixture::new();
    change(&mut flat);
    let mut grouped = Fixture::new();
    change(&mut grouped);
    let expected = failure(flat.pay_flat());
    assert_eq!(failure(grouped.pay_grouped()), expected);
    expected
}

#[test]
fn a_grouped_instruction_writes_what_the_flat_one_writes() {
    let flat = Fixture::new();
    let grouped = Fixture::new();
    for _ in 0..2 {
        flat.pay_flat().expect("the flat payment should succeed");
        grouped
            .pay_grouped()
            .expect("the grouped payment should succeed");
        for address in [flat.vault, flat.receipt] {
            assert_eq!(flat.data(&address), grouped.data(&address));
        }
        for fixture in [&flat, &grouped] {
            fixture
                .provider
                .expire_blockhash()
                .expect("a new blockhash should be issued");
        }
    }
    grouped
        .read(BALANCE - 2 * AMOUNT)
        .expect("both payments should be taken from the balance");
}

#[test]
fn a_grouped_instruction_costs_what_the_flat_one_costs() {
    let flat = Fixture::new();
    let grouped = Fixture::new();
    for payment in ["first", "second"] {
        let flat_cost = flat
            .pay_flat()
            .expect("the flat payment should succeed")
            .compute_units_consumed;
        let grouped_cost = grouped
            .pay_grouped()
            .expect("the grouped payment should succeed")
            .compute_units_consumed;
        println!("{payment} payment: flat {flat_cost} CU, grouped {grouped_cost} CU");
        assert!(
            grouped_cost.abs_diff(flat_cost) <= DISPATCH_CU,
            "flat {flat_cost} CU, grouped {grouped_cost} CU"
        );
        for fixture in [&flat, &grouped] {
            fixture
                .provider
                .expire_blockhash()
                .expect("a new blockhash should be issued");
        }
    }
}

#[test]
fn a_vault_of_another_authority_is_refused_with_the_same_error() {
    let error = both_refuse(|fixture| {
        let bump = *fixture.data(&fixture.vault).last().expect("a stored bump");
        fixture.store_vault(&Address::new_from_array([9; 32]), bump);
    });
    assert_eq!(error, InstructionError::Custom(10_121));
}

#[test]
fn a_receiver_of_another_program_is_refused_with_the_same_error() {
    let error = both_refuse(|fixture| {
        fixture
            .provider
            .set_account(&fixture.receiver, Vec::new(), &PROGRAM_ID, 1_000_000_000)
            .expect("the receiver should be stored");
    });
    assert_eq!(error, InstructionError::Custom(10_204));
}

#[test]
fn a_wrong_account_of_each_group_is_refused_with_the_same_error() {
    both_refuse(|fixture| fixture.vault = fixture.receiver);
    both_refuse(|fixture| fixture.system_program = fixture.receiver);
    both_refuse(|fixture| fixture.receipt = Address::new_from_array([8; 32]));
}

#[test]
fn the_same_account_in_two_mutable_slots_is_refused_with_the_same_error() {
    both_refuse(|fixture| fixture.receiver = fixture.authority());
    both_refuse(|fixture| fixture.receiver = fixture.vault);
}

#[test]
fn a_receipt_closes_to_an_account_of_the_group() {
    let fixture = Fixture::new();
    fixture
        .pay_grouped()
        .expect("the payment should create a receipt");
    build_close_receipt(
        &fixture.provider,
        PROGRAM_ID,
        ID,
        CloseReceiptAccounts {
            authority: fixture.authority(),
            vault: fixture.vault,
            receipt: fixture.receipt,
        },
    )
    .send_and_confirm()
    .expect("the receipt should close");
    let closed = fixture.provider.get_account(&fixture.receipt);
    assert!(closed.is_err() || closed.is_ok_and(|account| account.lamports == 0));
}

#[test]
fn a_group_works_alone_and_as_the_accounts_of_an_instruction() {
    let fixture = Fixture::new();
    build_withdraw_grouped(
        &fixture.provider,
        PROGRAM_ID,
        ID,
        AMOUNT,
        WithdrawGroupedAccounts {
            authority: fixture.authority(),
            vault: fixture.vault,
        },
    )
    .send_and_confirm()
    .expect("the group should load as the only accounts");
    build_withdraw_direct(
        &fixture.provider,
        PROGRAM_ID,
        ID,
        AMOUNT,
        WithdrawDirectAccounts {
            authority: fixture.authority(),
            vault: fixture.vault,
        },
    )
    .send_and_confirm()
    .expect("the group's struct should load by itself");
    fixture
        .read(BALANCE - 2 * AMOUNT)
        .expect("both withdrawals should be saved");
}

#[test]
fn a_receipt_is_resized_and_paid_for_by_an_account_of_the_group() {
    let fixture = Fixture::new();
    fixture
        .pay_grouped()
        .expect("the payment should create a receipt");
    let size = fixture.data(&fixture.receipt).len();
    for space in [500, size] {
        fixture
            .resize(space as u64)
            .expect("the receipt should be resized");
        assert_eq!(fixture.data(&fixture.receipt).len(), space);
        let lamports = fixture
            .provider
            .get_account(&fixture.receipt)
            .expect("the receipt should exist")
            .lamports;
        let rent = fixture
            .provider
            .get_minimum_balance_for_rent_exemption(space)
            .expect("the rent should be known");
        assert_eq!(lamports, rent);
    }
}

#[test]
fn an_optional_account_of_a_group_is_saved_when_present() {
    let fixture = Fixture::new();
    fixture
        .pay_grouped()
        .expect("the payment should create a receipt");
    let others = [
        Address::new_from_array([3; 32]),
        Address::new_from_array([4; 32]),
    ];
    fixture
        .audit(None, &others)
        .expect("an absent receipt should be accepted");
    assert_eq!(fixture.total(), AMOUNT);
    fixture
        .audit(Some(fixture.receipt), &others)
        .expect("a present receipt should be accepted");
    assert_eq!(fixture.total(), AMOUNT + 1);
}

#[test]
fn a_list_after_a_group_may_not_repeat_a_mutable_account_of_the_group() {
    let fixture = Fixture::new();
    let error = failure(fixture.audit(None, &[fixture.vault]));
    assert_eq!(error, InstructionError::Custom(10_125));
}

#[test]
fn an_event_is_emitted_from_a_struct_with_a_group() {
    let fixture = Fixture::new();
    let (event_authority, _) =
        Address::find_program_address(&[b"__event_authority"], &PROGRAM_ID);
    let meta = build_announce(
        &fixture.provider,
        PROGRAM_ID,
        ID,
        AnnounceAccounts {
            authority: fixture.authority(),
            vault: fixture.vault,
            event_authority,
            program: PROGRAM_ID,
        },
    )
    .send_and_confirm()
    .expect("the event should be emitted");
    let inner = meta
        .inner_instructions
        .as_ref()
        .expect("litesvm must supply inner instructions");
    assert_eq!(inner.len(), 1);
    assert!(inner[0].data.ends_with(&BALANCE.to_le_bytes()));
}
