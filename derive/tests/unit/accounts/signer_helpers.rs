//! Unit tests for `src/accounts/signer_helpers.rs`.

use {
    super::signer_helpers,
    crate::accounts::{field::parser::parse_struct_fields, ix_args::InstructionArgs},
};

fn helpers(source: &str) -> String {
    let item: syn::ItemStruct = syn::parse_str(source).unwrap();
    let syn::Fields::Named(named) = &item.fields else {
        panic!("a struct with named fields");
    };
    let fields = parse_struct_fields(named).unwrap();
    let args = InstructionArgs::parse(&item.attrs);
    signer_helpers(&fields, &args).to_string()
}

#[test]
fn a_typed_seeds_field_signs_from_the_same_expression_and_the_arguments_it_names() {
    let code = helpers(
        "#[instruction(unused: u8, id: u64)] struct Take { \
         maker: Signer, \
         #[account(mut, seeds = EscrowState::seeds(maker.address(), id), bump = escrow.bump)] \
         escrow: Account<EscrowState> }",
    );
    assert!(code.contains("pub fn with_escrow_signer < R >"), "{code}");
    assert!(
        code.contains("(& mut self , id : u64 , bump : u8 ,"),
        "{code}"
    );
    assert!(code.contains("f (self , & __signer)"), "{code}");
    assert!(!code.contains("unused"), "{code}");
    assert!(code.contains("let maker = & self . maker ;"), "{code}");
    assert!(code.contains("EscrowState :: seeds"), "{code}");
    assert!(code.contains("signer_seeds (& __bump)"), "{code}");
}

#[test]
fn list_seeds_foreign_program_optional_and_unavailable_values_get_no_helper() {
    for field in [
        "#[account(seeds = [b\"x\"], bump)] a: Account<A>",
        "#[account(seeds = A::seeds(), bump, seeds::program = OTHER)] a: Account<A>",
        "#[account(seeds = A::seeds(program_id), bump)] a: Account<A>",
        "#[account(seeds = A::seeds(), bump)] a: Option<Account<A>>",
    ] {
        let code = helpers(&format!("struct S {{ {field} }}"));
        assert!(code.is_empty(), "{field}: {code}");
    }
    let code = helpers(
        "struct S { o: Option<Account<B>>, #[account(seeds = A::seeds(o.address()), bump)] a: Account<A> }",
    );
    assert!(code.is_empty(), "{code}");
}
