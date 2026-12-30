//! Unit tests for `src/accounts/cpi_handles.rs`.

use {
    super::build,
    crate::accounts::field::parser::{parse_struct_fields, FieldGroup},
};

fn handles(source: &str, group: Option<&str>) -> (String, String) {
    let item: syn::ItemStruct = syn::parse_str(source).unwrap();
    let syn::Fields::Named(named) = &item.fields else {
        panic!("a struct with named fields");
    };
    let mut fields = parse_struct_fields(named).unwrap();
    for field in &mut fields {
        field.group = group.map(|name| FieldGroup {
            ident: syn::parse_str(name).unwrap(),
            path: syn::parse_str("Group").unwrap(),
        });
    }
    let built = build(&item.vis, &item.ident, &fields);
    (built.struct_def.to_string(), built.method.to_string())
}

#[test]
fn only_a_mut_account_gives_a_writable_handle() {
    let (def, method) = handles(
        "pub struct Take { #[account(mut)] vault: Account<Vault>, mint: Account<Mint>, \
         token_program: Program<Token>, other: Box<Interface<TokenInterface>> }",
        None,
    );
    assert!(def.contains("pub struct TakeCpiHandles < 'a >"), "{def}");
    for field in [
        "pub vault : naclac_lang :: prelude :: CpiHandleMut < 'a > ,",
        "pub mint : naclac_lang :: prelude :: CpiHandle < 'a > ,",
        "pub token_program : & 'a Program < Token > ,",
        "pub other : & 'a Box < Interface < TokenInterface > > ,",
    ] {
        assert!(def.contains(field), "{field}: {def}");
    }
    for value in [
        "vault : naclac_lang :: prelude :: ToCpiHandleMut :: to_cpi_handle_mut (& mut self . vault)",
        "mint : naclac_lang :: prelude :: ToCpiHandle :: to_cpi_handle (& self . mint)",
        "token_program : & self . token_program ,",
    ] {
        assert!(method.contains(value), "{value}: {method}");
    }
}

#[test]
fn an_optional_account_gives_an_optional_handle() {
    let (def, method) = handles(
        "struct S { #[account(mut)] a: Option<Account<A>>, b: Option<Account<B>>, \
         c: Option<Program<Token>> }",
        None,
    );
    for field in [
        "pub a : :: core :: option :: Option < naclac_lang :: prelude :: CpiHandleMut < 'a > > ,",
        "pub b : :: core :: option :: Option < naclac_lang :: prelude :: CpiHandle < 'a > > ,",
        "pub c : :: core :: option :: Option < & 'a Program < Token > > ,",
    ] {
        assert!(def.contains(field), "{field}: {def}");
    }
    assert!(method.contains("self . a . as_mut () . map ("), "{method}");
    assert!(method.contains("self . b . as_ref () . map ("), "{method}");
    assert!(method.contains("c : self . c . as_ref () ,"), "{method}");
}

#[test]
fn an_account_the_derive_writes_to_gives_a_writable_handle() {
    let (def, _) = handles(
        "struct S { #[account(mut, close = receiver)] a: Account<A>, receiver: SystemAccount }",
        None,
    );
    let receiver = "pub receiver : naclac_lang :: prelude :: CpiHandleMut < 'a > ,";
    assert!(def.contains(receiver), "{def}");
}

#[test]
fn a_group_account_is_read_through_the_group() {
    let (def, method) = handles("struct S { mint: Account<Mint> }", Some("access"));
    assert!(def.contains("pub mint :"), "{def}");
    assert!(method.contains("(& self . access . mint)"), "{method}");
}

#[test]
fn a_struct_without_accounts_has_no_handles() {
    let (def, method) = handles("struct S {}", None);
    assert!(def.is_empty() && method.is_empty(), "{def}{method}");
}
