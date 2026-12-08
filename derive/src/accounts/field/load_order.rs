//! The order in which `#[derive(Accounts)]` loads and validates its fields.
//! A field whose load-time constraints name another field of the struct is
//! loaded after that field, so the generated code can refer to its already
//! validated local whatever the declaration order. Account slots, the IDL and
//! error codes keep using declaration order.

use {
    crate::accounts::field::parser::{ParsedField, PdaBump},
    std::collections::BTreeSet,
    syn::visit::Visit,
};

struct PathIdents<'a> {
    names: &'a mut BTreeSet<String>,
}

impl<'ast> Visit<'ast> for PathIdents<'_> {
    fn visit_expr_path(&mut self, node: &'ast syn::ExprPath) {
        if node.qself.is_none() {
            if let Some(ident) = node.path.get_ident() {
                self.names.insert(ident.to_string());
            }
        }
        syn::visit::visit_expr_path(self, node);
    }
}

/// The constraint expressions evaluated while `field` itself is being loaded.
/// Relations (`field = target`), `close` and realloc are evaluated after
/// every field has loaded, so they never constrain the load order.
fn load_time_exprs(field: &ParsedField) -> Vec<&syn::Expr> {
    let mut exprs: Vec<&syn::Expr> = Vec::new();
    if let Some(seeds) = &field.pda_seed {
        exprs.extend(seeds.exprs());
    }
    if let Some(PdaBump::Explicit(bump)) = &field.pda_bump {
        exprs.push(bump);
    }
    if let Some(init) = &field.init_config {
        exprs.push(&init.payer);
        exprs.extend(init.space.iter());
    }
    if let Some(extra) = &field.extra_accounts {
        exprs.extend(extra.elems.iter());
    }
    exprs.extend(field.plugin_constraints.iter().map(|c| &c.value));
    exprs.extend(
        [&field.pda_program, &field.owner, &field.address]
            .into_iter()
            .flatten(),
    );
    exprs
}

/// Indexes into `fields` in the order their loaders must run: each field
/// after every other field its load-time constraint expressions name, and
/// otherwise in declaration order. A name that merely matches a field adds an
/// ordering constraint and never changes what is checked. Fails when those
/// references form a cycle, which no load order can satisfy.
pub fn load_order(fields: &[ParsedField]) -> Result<Vec<usize>, syn::Error> {
    let names: Vec<String> = fields.iter().map(|f| f.ident.to_string()).collect();
    let deps: Vec<Vec<usize>> = fields
        .iter()
        .enumerate()
        .map(|(i, field)| {
            let mut used = BTreeSet::new();
            let mut visitor = PathIdents { names: &mut used };
            for expr in load_time_exprs(field) {
                visitor.visit_expr(expr);
            }
            names
                .iter()
                .enumerate()
                .filter(|(j, name)| *j != i && used.contains(*name))
                .map(|(j, _)| j)
                .collect()
        })
        .collect();

    let mut placed = vec![false; fields.len()];
    let mut order = Vec::with_capacity(fields.len());
    while order.len() < fields.len() {
        let ready = (0..fields.len()).find(|&i| !placed[i] && deps[i].iter().all(|&d| placed[d]));
        if let Some(i) = ready {
            placed[i] = true;
            order.push(i);
            continue;
        }

        let Some(start) = (0..fields.len()).find(|&i| !placed[i]) else {
            break;
        };
        let mut path = vec![start];
        let mut current = start;
        let cycle = loop {
            let Some(next) = deps[current].iter().copied().find(|&d| !placed[d]) else {
                break vec![current];
            };
            if let Some(pos) = path.iter().position(|&p| p == next) {
                break path[pos..].to_vec();
            }
            path.push(next);
            current = next;
        };
        let listed: Vec<String> = cycle.iter().map(|&i| format!("`{}`", names[i])).collect();
        return Err(syn::Error::new_spanned(
            &fields[cycle[0]].ident,
            format!(
                "Naclac Error: the constraints of {} refer to each other in a cycle; remove one \
                 of the references.",
                listed.join(", ")
            ),
        ));
    }
    Ok(order)
}

#[cfg(test)]
#[path = "../../../tests/unit/accounts/field/load_order.rs"]
mod tests;
