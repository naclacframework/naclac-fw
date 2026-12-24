//! Unit tests for `src/accounts/field/load_order.rs`.

use {super::load_order, crate::accounts::field::parser::parse_struct_fields};

fn order_of(fields: &str) -> Result<Vec<usize>, String> {
    let item: syn::ItemStruct = syn::parse_str(&format!("struct S {{ {fields} }}")).unwrap();
    let syn::Fields::Named(named) = &item.fields else {
        panic!("a struct with named fields");
    };
    let parsed = parse_struct_fields(named).unwrap();
    assert!(
        parsed.iter().all(|f| f.parse_error.is_none()),
        "every test attribute must parse"
    );
    load_order(&parsed).map_err(|e| e.to_string())
}

#[test]
fn unrelated_fields_keep_declaration_order() {
    assert_eq!(
        order_of("a: Account<A>, b: Account<B>, c: Signer").unwrap(),
        [0, 1, 2]
    );
}

#[test]
fn a_seed_reading_a_later_fields_data_loads_that_field_first() {
    let order = order_of(
        "#[account(init, payer = payer, seeds = [SEED, registry.bump.to_le_bytes().as_ref()], bump)]
         child: Account<Child>,
         #[account(mut)] payer: Signer,
         registry: Account<Registry>",
    )
    .unwrap();
    assert_eq!(order, [1, 2, 0]);
}

#[test]
fn a_seed_using_a_later_fields_address_loads_that_field_first() {
    let order = order_of(
        "#[account(seeds = [SEED, registry.address().as_ref()], bump)] entry: Account<Entry>,
         registry: Account<Registry>",
    )
    .unwrap();
    assert_eq!(order, [1, 0]);
}

#[test]
fn references_to_earlier_fields_change_nothing() {
    let order = order_of(
        "#[account(mut)] payer: Signer,
         registry: Account<Registry>,
         #[account(init, payer = payer, seeds = [SEED, registry.address().as_ref()], bump)]
         entry: Account<Entry>",
    )
    .unwrap();
    assert_eq!(order, [0, 1, 2]);
}

#[test]
fn a_token_constraint_loads_the_account_it_names_first() {
    let order = order_of(
        "#[account(mut, token::mint = mint)] vault: Account<TokenAccount>,
         mint: Account<Mint>",
    )
    .unwrap();
    assert_eq!(order, [1, 0]);
}

#[test]
fn a_plugin_constraint_loads_the_account_it_names_first() {
    let order = order_of(
        "#[account(my_vault::admin = admin)] vault: Account<Vault>,
         admin: Signer",
    )
    .unwrap();
    assert_eq!(order, [1, 0]);
}

#[test]
fn relations_are_checked_after_loading_and_never_order_fields() {
    let order = order_of(
        "#[account(maker = maker)] escrow: Account<Escrow>,
         maker: Signer",
    )
    .unwrap();
    assert_eq!(order, [0, 1]);
}

#[test]
fn a_field_naming_itself_is_not_a_cycle() {
    let order = order_of(
        "#[account(mut, seeds = [SEED, a.bump.to_le_bytes().as_ref()], bump = a.bump)]
         a: Account<A>",
    )
    .unwrap();
    assert_eq!(order, [0]);
}

#[test]
fn a_chain_of_later_fields_is_fully_ordered() {
    let order = order_of(
        "#[account(seeds = [SEED, b.address().as_ref()], bump)] a: Account<A>,
         #[account(seeds = [SEED, c.address().as_ref()], bump)] b: Account<B>,
         c: Account<C>",
    )
    .unwrap();
    assert_eq!(order, [2, 1, 0]);
}

#[test]
fn a_cycle_is_a_clear_error_naming_the_fields() {
    let message = order_of(
        "#[account(seeds = [SEED, b.address().as_ref()], bump)] a: Account<A>,
         #[account(seeds = [SEED, a.address().as_ref()], bump)] b: Account<B>",
    )
    .unwrap_err();
    assert!(message.contains("cycle"), "{message}");
    assert!(
        message.contains("`a`") && message.contains("`b`"),
        "{message}"
    );
}

#[test]
fn a_called_function_named_like_a_field_is_not_a_reference_to_it() {
    let order = order_of(
        "#[account(seeds = [b(), SEED], bump)] a: Account<A>,
         #[account(seeds = [SEED, a.address().as_ref()], bump)] b: Account<B>",
    )
    .unwrap();
    assert_eq!(order, [0, 1]);
}

#[test]
fn a_field_passed_to_a_called_function_still_loads_first() {
    let order = order_of(
        "#[account(seeds = [seed_of(&b)], bump)] a: Account<A>,
         b: Account<B>",
    )
    .unwrap();
    assert_eq!(order, [1, 0]);
}
