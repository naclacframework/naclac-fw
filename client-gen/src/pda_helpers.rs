//! Which PDA helpers a generated client emits, shared by the Rust and both
//! TypeScript generators so they agree on every helper and its name.

use crate::{Idl, IdlInstruction, IdlPda, IdlSeed};

/// One PDA helper: the account the PDA belongs to, the instruction whose
/// argument types its seeds are read with, and that instruction's PDA.
pub struct PdaHelper<'a> {
    pub account: &'a str,
    pub ix: &'a IdlInstruction,
    pub pda: &'a IdlPda,
    /// True when other instructions give `account` different seeds, so the
    /// helper's name carries this instruction's name too.
    pub qualified: bool,
}

impl PdaHelper<'_> {
    /// The helper's name before casing: the account's name, or
    /// `{instruction}_{account}` when `qualified`.
    pub fn base_name(&self) -> String {
        if self.qualified {
            format!("{}_{}", self.ix.name, self.account)
        } else {
            self.account.to_string()
        }
    }
}

/// Whether two seeds yield the same bytes for the same inputs: a constant by
/// its value, an argument or account by its path.
fn same_seed(a: &IdlSeed, b: &IdlSeed) -> bool {
    match (a, b) {
        (IdlSeed::Const { value: x, .. }, IdlSeed::Const { value: y, .. }) => x == y,
        (IdlSeed::Arg { path: x }, IdlSeed::Arg { path: y }) => x == y,
        (IdlSeed::Account { path: x, .. }, IdlSeed::Account { path: y, .. }) => x == y,
        _ => false,
    }
}

fn same_program(a: &IdlPda, b: &IdlPda) -> bool {
    match (&a.program, &b.program) {
        (None, None) => true,
        (Some(x), Some(y)) => same_seed(x, y),
        _ => false,
    }
}

fn same_pda(a: &IdlPda, b: &IdlPda) -> bool {
    same_program(a, b)
        && a.seeds.len() == b.seeds.len()
        && a.seeds.iter().zip(&b.seeds).all(|(x, y)| same_seed(x, y))
}

/// Whether `seed` is a field read from the data of `account` itself.
fn is_own_field(account: &str, seed: &IdlSeed) -> bool {
    let IdlSeed::Account { path, .. } = seed else {
        return false;
    };
    let field = path.strip_prefix(account);
    field.is_some_and(|rest| rest.starts_with('.'))
}

/// Whether `pda` is `other` read back from the stored fields of `account`: the
/// two differ only in seeds `pda` reads from the account's own data and
/// `other` takes as inputs. Such a PDA is no new address, because the account
/// must exist at `other` before its fields can be read.
fn rederives(account: &str, pda: &IdlPda, other: &IdlPda) -> bool {
    if same_pda(pda, other) || !same_program(pda, other) || pda.seeds.len() != other.seeds.len() {
        return false;
    }
    for (own, seed) in pda.seeds.iter().zip(&other.seeds) {
        let is_input = !matches!(seed, IdlSeed::Const { .. }) && !is_own_field(account, seed);
        let read_back = is_own_field(account, own) && is_input;
        if !read_back && !same_seed(own, seed) {
            return false;
        }
    }
    true
}

/// Every distinct PDA the instructions of `idl` declare, sorted by account
/// name and then by instruction order. An account whose PDA is the same in
/// every instruction gets one helper under its own name; an account given
/// different seeds by different instructions gets one helper per distinct
/// seed set, named after the first instruction that uses it. A seed set that
/// only reads another one back from the account's own fields is not distinct.
/// The IDL's own `pdas` list (`naclac_idl::pda_defs::pda_defs`) follows the
/// same rule, so the two must change together.
pub fn pda_helpers(idl: &Idl) -> Vec<PdaHelper<'_>> {
    let mut by_account: Vec<(&str, Vec<(&IdlInstruction, &IdlPda)>)> = Vec::new();
    for ix in &idl.instructions {
        for account in &ix.accounts {
            let Some(pda) = &account.pda else {
                continue;
            };
            let index = match by_account
                .iter()
                .position(|(name, _)| *name == account.name)
            {
                Some(index) => index,
                None => {
                    by_account.push((account.name.as_str(), Vec::new()));
                    by_account.len() - 1
                }
            };
            let distinct = &mut by_account[index].1;
            if !distinct.iter().any(|(_, seen)| same_pda(seen, pda)) {
                distinct.push((ix, pda));
            }
        }
    }
    by_account.sort_by_key(|(account, _)| *account);
    by_account
        .into_iter()
        .flat_map(|(account, distinct)| {
            let mut kept = Vec::new();
            for (ix, pda) in &distinct {
                if !distinct.iter().any(|(_, o)| rederives(account, pda, o)) {
                    kept.push((*ix, *pda));
                }
            }
            let qualified = kept.len() > 1;
            kept.into_iter().map(move |(ix, pda)| PdaHelper {
                account,
                ix,
                pda,
                qualified,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use {super::pda_helpers, crate::Idl, serde_json::json};

    fn idl(instructions: serde_json::Value) -> Idl {
        let idl = json!({
            "address": "11111111111111111111111111111111",
            "metadata": { "name": "p", "version": "0.1.0", "description": "d", "serialization": "borsh" },
            "instructions": instructions,
            "accounts": [],
            "events": [],
            "errors": [],
            "constants": [],
        });
        Idl::from_json(&idl.to_string()).unwrap()
    }

    fn vault_ix(name: &str, seed: &str) -> serde_json::Value {
        json!({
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
        })
    }

    fn names(idl: &Idl) -> Vec<String> {
        pda_helpers(idl)
            .iter()
            .map(|helper| helper.base_name())
            .collect()
    }

    #[test]
    fn the_same_seeds_in_every_instruction_make_one_helper_named_after_the_account() {
        let idl = idl(json!([
            vault_ix("deposit", "user"),
            vault_ix("withdraw", "user")
        ]));
        assert_eq!(names(&idl), ["vault"]);
    }

    #[test]
    fn different_seeds_make_one_helper_per_seed_set_named_after_its_first_instruction() {
        let idl = idl(json!([
            vault_ix("deposit", "user"),
            vault_ix("withdraw", "user"),
            vault_ix("admin_sweep", "admin"),
        ]));
        assert_eq!(names(&idl), ["deposit_vault", "admin_sweep_vault"]);
    }

    #[test]
    fn seeds_read_back_from_the_account_itself_make_no_second_helper() {
        let idl = idl(json!([
            vault_ix("sweep", "vault.owner"),
            vault_ix("deposit", "user"),
        ]));
        let helpers = pda_helpers(&idl);
        assert_eq!(names(&idl), ["vault"]);
        assert_eq!(helpers[0].ix.name, "deposit");
    }

    #[test]
    fn an_account_only_ever_read_back_from_itself_keeps_its_helper() {
        let idl = idl(json!([vault_ix("sweep", "vault.owner")]));
        assert_eq!(names(&idl), ["vault"]);
    }

    #[test]
    fn the_helpers_are_named_like_the_idls_pda_list() {
        for seeds in [
            ["user", "user", "user"],
            ["user", "admin", "user"],
            ["user", "vault.owner", "user"],
            ["vault.owner", "user", "vault.owner"],
            ["vault.owner", "vault.owner", "vault.owner"],
            ["user", "vault_config.owner", "user"],
            ["user", "vault.owner", "admin"],
        ] {
            let instructions: Vec<serde_json::Value> = seeds
                .iter()
                .enumerate()
                .map(|(i, seed)| vault_ix(&format!("ix{i}"), seed))
                .collect();
            let instructions = serde_json::Value::from(instructions);
            let parsed: Vec<naclac_idl::IdlInstruction> =
                serde_json::from_value(instructions.clone()).unwrap();
            let listed: Vec<String> = naclac_idl::pda_defs::pda_defs(&parsed)
                .into_iter()
                .map(|def| def.name)
                .collect();
            assert_eq!(names(&idl(instructions)), listed, "{seeds:?}");
        }
    }
}
