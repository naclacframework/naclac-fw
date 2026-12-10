//! Unit tests for `src/pda_defs.rs`.

use {
    super::pda_defs,
    crate::{IdlInstruction, IdlSeed},
    serde_json::json,
};

fn vault_ix(name: &str, seed: &str) -> IdlInstruction {
    tagged_vault_ix(name, 118, seed)
}

fn tagged_vault_ix(name: &str, tag: u8, seed: &str) -> IdlInstruction {
    serde_json::from_value(json!({
        "name": name,
        "discriminator": [1],
        "accounts": [{
            "name": "vault",
            "pda": { "seeds": [
                { "kind": "const", "value": [tag] },
                { "kind": "account", "path": seed },
            ] },
        }],
        "args": [],
    }))
    .unwrap()
}

fn names(instructions: &[IdlInstruction]) -> Vec<String> {
    pda_defs(instructions)
        .into_iter()
        .map(|def| def.name)
        .collect()
}

#[test]
fn the_same_seeds_in_every_instruction_make_one_entry_named_after_the_account() {
    let instructions = [vault_ix("deposit", "user"), vault_ix("withdraw", "user")];
    assert_eq!(names(&instructions), ["vault"]);
}

#[test]
fn different_seeds_keep_every_seed_set_named_after_its_first_instruction() {
    let instructions = [
        vault_ix("deposit", "user"),
        vault_ix("withdraw", "user"),
        vault_ix("admin_sweep", "admin"),
    ];
    assert_eq!(names(&instructions), ["deposit_vault", "admin_sweep_vault"]);
}

#[test]
fn seeds_read_back_from_the_account_itself_are_not_a_second_entry() {
    for instructions in [
        [
            vault_ix("deposit", "user"),
            vault_ix("sweep", "vault.owner"),
        ],
        [
            vault_ix("sweep", "vault.owner"),
            vault_ix("deposit", "user"),
        ],
    ] {
        let defs = pda_defs(&instructions);
        assert_eq!(defs.len(), 1);
        assert_eq!(defs[0].name, "vault");
        let IdlSeed::Account { path, .. } = &defs[0].seeds[1] else {
            panic!("the entry must keep the account seed");
        };
        assert_eq!(path, "user");
    }
}

#[test]
fn an_account_only_ever_read_back_from_itself_keeps_its_entry() {
    let instructions = [vault_ix("sweep", "vault.owner")];
    assert_eq!(names(&instructions), ["vault"]);
}

#[test]
fn a_field_of_another_account_is_a_different_seed_set() {
    for other in ["config.owner", "vault_config.owner"] {
        let instructions = [vault_ix("deposit", "user"), vault_ix("sweep", other)];
        assert_eq!(names(&instructions), ["deposit_vault", "sweep_vault"]);
    }
}

#[test]
fn a_read_back_seed_set_under_another_constant_keeps_its_entry() {
    let instructions = [
        vault_ix("deposit", "user"),
        tagged_vault_ix("sweep", 119, "vault.owner"),
    ];
    assert_eq!(names(&instructions), ["deposit_vault", "sweep_vault"]);
}

#[test]
fn two_input_seed_sets_stay_distinct_beside_a_read_back_one() {
    let instructions = [
        vault_ix("deposit", "user"),
        vault_ix("sweep", "vault.owner"),
        vault_ix("admin_sweep", "admin"),
    ];
    assert_eq!(names(&instructions), ["deposit_vault", "admin_sweep_vault"]);
}
