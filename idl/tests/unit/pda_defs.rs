//! Unit tests for `src/pda_defs.rs`.

use {super::pda_defs, crate::IdlInstruction, serde_json::json};

fn vault_ix(name: &str, seed: &str) -> IdlInstruction {
    serde_json::from_value(json!({
        "name": name,
        "discriminator": [1],
        "accounts": [{
            "name": "vault",
            "pda": { "seeds": [
                { "kind": "const", "value": [118] },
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
