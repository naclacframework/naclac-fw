//! Unit tests for `src/accounts/group.rs`.

use {
    super::{flatten, helper_macro, next_call, resolve_at_call_site, Collected, Flat},
    crate::accounts::{expand_struct, named_fields},
    quote::{quote, ToTokens},
    syn::DeriveInput,
};

const TRANSFER: &str = "#[instruction(id: u64)] struct Transfer {
    #[account(mut)] payer: Signer,
    #[account(mint::authority = payer)] mint: Account<Mint>
}";

fn parse(source: &str) -> DeriveInput {
    syn::parse_str(source).unwrap()
}

fn try_flatten(outer: &str, groups: &[&str]) -> syn::Result<Flat> {
    let outer = parse(outer);
    let groups: Vec<DeriveInput> = groups.iter().map(|group| parse(group)).collect();
    flatten(&outer, named_fields(&outer)?, &groups)
}

fn error_of(outer: &str, groups: &[&str]) -> String {
    match try_flatten(outer, groups) {
        Ok(_) => panic!("this must be rejected: {outer}"),
        Err(error) => error.to_string(),
    }
}

/// An outer struct with the `Transfer` group and one account that has `check`.
fn with_check(check: &str) -> String {
    format!(
        "#[instruction(id: u64)] struct Outer {{
            #[account(group)] transfer: Transfer,
            #[account({check})] vault: Account<Vault>
        }}"
    )
}

#[test]
fn a_groups_accounts_take_the_place_of_its_field() {
    let flat = try_flatten(
        "#[instruction(id: u64)] struct Outer {
            first: Signer,
            #[account(group)] transfer: Transfer,
            last: Signer
        }",
        &[TRANSFER],
    )
    .unwrap();
    let names: Vec<String> = flat
        .fields
        .named
        .iter()
        .filter_map(|field| field.ident.as_ref().map(ToString::to_string))
        .collect();
    assert_eq!(names, ["first", "payer", "mint", "last"]);
    let groups: Vec<bool> = flat.groups.iter().map(Option::is_some).collect();
    assert_eq!(groups, [false, true, true, false]);
}

#[test]
fn a_groups_account_is_named_directly_in_the_flat_checks() {
    for (written, expected) in [
        ("close = transfer.payer", "close = payer"),
        (
            "seeds = Vault::seeds(id, transfer.mint.address()), bump",
            "seeds = Vault::seeds(id, mint.address()), bump",
        ),
        (
            "address = other.transfer.payer",
            "address = other.transfer.payer",
        ),
        ("transfer = transfer.payer", "transfer = payer"),
        (
            "seeds = Vault::<A, B>::seeds(transfer.payer), bump",
            "seeds = Vault::<A, B>::seeds(payer), bump",
        ),
        ("address = transfer(id)", "address = transfer(id)"),
        ("address = keys::transfer", "address = keys::transfer"),
    ] {
        let flat = try_flatten(&with_check(written), &[TRANSFER]).unwrap();
        let attr = &flat.fields.named.last().unwrap().attrs[0];
        let expected: proc_macro2::TokenStream = expected.parse().unwrap();
        assert_eq!(
            attr.to_token_stream().to_string(),
            quote! { #[account(#expected)] }.to_string()
        );
    }
}

#[test]
fn a_group_must_be_named_with_one_of_its_accounts() {
    let message = error_of(&with_check("close = transfer.owner"), &[TRANSFER]);
    assert!(message.contains("group `transfer` has no account `owner`"));
    let message = error_of(&with_check("close = transfer"), &[TRANSFER]);
    assert!(message.contains("`transfer` is a group, not an account"));
}

#[test]
fn a_group_field_takes_no_other_key_and_only_a_plain_type() {
    let outer = |field: &str| format!("struct Outer {{ {field} }}");
    for field in [
        "#[account(group, mut)] transfer: Transfer",
        "#[account(mut)] #[account(group)] transfer: Transfer",
    ] {
        let message = error_of(&outer(field), &[TRANSFER]);
        assert!(message.contains("`#[account(group)]` takes no other key"));
    }
    for ty in ["Option<Transfer>", "Box<Transfer>", "(Transfer,)"] {
        let field = format!("#[account(group)] transfer: {ty}");
        let message = error_of(&outer(&field), &[TRANSFER]);
        assert!(message.contains("a group's type is the plain name"), "{ty}");
    }
}

#[test]
fn a_relation_called_group_is_not_a_group() {
    let outer = parse("struct Outer { #[account(group = owner)] vault: Account<Vault> }");
    let call = next_call(&quote! { #outer }, named_fields(&outer).unwrap(), &[]).unwrap();
    assert!(call.is_none());
}

#[test]
fn a_struct_only_an_instruction_can_have_is_not_a_group() {
    let outer = "struct Outer { #[account(group)] inner: Inner }";
    for (inner, why) in [
        ("struct Inner { list: Remaining<Signer> }", "`Remaining`"),
        (
            "#[__naclac_event_cpi] struct Inner { a: Signer }",
            "#[event_cpi]",
        ),
        (
            "struct Inner { #[account(group)] other: Other }",
            "a group of its own",
        ),
        ("struct Inner {}", "declares no accounts"),
        ("struct Inner(Signer);", "no named fields"),
        ("enum Inner { A }", "not a struct"),
    ] {
        let message = error_of(outer, &[inner]);
        assert!(message.contains("`Inner` can't be used as a group"));
        assert!(message.contains(why), "{message}");
    }
}

#[test]
fn an_account_name_is_used_once() {
    for outer in [
        "#[instruction(id: u64)] struct Outer { #[account(group)] transfer: Transfer, mint: A }",
        "#[instruction(id: u64)] struct Outer { #[account(group)] mint: Transfer }",
    ] {
        let message = error_of(outer, &[TRANSFER]);
        assert!(message.contains("account `mint` of group"), "{message}");
    }
    let two = "struct Outer { #[account(group)] a: A, #[account(group)] b: B }";
    let message = error_of(two, &["struct A { x: Signer }", "struct B { x: Signer }"]);
    assert!(message.contains("account `x` of group `b`"), "{message}");
}

#[test]
fn a_groups_arguments_must_be_declared_with_the_same_type() {
    for args in ["", "#[instruction(id: u32)]", "#[instruction(other: u64)]"] {
        let outer = format!("{args} struct Outer {{ #[account(group)] transfer: Transfer }}");
        let message = error_of(&outer, &[TRANSFER]);
        assert!(
            message.contains("uses the instruction argument `id: u64`"),
            "{message}"
        );
    }
}

#[test]
fn a_groups_checks_name_only_its_own_accounts() {
    let outer = "struct Outer { owner: Signer, #[account(group)] inner: Inner }";
    let message = error_of(
        outer,
        &["struct Inner { #[account(address = owner.address())] key: Signer }"],
    );
    assert!(message.contains("a check in group `inner` names `owner`"));
    for foreign in ["token::authority = owner", "mut, token(authority = owner)"] {
        let inner = format!("struct Inner {{ #[account({foreign})] key: Signer }}");
        let message = error_of(outer, &[&inner]);
        assert!(message.contains("names `owner`"), "{foreign}: {message}");
    }
    let own = "struct Inner { #[account(mut, owner = OWNER, owner::key = key)] key: Signer }";
    assert!(try_flatten(outer, &[own]).is_ok());
}

#[test]
fn each_call_asks_the_next_group_and_carries_the_earlier_ones() {
    let outer = parse("struct Outer { #[account(group)] a: A, #[account(group)] b: groups::B }");
    let tokens = quote! { #outer };
    let fields = named_fields(&outer).unwrap();
    let first = next_call(&tokens, fields, &[]).unwrap().unwrap();
    assert!(first.to_string().starts_with("A !"), "{first}");

    let collected: Collected = syn::parse2(quote! { { struct A; } { #tokens } }).unwrap();
    let second = next_call(&collected.outer, fields, &collected.groups);
    let second = second.unwrap().unwrap().to_string();
    assert!(second.starts_with("groups :: B !"), "{second}");
    assert!(second.contains("struct A ;"), "{second}");

    let collected: Collected =
        syn::parse2(quote! { { struct B; } { #tokens } { struct A; } }).unwrap();
    let order: Vec<String> = collected.groups.iter().map(ToString::to_string).collect();
    assert_eq!(order, ["struct A ;", "struct B ;"]);
    let done = next_call(&collected.outer, fields, &collected.groups).unwrap();
    assert!(done.is_none());
}

#[test]
fn the_helper_macro_is_exported_under_the_structs_name() {
    let code = helper_macro(&parse(TRANSFER)).to_string();
    assert!(
        code.contains("pub (crate) use __naclac_group_Transfer as Transfer ;"),
        "{code}"
    );
}

#[test]
fn resetting_the_scope_keeps_the_tokens() {
    let tokens = quote! { struct A { #[account(mut)] b: Option<C> } };
    let reset = resolve_at_call_site(tokens.clone());
    assert_eq!(reset.to_string(), tokens.to_string());
}

/// The accounts and checks of a struct whose `authority` and `vault` are named with `prefix`.
fn checks_naming(prefix: &str) -> String {
    format!(
        "#[account(
            init_if_needed,
            payer = {prefix}authority,
            seeds = Receipt::seeds({prefix}vault.address()),
            bump,
            vault = {prefix}vault
        )]
        receipt: Account<Receipt>,
        #[account(mut, vault = {prefix}vault, close = {prefix}authority)]
        old: Option<Account<Receipt>>,
        #[account(mut, realloc = 100, realloc::payer = {prefix}authority)]
        log: Account<Log>,
        system_program: Program<System>,
        /// SAFETY: only counted.
        #[account(owner = {prefix}vault)]
        rest: Remaining<UncheckedAccount>"
    )
}

#[test]
fn a_grouped_struct_expands_to_the_hand_written_one() {
    let accounts = "#[account(mut)] authority: Signer,
        #[account(mut, authority = authority, seeds = Vault::seeds(authority.address(), id), bump)]
        vault: Account<Vault>";
    let args = "#[instruction(id: u64)]";
    let written = parse(&format!(
        "{args} struct Outer {{ {accounts}, {} }}",
        checks_naming("")
    ));
    let written = expand_struct(&written, named_fields(&written).unwrap(), &[]).unwrap();

    let outer = format!(
        "{args} struct Outer {{ #[account(group)] access: VaultAccess, {} }}",
        checks_naming("access.")
    );
    let group = format!("{args} struct VaultAccess {{ {accounts} }}");
    let flat = try_flatten(&outer, &[&group]).unwrap();
    let grouped = expand_struct(&parse(&outer), &flat.fields, &flat.groups)
        .unwrap()
        .to_string();
    assert!(grouped.contains("self . access . vault"));
    let nested = "access : VaultAccess { authority , vault }";
    assert!(grouped.contains(nested));
    let ungrouped = grouped
        .replace(nested, "authority , vault")
        .replace("access . ", "");
    assert_eq!(ungrouped, written.to_string());
}
