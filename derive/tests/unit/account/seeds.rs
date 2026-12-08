//! Unit tests for `src/account/seeds.rs`.

use super::*;

fn item(source: &str) -> ItemStruct {
    syn::parse_str(source).unwrap()
}

fn generated(source: &str) -> String {
    let item = item(source);
    let spec = parse(&item).unwrap().expect("the struct has #[seeds]");
    generate(&item, &spec, Origin::Account).unwrap().to_string()
}

fn error(source: &str) -> String {
    let item = item(source);
    match parse(&item)
        .and_then(|spec| generate(&item, &spec.expect("#[seeds]"), Origin::Account))
    {
        Ok(_) => panic!("the seeds must be rejected"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn a_struct_without_seeds_has_none() {
    assert!(parse(&item("struct A { bump: u8 }")).unwrap().is_none());
}

#[test]
fn the_prefix_fields_and_bump_become_one_signer() {
    let code = generated(
        "#[seeds(SEED_POOL, token_a, id, bump = bump)] struct Pool { token_a: Address, id: u64, bump: u8 }",
    );
    assert!(code.contains("with_signer_seeds"), "{code}");
    assert!(code.contains("; 4usize") || code.contains("; 4]"), "{code}");
    assert!(code.contains("__seed_token_a"), "{code}");
    assert!(code.contains("__seed_id"), "{code}");
}

#[test]
fn the_seed_set_borrows_the_values_it_is_built_from() {
    let code = generated(
        "#[seeds(SEED_POOL, token_a, id, bump = bump)] struct Pool { token_a: Address, id: u64, bump: u8 }",
    );
    assert!(code.contains("token_a : & 'a Address"), "{code}");
    assert!(code.contains("id : & 'a u64"), "{code}");
    assert!(code.contains("SeedPart :: hold (token_a)"), "{code}");
    assert!(code.contains("PoolSeedSet < 'a >"), "{code}");
}

#[test]
fn each_seed_is_borrowed_from_its_field_in_place() {
    let code = generated(
        "#[seeds(SEED_POOL, token_a, id, bump = bump)] struct Pool { token_a: Address, id: u64, bump: u8 }",
    );
    assert!(
        code.contains("borrow_seed_part (:: core :: ptr :: addr_of ! (self . token_a))"),
        "{code}"
    );
    assert!(
        code.contains("borrow_seed_part (:: core :: ptr :: addr_of ! (self . id))"),
        "{code}"
    );
    assert!(!code.contains("seed_part (& { self"), "{code}");
}

#[test]
fn a_const_fn_derives_the_pda_from_the_prefix_and_the_values() {
    let code = generated(
        "#[seeds(SEED_POOL, token_a, id, bump = bump)] struct Pool { token_a: Address, id: u64, bump: u8 }",
    );
    assert!(
        code.contains("const fn __naclac_const_pda (token_a : Address , id : u64 , __program : & naclac_lang :: prelude :: Address ,)"),
        "{code}"
    );
    assert!(code.contains("ConstSeed (SEED_POOL) . bytes ()"), "{code}");
    assert!(code.contains("ConstSeed (token_a) . bytes ()"), "{code}");
    assert!(code.contains("ConstSeed (id) . bytes ()"), "{code}");
}

#[test]
fn signing_from_the_account_needs_a_named_bump_field() {
    let with =
        generated("#[seeds(SEED, owner, bump = bump)] struct A { owner: Address, bump: u8 }");
    assert!(with.contains("with_signer_seeds"), "{with}");
    let without = generated("#[seeds(SEED, owner)] struct A { owner: Address }");
    assert!(!without.contains("with_signer_seeds"), "{without}");
    for code in [&with, &without] {
        assert!(code.contains("fn signer_seeds"), "{code}");
        assert!(code.contains("fn __naclac_const_pda"), "{code}");
    }
}

#[test]
fn the_bump_field_is_the_one_the_attribute_names() {
    let named = item("#[seeds(SEED, bump = stored)] struct A { stored: u8 }");
    let spec = parse(&named).unwrap().unwrap();
    assert_eq!(
        spec.bump_field().map(ToString::to_string).as_deref(),
        Some("stored")
    );
    let unnamed = item("#[seeds(SEED)] struct A { bump: u8 }");
    assert!(parse(&unnamed).unwrap().unwrap().bump_field().is_none());
}

#[test]
fn a_seed_must_name_a_field() {
    let message = error("#[seeds(SEED, nobody, bump = bump)] struct A { bump: u8 }");
    assert!(
        message.contains("`nobody`, which is not a field of `A`"),
        "{message}"
    );
    let message = error("#[seeds(SEED, bump = missing)] struct A { owner: Address }");
    assert!(
        message.contains("`missing`, which is not a field"),
        "{message}"
    );
}

#[test]
fn at_most_sixteen_seeds_with_the_prefix_and_bump() {
    let parts = (0..15).map(|i| format!("p{i}")).collect::<Vec<_>>();
    let fields = parts
        .iter()
        .map(|p| format!("{p}: u8,"))
        .collect::<String>();
    let message = error(&format!(
        "#[seeds(SEED, {}, bump = bump)] struct A {{ {fields} bump: u8 }}",
        parts.join(", ")
    ));
    assert!(message.contains("at most 16"), "{message}");
}

fn standalone(source: &str) -> syn::Result<String> {
    expand_derive(source.parse().unwrap()).map(|tokens| tokens.to_string())
}

#[test]
fn a_seeds_type_takes_its_values_as_typed_parameters_and_never_signs_from_data() {
    let code =
        standalone("#[seeds(SEED_VAULT, owner: Address, index: u32)] pub struct VaultSeeds;")
            .unwrap();
    assert!(code.contains("owner : & 'a Address"), "{code}");
    assert!(code.contains("index : & 'a u32"), "{code}");
    assert!(
        code.contains("const fn __naclac_const_pda (owner : Address , index : u32 ,"),
        "{code}"
    );
    assert!(!code.contains("with_signer_seeds"), "{code}");
    assert!(code.contains("fn signer_seeds"), "{code}");
}

#[test]
fn a_seeds_type_may_name_the_seeds_of_any_account_but_an_account_only_its_own() {
    let standalone_code = standalone("#[seeds(SEED, key: Address)] struct S;").unwrap();
    assert!(
        standalone_code.contains("SeedsFor < A > for S"),
        "{standalone_code}"
    );
    let account_code = generated("#[seeds(SEED, key)] struct Pool { key: Address }");
    assert!(
        account_code.contains("SeedsFor < Pool > for Pool"),
        "{account_code}"
    );
    assert!(!account_code.contains("SeedsFor < A >"), "{account_code}");
}

#[test]
fn a_seeds_type_is_checked_for_what_only_an_account_may_have() {
    let message = standalone("#[seeds(SEED, key)] struct S;")
        .unwrap_err()
        .to_string();
    assert!(
        message.contains("`key` of a `Seeds` type needs a type"),
        "{message}"
    );
    let message = standalone("#[seeds(SEED, key: Address, bump = b)] struct S;")
        .unwrap_err()
        .to_string();
    assert!(message.contains("has no stored bump"), "{message}");
    let message = standalone("struct S;").unwrap_err().to_string();
    assert!(
        message.contains("needs `#[seeds(PREFIX, name: Type, ..)]`"),
        "{message}"
    );
    let message = standalone("enum S { A }").unwrap_err().to_string();
    assert!(message.contains("goes on a struct"), "{message}");
}

#[test]
fn an_account_takes_an_unstored_seed_as_a_parameter_and_then_cannot_sign_from_its_data() {
    let code = generated(
        "#[seeds(SEED, maker, id: u64, bump = bump)] struct Escrow { maker: Address, bump: u8 }",
    );
    assert!(code.contains("maker : & 'a Address"), "{code}");
    assert!(code.contains("id : & 'a u64"), "{code}");
    assert!(
        code.contains("const fn __naclac_const_pda (maker : Address , id : u64 ,"),
        "{code}"
    );
    assert!(!code.contains("with_signer_seeds"), "{code}");
    assert!(code.contains("fn signer_seeds"), "{code}");
    assert!(code.contains("SeedsFor < Escrow > for Escrow"), "{code}");

    let item = item("#[seeds(SEED, id: u64, bump = missing)] struct A { other: u8 }");
    let message = parse(&item)
        .and_then(|spec| generate(&item, &spec.unwrap(), Origin::Account))
        .expect_err("the bump names no field")
        .to_string();
    assert!(
        message.contains("`missing`, which is not a field"),
        "{message}"
    );
}

#[test]
fn a_seeds_type_still_takes_at_most_sixteen_seeds() {
    let parts = (0..15)
        .map(|i| format!("p{i}: u8"))
        .collect::<Vec<_>>()
        .join(", ");
    let message = standalone(&format!("#[seeds(SEED, {parts})] struct S;"))
        .unwrap_err()
        .to_string();
    assert!(message.contains("at most 16"), "{message}");
}

#[test]
fn a_second_seeds_attribute_is_rejected() {
    let item = item("#[seeds(A, bump = bump)] #[seeds(B, bump = bump)] struct S { bump: u8 }");
    let message = parse(&item).err().expect("two attributes").to_string();
    assert!(message.contains("takes one `#[seeds(..)]`"), "{message}");
}
