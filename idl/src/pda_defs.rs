//! The IDL's `pdas` list: one entry per distinct PDA its instructions declare.

use crate::{IdlInstruction, IdlPda, IdlPdaDef, IdlSeed};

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

/// One `IdlPdaDef` per distinct PDA `instructions` declare. An account whose
/// PDA is the same in every instruction is named after the account; an
/// account given different seeds by different instructions gets one entry per
/// distinct seed set, named `{instruction}_{account}` after the first
/// instruction that uses it. A seed set that only reads another one back from
/// the account's own fields is not distinct. naclac-client-gen's `pda_helpers`
/// names the clients' PDA helpers by the same rule, so the two must change
/// together.
pub fn pda_defs(instructions: &[IdlInstruction]) -> Vec<IdlPdaDef> {
    let mut by_account: Vec<(&str, Vec<(&str, &IdlPda)>)> = Vec::new();
    for ix in instructions {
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
                distinct.push((ix.name.as_str(), pda));
            }
        }
    }
    by_account
        .into_iter()
        .flat_map(|(account, distinct)| {
            let mut kept = Vec::new();
            for (ix_name, pda) in &distinct {
                if !distinct.iter().any(|(_, o)| rederives(account, pda, o)) {
                    kept.push((*ix_name, *pda));
                }
            }
            let qualified = kept.len() > 1;
            kept.into_iter().map(move |(ix_name, pda)| IdlPdaDef {
                name: if qualified {
                    format!("{ix_name}_{account}")
                } else {
                    account.to_string()
                },
                seeds: pda.seeds.clone(),
                program: pda.program.clone(),
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/pda_defs.rs"]
mod tests;
