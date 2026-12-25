use {
    migration_client::{
        instructions::{
            build_read_vault, build_reorder_vault, build_shrink_vault, build_upgrade_optional,
            build_upgrade_vault, ReadVaultAccounts, ReorderVaultAccounts, ShrinkVaultAccounts,
            UpgradeOptionalAccounts, UpgradeVaultAccounts,
        },
        types::PROGRAM_ID,
        VAULTV1_DISCRIMINATOR, VAULTV2_DISCRIMINATOR, VAULTV3_DISCRIMINATOR, VAULTV4_DISCRIMINATOR,
    },
    naclac_client::*,
};

const BALANCE: u64 = 77;
const FEE: u64 = 30;
const DEPOSIT: u64 = 5_000_000_000;

/// The index of `vault` in the accounts of the upgrading instructions.
const VAULT_INDEX: u32 = 1;
const UNAUTHORIZED: u32 = 21;
const INVALID_DISCRIMINATOR: u32 = 22;
const NOT_MIGRATED: u32 = 40;
const ALREADY_MIGRATED: u32 = 41;

type Outcome = Result<NaclacTransactionMetadata, NaclacClientError>;

struct Fixture {
    provider: NaclacProvider,
    vault: Address,
    bump: u8,
}

/// The stored bytes of an account, which are the same in every layout.
fn stored(discriminator: &[u8], fields: &[&[u8]]) -> Vec<u8> {
    let mut bytes = discriminator.to_vec();
    for field in fields {
        bytes.extend_from_slice(field);
    }
    bytes
}

impl Fixture {
    /// A `VaultV1` of the payer that holds `extra` lamports beyond its rent.
    fn new(extra: u64) -> Self {
        let payer = load_node_wallet().expect("Failed to load local Solana keypair");
        let provider =
            NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");
        let authority = provider.payer.address();
        let (vault, bump) =
            Address::find_program_address(&[b"vault", authority.as_ref()], &PROGRAM_ID);
        let fixture = Self {
            provider,
            vault,
            bump,
        };
        let data = fixture.v1(&authority);
        let lamports = fixture.minimum(data.len()) + extra;
        fixture.store(data, &PROGRAM_ID, lamports);
        fixture
    }

    fn store(&self, data: Vec<u8>, owner: &Address, lamports: u64) {
        self.provider
            .set_account(&self.vault, data, owner, lamports)
            .expect("the vault should be stored");
    }

    fn authority(&self) -> Address {
        self.provider.payer.address()
    }

    fn v1(&self, authority: &Address) -> Vec<u8> {
        stored(
            VAULTV1_DISCRIMINATOR,
            &[authority.as_ref(), &BALANCE.to_le_bytes(), &[self.bump]],
        )
    }

    fn v2(&self) -> Vec<u8> {
        stored(
            VAULTV2_DISCRIMINATOR,
            &[
                self.authority().as_ref(),
                &BALANCE.to_le_bytes(),
                &FEE.to_le_bytes(),
                &[self.bump],
            ],
        )
    }

    fn minimum(&self, space: usize) -> u64 {
        self.provider
            .get_minimum_balance_for_rent_exemption(space)
            .expect("the rent should be known")
    }

    fn data(&self) -> Vec<u8> {
        self.provider
            .get_account(&self.vault)
            .expect("the vault should exist")
            .data
    }

    fn lamports(&self) -> u64 {
        self.provider
            .get_account(&self.vault)
            .expect("the vault should exist")
            .lamports
    }

    fn upgrade(&self, times: u8) -> Outcome {
        build_upgrade_vault(
            &self.provider,
            PROGRAM_ID,
            FEE,
            times,
            UpgradeVaultAccounts {
                authority: self.authority(),
                vault: self.vault,
                system_program: Address::default(),
            },
        )
        .send_and_confirm()
    }

    fn upgrade_optional(&self, vault: Option<Address>) -> Outcome {
        build_upgrade_optional(
            &self.provider,
            PROGRAM_ID,
            FEE,
            UpgradeOptionalAccounts {
                authority: self.authority(),
                vault,
                system_program: Address::default(),
            },
        )
        .send_and_confirm()
    }

    /// Runs `attempt`, which must fail with `code` on the vault and leave the vault as it was.
    fn fails_with(&self, code: u32, attempt: impl FnOnce() -> Outcome) {
        let before = (self.data(), self.lamports());
        let expected = 10_000 + VAULT_INDEX * 100 + code;
        match attempt() {
            Err(NaclacClientError::TransactionFailed {
                instruction_err: InstructionError::Custom(actual),
                ..
            }) => assert_eq!(actual, expected, "wrong custom error code"),
            other => panic!("expected a Custom({expected}) failure, got {other:?}"),
        }
        assert_eq!((self.data(), self.lamports()), before);
    }
}

#[test]
fn growing_keeps_the_old_values_and_charges_only_the_missing_rent() {
    let fixture = Fixture::new(0);
    fixture.upgrade(1).expect("the upgrade should succeed");
    assert_eq!(fixture.data(), fixture.v2());
    assert_eq!(fixture.lamports(), fixture.minimum(fixture.v2().len()));
}

#[test]
fn growing_a_vault_with_a_deposit_charges_nothing() {
    let fixture = Fixture::new(DEPOSIT);
    let before = fixture.lamports();
    fixture.upgrade(1).expect("the upgrade should succeed");
    assert_eq!(fixture.lamports(), before);
}

#[test]
fn a_migrated_vault_is_read_through_the_new_types_seeds() {
    let fixture = Fixture::new(0);
    fixture.upgrade(1).expect("the upgrade should succeed");
    build_read_vault(
        &fixture.provider,
        PROGRAM_ID,
        FEE,
        ReadVaultAccounts {
            authority: fixture.authority(),
            vault: fixture.vault,
        },
    )
    .send_and_confirm()
    .expect("the migrated vault should load as the new type");
}

#[test]
fn a_migrated_vault_is_not_migrated_again() {
    let fixture = Fixture::new(0);
    fixture.store(fixture.v2(), &PROGRAM_ID, DEPOSIT);
    fixture.fails_with(INVALID_DISCRIMINATOR, || fixture.upgrade(1));
}

#[test]
fn a_handler_that_does_not_migrate_exactly_once_fails() {
    let fixture = Fixture::new(0);
    fixture.fails_with(NOT_MIGRATED, || fixture.upgrade(0));
    fixture.fails_with(ALREADY_MIGRATED, || fixture.upgrade(2));
}

#[test]
fn a_vault_of_another_authority_is_not_migrated() {
    let fixture = Fixture::new(0);
    let another = Address::new_from_array([9; 32]);
    fixture.store(fixture.v1(&another), &PROGRAM_ID, DEPOSIT);
    fixture.fails_with(UNAUTHORIZED, || fixture.upgrade(1));
}

#[test]
fn a_vault_of_another_program_is_not_migrated() {
    let fixture = Fixture::new(0);
    let another = Address::new_from_array([9; 32]);
    let data = fixture.v1(&fixture.authority());
    fixture.store(data.clone(), &another, DEPOSIT);
    assert!(fixture.upgrade(1).is_err());
    assert_eq!(fixture.data(), data);
}

#[test]
fn shrinking_refunds_only_the_removed_rent_and_allows_a_later_cpi() {
    let fixture = Fixture::new(0);
    let before = fixture.minimum(fixture.v2().len()) + DEPOSIT;
    fixture.store(fixture.v2(), &PROGRAM_ID, before);
    build_shrink_vault(
        &fixture.provider,
        PROGRAM_ID,
        ShrinkVaultAccounts {
            authority: fixture.authority(),
            vault: fixture.vault,
            receiver: Address::new_from_array([7; 32]),
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("the vault should shrink after a CPI in the handler");
    let expected = stored(
        VAULTV3_DISCRIMINATOR,
        &[
            fixture.authority().as_ref(),
            &BALANCE.to_le_bytes(),
            &[fixture.bump],
        ],
    );
    assert_eq!(fixture.data(), expected);
    assert_eq!(
        fixture.lamports(),
        fixture.minimum(expected.len()) + DEPOSIT
    );
}

#[test]
fn a_vault_of_the_same_size_takes_its_new_field_order() {
    let fixture = Fixture::new(0);
    let authority = fixture.authority();
    let old = stored(
        VAULTV3_DISCRIMINATOR,
        &[authority.as_ref(), &BALANCE.to_le_bytes(), &[fixture.bump]],
    );
    fixture.store(old, &PROGRAM_ID, DEPOSIT);
    build_reorder_vault(
        &fixture.provider,
        PROGRAM_ID,
        ReorderVaultAccounts {
            authority,
            vault: fixture.vault,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("the reorder should succeed");
    let expected = stored(
        VAULTV4_DISCRIMINATOR,
        &[&[fixture.bump], &BALANCE.to_le_bytes(), authority.as_ref()],
    );
    assert_eq!(fixture.data(), expected);
    assert_eq!(fixture.lamports(), DEPOSIT);
}

#[test]
fn an_optional_vault_is_migrated_when_present() {
    let fixture = Fixture::new(0);
    fixture
        .upgrade_optional(None)
        .expect("an absent vault needs no migration");
    assert_eq!(fixture.data(), fixture.v1(&fixture.authority()));
    fixture
        .upgrade_optional(Some(fixture.vault))
        .expect("the upgrade should succeed");
    assert_eq!(fixture.data(), fixture.v2());
}
