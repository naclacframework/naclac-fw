use {
    crate::{Idl, IdlInstruction},
    heck::{AsSnakeCase, ToUpperCamelCase},
};

pub fn generate_offchain_ix(ix: &IdlInstruction, idl: &Idl) -> String {
    let mut offchain_content = String::new();
    let ix_snake = AsSnakeCase(&ix.name).to_string();
    let ix_camel = ix.name.to_upper_camel_case();

    // Accounts struct for off-chain. `Option<Address>` only for a genuinely
    // optional account (`acc.optional`). Every declared account gets exactly
    // one meta in declared order, matching `#[derive(Accounts)]`'s own
    // sentinel scheme (`derive/src/accounts`): a `None` optional
    // is filled with `program_id` rather than omitted, since omitting it
    // would shift every subsequent account's position — same requirement
    // the CPI generator's builder already honors (`instructions/cpi.rs`).
    // Every other field, including ones with a well-known resolved address
    // (e.g. `system_program`/`rent`), is a plain mandatory `Address` the
    // caller always supplies explicitly.
    if !ix.accounts.is_empty() {
        offchain_content.push_str("#[cfg(feature = \"offchain\")]\n");
        offchain_content.push_str(&super::super::render_docs(&ix.docs, ""));
        offchain_content.push_str(&format!("pub struct {}Accounts {{\n", ix_camel));
        for acc in &ix.accounts {
            let acc_snake = AsSnakeCase(&acc.name).to_string();
            let is_optional = acc.optional.unwrap_or(false);
            offchain_content.push_str(&super::super::render_docs(&acc.docs, "    "));
            if let Some(remaining) = &acc.remaining {
                offchain_content.push_str(&format!(
                    "    /// At most {} accounts.{}{}\n    pub {}: naclac_client::Vec<naclac_client::AccountMeta>,\n",
                    remaining.max,
                    if acc.writable { " Each is sent writable." } else { "" },
                    if acc.signer { " Each is sent as a signer." } else { "" },
                    acc_snake
                ));
            } else if is_optional {
                offchain_content.push_str(&format!(
                    "    pub {}: Option<naclac_client::Address>,\n",
                    acc_snake
                ));
            } else {
                offchain_content
                    .push_str(&format!("    pub {}: naclac_client::Address,\n", acc_snake));
            }
        }
        offchain_content.push_str("}\n\n");
    }

    // Builder function signature
    let mut builder_args = vec![
        "provider: &'a naclac_client::NaclacProvider".to_string(),
        "program_id: naclac_client::Address".to_string(),
    ];

    for arg in &ix.args {
        let arg_snake = AsSnakeCase(&arg.name).to_string();
        let arg_ty = if super::super::is_trailing_bytes_type(&arg.ty) {
            "&[u8]".to_string()
        } else {
            super::super::map_type_to_rust_with_prefix(&arg.ty, idl.is_zero_copy, "crate::types::")
        };
        builder_args.push(format!("{}: {}", arg_snake, arg_ty));
    }

    if !ix.accounts.is_empty() {
        builder_args.push(format!("accounts: {}Accounts", ix_camel));
    }

    offchain_content.push_str("#[cfg(feature = \"offchain\")]\n");
    offchain_content.push_str(&super::super::render_docs(&ix.docs, ""));
    offchain_content.push_str(&format!(
        "pub fn build_{}<'a>(\n    {},\n) -> naclac_client::InstructionBuilder<'a> {{\n",
        ix_snake,
        builder_args.join(",\n    ")
    ));

    // Serialization logic
    let disc_str = ix
        .discriminator
        .iter()
        .map(|b| b.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    if ix.args.is_empty() {
        offchain_content.push_str(&format!(
            "    let ix_data = crate::sdk_core_offchain::vec![{}];\n",
            disc_str
        ));
    } else {
        offchain_content.push_str(&format!(
            "    let mut ix_data = crate::sdk_core_offchain::vec![{}];\n",
            disc_str
        ));
    }

    let limited_args: Vec<(String, u64)> = ix
        .args
        .iter()
        .filter(|arg| is_sized_arg(&arg.ty))
        .filter_map(|arg| {
            arg.max_len
                .map(|max| (AsSnakeCase(&arg.name).to_string(), max))
        })
        .collect();
    for (arg_snake, _) in &limited_args {
        offchain_content.push_str(&format!("    let {arg_snake}_len = {arg_snake}.len();\n"));
    }

    let encoded = super::super::encoded_args(ix);
    if !encoded.is_empty() {
        offchain_content.push_str(&format!("    let args = {}IxArgs {{\n", ix_camel));
        for arg in encoded {
            let arg_snake = AsSnakeCase(&arg.name).to_string();
            offchain_content.push_str(&format!("        {},\n", arg_snake));
        }
        offchain_content.push_str("    };\n");

        offchain_content
            .push_str("    #[cfg(not(any(feature = \"borsh\", feature = \"wincode\")))]\n    {\n");
        offchain_content.push_str(&super::super::generate_zero_copy_arg_bytes(
            ix,
            false,
            idl.is_zero_copy,
            &idl.defined_types,
        ));
        offchain_content.push_str("    }\n");
        offchain_content.push_str(
            "    #[cfg(feature = \"borsh\")]\n\
             \x20   {\n\
             \x20       crate::sdk_core_offchain::borsh::BorshSerialize::serialize(&args, &mut ix_data).unwrap();\n\
             \x20   }\n\
             \x20   #[cfg(feature = \"wincode\")]\n\
             \x20   {\n\
             \x20       crate::sdk_core_offchain::wincode::config::serialize_into(&mut ix_data, &args, crate::sdk_core_offchain::wincode_config::CONFIG).unwrap();\n\
             \x20   }\n"
        );
    }
    if let Some(tail) = super::super::trailing_bytes_arg(ix) {
        offchain_content.push_str(&format!(
            "    ix_data.extend_from_slice({});\n",
            AsSnakeCase(&tail.name)
        ));
    }

    // Build the instruction builder. Single pass, in declared order — an
    // optional account's address resolves to `program_id` (the sentinel)
    // when `None`, rather than being skipped, so every account keeps its
    // declared position regardless of which optionals are present.
    offchain_content
        .push_str("    naclac_client::InstructionBuilder::new(provider, program_id, ix_data)\n");
    for acc in &ix.accounts {
        let acc_snake = AsSnakeCase(&acc.name).to_string();
        if let Some(remaining) = &acc.remaining {
            let items = if acc.writable || acc.signer {
                let is_signer = if acc.signer { "true" } else { "meta.is_signer" };
                let is_writable = if acc.writable {
                    "true"
                } else {
                    "meta.is_writable"
                };
                format!(
                    "accounts.{acc_snake}.into_iter().map(|meta| naclac_client::AccountMeta {{ address: meta.address, is_signer: {is_signer}, is_writable: {is_writable} }}).collect()"
                )
            } else {
                format!("accounts.{acc_snake}")
            };
            offchain_content.push_str(&format!(
                "        .remaining_accounts_limited(\"{}\", {}, {items})\n",
                acc.name, remaining.max
            ));
            continue;
        }
        let address_expr = if acc.optional.unwrap_or(false) {
            format!("accounts.{acc_snake}.unwrap_or(program_id)")
        } else {
            format!("accounts.{acc_snake}")
        };
        offchain_content.push_str(&format!(
            "        .account(naclac_client::AccountMeta {{ address: {address_expr}, is_signer: {}, is_writable: {} }}, \"{}\")\n",
            acc.signer, acc.writable, acc.name
        ));
    }
    if !limited_args.is_empty() {
        let limits = limited_args
            .iter()
            .map(|(arg_snake, max)| format!("(\"{arg_snake}\", {max}, {arg_snake}_len)"))
            .collect::<Vec<_>>()
            .join(", ");
        offchain_content.push_str(&format!("        .arg_limits(&[{limits}])\n"));
    }
    offchain_content.push_str("}\n\n");

    offchain_content
}

/// True for an argument whose IDL type has a length: a `string` or a `vec`.
/// Only such an argument can carry a `maxLen` the builder checks.
fn is_sized_arg(ty: &serde_json::Value) -> bool {
    ty.as_str() == Some("string") || ty.get("vec").is_some()
}

#[cfg(test)]
mod tests {
    use {super::*, serde_json::json};

    fn generated(args: serde_json::Value) -> String {
        let idl = json!({
            "address": "11111111111111111111111111111111",
            "metadata": {
                "name": "p", "version": "0.1.0", "description": "d",
                "serialization": "bytemuck"
            },
            "instructions": [{
                "name": "set_title", "discriminator": [1], "accounts": [], "args": args
            }],
            "accounts": [], "events": [], "errors": [], "constants": [],
        })
        .to_string();
        let idl = Idl::from_json(&idl).unwrap();
        generate_offchain_ix(&idl.instructions[0], &idl)
    }

    fn generated_with_accounts(accounts: serde_json::Value) -> String {
        let idl = json!({
            "address": "11111111111111111111111111111111",
            "metadata": {
                "name": "p", "version": "0.1.0", "description": "d",
                "serialization": "bytemuck"
            },
            "instructions": [{
                "name": "batch", "discriminator": [1], "accounts": accounts, "args": []
            }],
            "accounts": [], "events": [], "errors": [], "constants": [],
        })
        .to_string();
        let idl = Idl::from_json(&idl).unwrap();
        generate_offchain_ix(&idl.instructions[0], &idl)
    }

    #[test]
    fn a_remaining_entry_is_a_list_field_whose_length_and_flags_come_from_the_idl() {
        let code = generated_with_accounts(json!([
            { "name": "payer", "signer": true, "writable": true },
            { "name": "bets", "writable": true, "remaining": { "max": 61 } }
        ]));
        assert!(
            code.contains("pub bets: naclac_client::Vec<naclac_client::AccountMeta>,"),
            "{code}"
        );
        assert!(
            code.contains("At most 61 accounts. Each is sent writable."),
            "{code}"
        );
        assert!(
            code.contains(
                ".remaining_accounts_limited(\"bets\", 61, accounts.bets.into_iter().map(|meta| \
                 naclac_client::AccountMeta { address: meta.address, is_signer: meta.is_signer, \
                 is_writable: true }).collect())"
            ),
            "{code}"
        );
        assert!(!code.contains("address: accounts.bets"), "{code}");
    }

    #[test]
    fn a_remaining_entry_without_flags_passes_the_callers_metas_through() {
        let code = generated_with_accounts(json!([
            { "name": "rest", "remaining": { "max": 5 } }
        ]));
        assert!(
            code.contains(".remaining_accounts_limited(\"rest\", 5, accounts.rest)"),
            "{code}"
        );
    }

    #[test]
    fn an_instruction_without_a_remaining_entry_gets_no_list_field() {
        let code = generated_with_accounts(json!([{ "name": "payer", "signer": true }]));
        assert!(!code.contains("remaining"), "{code}");
        assert!(!code.contains("Vec<naclac_client::AccountMeta>"), "{code}");
    }

    #[test]
    fn a_limited_string_and_vec_are_length_checked_before_sending() {
        let code = generated(json!([
            { "name": "title", "type": "string", "maxLen": 32 },
            { "name": "tags", "type": { "vec": "u8" }, "maxLen": 8 },
            { "name": "free", "type": { "vec": "u8" } }
        ]));
        assert!(code.contains("let title_len = title.len();"), "{code}");
        assert!(code.contains("let tags_len = tags.len();"), "{code}");
        assert!(!code.contains("free_len"), "{code}");
        assert!(
            code.contains(".arg_limits(&[(\"title\", 32, title_len), (\"tags\", 8, tags_len)])"),
            "{code}"
        );
    }

    #[test]
    fn a_trailing_bytes_arg_is_appended_raw_after_the_encoded_args() {
        let code = generated(json!([
            { "name": "tag", "type": "u64" },
            { "name": "payload", "type": "bytes" }
        ]));
        assert!(code.contains("payload: &[u8]"), "{code}");
        assert!(
            code.contains("let args = SetTitleIxArgs {\n        tag,\n    };"),
            "{code}"
        );
        assert!(
            code.contains("ix_data.extend_from_slice(payload);"),
            "{code}"
        );
        assert!(!code.contains("bytes_of(&args.payload)"), "{code}");
    }

    #[test]
    fn a_lone_trailing_bytes_arg_has_no_args_struct() {
        let code = generated(json!([{ "name": "payload", "type": "bytes" }]));
        assert!(code.contains("let mut ix_data"), "{code}");
        assert!(!code.contains("IxArgs"), "{code}");
        assert!(
            code.contains("ix_data.extend_from_slice(payload);"),
            "{code}"
        );
    }

    #[test]
    fn an_instruction_without_limits_is_generated_as_before() {
        let code = generated(json!([{ "name": "title", "type": "string" }]));
        assert!(!code.contains("arg_limits"), "{code}");
        assert!(!code.contains("_len"), "{code}");
    }
}
