use {
    crate::{Idl, IdlAccount, IdlInstruction},
    heck::{AsSnakeCase, ToUpperCamelCase},
};

/// A generated method sending more accounts than this is marked `#[inline(never)]`, which
/// keeps its account arrays out of its caller's stack frame.
const INLINABLE_ACCOUNTS: usize = 32;

/// The generated expression for the accounts a call reserves stack room for.
fn cpi_bound_expr(declared: usize, listed: u64) -> String {
    format!("crate::sdk_core_cpi::cpi::cpi_account_bound({declared}, {listed})")
}

/// The statements that build a call's instruction data and pass it to the `send` closure in
/// scope, all on the stack. Data above `STACK_DATA_LEN` bytes makes the call fail, except that
/// arguments of a fixed size above it do not compile in the zero-copy and Borsh layouts.
/// `with_borsh` is false for the pinocchio runtime, which has no Borsh layout.
fn data_code(
    ix: &IdlInstruction,
    idl: &Idl,
    ix_camel: &str,
    disc_str: &str,
    with_borsh: bool,
) -> String {
    const CPI: &str = "crate::sdk_core_cpi::cpi";
    if ix.args.is_empty() {
        return format!("            send(&[{disc_str}])\n");
    }
    let disc_len = ix.discriminator.len();
    let encoded = crate::rust::encoded_args(ix);
    let tail = crate::rust::trailing_bytes_arg(ix).map(|arg| AsSnakeCase(&arg.name).to_string());
    let tail_write = tail
        .as_ref()
        .map(|name| format!("                        ix_data.extend_from_slice({name});\n"))
        .unwrap_or_default();
    let with_data = |room: &str, writes: &str| {
        format!(
            "                {CPI}::with_data::<{{ {room} }}, ()>(\n\
             \x20                   |ix_data| {{\n\
             \x20                       ix_data.extend_from_slice(&[{disc_str}]);\n\
             {writes}\
             \x20                       Ok(())\n\
             \x20                   }},\n\
             \x20                   send,\n\
             \x20               )\n"
        )
    };
    let stack_data_len = format!("{CPI}::STACK_DATA_LEN");

    if encoded.is_empty() {
        return with_data(&stack_data_len, &tail_write);
    }

    let fixed_sizes = encoded
        .iter()
        .map(|arg| crate::rust::fixed_wire_size_expr(&arg.ty, &idl.defined_types, idl.is_zero_copy))
        .collect::<Option<Vec<_>>>()
        .filter(|_| tail.is_none());
    let size_check = fixed_sizes
        .as_ref()
        .map(|sizes| {
            format!(
                "                const {{\n\
                 \x20                   if {disc_len} + {sizes} > {stack_data_len} {{\n\
                 \x20                       panic!(\"Naclac Error: the data of `{name}` is longer than 3072 bytes, the most one CPI takes.\")\n\
                 \x20                   }}\n\
                 \x20               }};\n",
                sizes = sizes.join(" + "),
                name = ix.name
            )
        })
        .unwrap_or_default();

    let zero_copy = if tail.is_none() && crate::rust::is_pod_only_args(ix, &idl.defined_types) {
        format!(
            "                #[derive(Clone, Copy)]\n\
             \x20               #[repr(C, packed)]\n\
             \x20               struct IxData {{\n\
             \x20                   discriminator: [u8; {disc_len}],\n\
             \x20                   args: {ix_camel}CpiIxArgs,\n\
             \x20               }}\n\
             \x20               unsafe impl crate::sdk_core_cpi::bytemuck::Zeroable for IxData {{}}\n\
             \x20               unsafe impl crate::sdk_core_cpi::bytemuck::Pod for IxData {{}}\n\
             \x20               let ix_wire = IxData {{ discriminator: [{disc_str}], args }};\n\
             \x20               send(crate::sdk_core_cpi::bytemuck::bytes_of(&ix_wire))\n"
        )
    } else {
        let zc_writes = crate::rust::generate_zero_copy_arg_bytes(
            ix,
            true,
            idl.is_zero_copy,
            &idl.defined_types,
        );
        match &fixed_sizes {
            Some(sizes) => format!(
                "                let mut ix_data = {CPI}::CpiDataBuffer::<{{ {disc_len} + {sizes} }}>::new();\n\
                 \x20               ix_data.extend_from_slice(&[{disc_str}]);\n\
                 {zc_writes}\
                 \x20               send(ix_data.bytes()?)\n",
                sizes = sizes.join(" + ")
            ),
            None => with_data(&stack_data_len, &format!("{zc_writes}{tail_write}")),
        }
    };

    let write_args = |layout: &str| {
        format!("                        ix_data.write_{layout}(&args)?;\n{tail_write}")
    };
    let (zero_copy_cfg, borsh) = if with_borsh {
        let room = match &fixed_sizes {
            Some(sizes) => format!("{disc_len} + {}", sizes.join(" + ")),
            None => stack_data_len.clone(),
        };
        let borsh = with_data(&room, &write_args("borsh"));
        (
            "not(any(feature = \"borsh\", feature = \"wincode\"))",
            format!(
                "            #[cfg(feature = \"borsh\")]\n\
                 \x20           {{\n\
                 {size_check}\
                 {borsh}\
                 \x20           }}\n"
            ),
        )
    } else {
        ("not(feature = \"wincode\")", String::new())
    };

    let wincode = if fixed_sizes.is_some() {
        format!(
            "                {CPI}::with_wincode_data::<{{ {CPI}::wincode_stack_len::<{ix_camel}CpiIxArgs>({disc_len}) }}, _, ()>(\n\
             \x20                   &[],\n\
             \x20                   &[{disc_str}],\n\
             \x20                   &args,\n\
             \x20                   send,\n\
             \x20               )\n"
        )
    } else {
        with_data(&stack_data_len, &write_args("wincode"))
    };

    format!(
        "            #[cfg({zero_copy_cfg})]\n\
         \x20           {{\n\
         {size_check}\
         {zero_copy}\
         \x20           }}\n\
         {borsh}\
         \x20           #[cfg(feature = \"wincode\")]\n\
         \x20           {{\n\
         {wincode}\
         \x20           }}\n"
    )
}

/// The handle expression of each declared account, in order. An absent optional account is
/// sent as the target program itself, matching the address its meta carries.
fn declared_handle_exprs(declared: &[&IdlAccount]) -> Vec<String> {
    declared
        .iter()
        .map(|acc| {
            let name = AsSnakeCase(&acc.name).to_string();
            match (acc.optional.unwrap_or(false), acc.writable) {
                (true, true) => format!("accounts.{name}.map(crate::sdk_core_cpi::CpiHandle::from).unwrap_or_else(|| crate::sdk_core_cpi::ToCpiHandle::to_cpi_handle(self))"),
                (true, false) => format!("accounts.{name}.unwrap_or_else(|| crate::sdk_core_cpi::ToCpiHandle::to_cpi_handle(self))"),
                (false, true) => format!("crate::sdk_core_cpi::CpiHandle::from(accounts.{name})"),
                (false, false) => format!("accounts.{name}"),
            }
        })
        .collect()
}

pub fn generate_cpi_ix(ix: &IdlInstruction, idl: &Idl) -> String {
    let mut cpi_content = String::new();
    let ix_camel = ix.name.to_upper_camel_case();
    let ix_snake = AsSnakeCase(&ix.name).to_string();
    let program_camel = idl.metadata.name.to_upper_camel_case();
    let declared = ix.declared_accounts();
    let remaining = ix.remaining_account();
    let call_fn = if remaining.is_some() {
        format!("{ix_snake}_with_remaining_accounts")
    } else {
        format!("__cpi_{ix_snake}")
    };

    // 2.1 CPI Accounts Struct (lifetime-free, Copy/Clone under Pinocchio)
    if !declared.is_empty() {
        cpi_content.push_str("#[cfg(feature = \"cpi\")]\n");
        cpi_content.push_str(&crate::rust::render_docs(&ix.docs, ""));
        cpi_content.push_str(&format!("pub struct {}CpiAccounts<'a> {{\n", ix_camel));
        for acc in &declared {
            let acc_snake = AsSnakeCase(&acc.name).to_string();
            let is_optional = acc.optional.unwrap_or(false);
            let handle_type = if acc.writable {
                "CpiHandleMut<'a>"
            } else {
                "CpiHandle<'a>"
            };
            cpi_content.push_str(&crate::rust::render_docs(&acc.docs, "    "));
            if is_optional {
                cpi_content.push_str(&format!(
                    "    pub {}: Option<crate::sdk_core_cpi::{}>,\n",
                    acc_snake, handle_type
                ));
            } else {
                cpi_content.push_str(&format!(
                    "    pub {}: crate::sdk_core_cpi::{},\n",
                    acc_snake, handle_type
                ));
            }
        }
        cpi_content.push_str("}\n\n");
    }

    // 2.2 Extension Trait
    cpi_content.push_str("#[cfg(feature = \"cpi\")]\n");
    if remaining.is_none() {
        cpi_content.push_str("#[doc(hidden)]\n");
    }
    cpi_content.push_str(&format!("pub struct {}CpiCall<'a> {{\n", ix_camel));
    if !declared.is_empty() {
        cpi_content.push_str(&format!("    pub accounts: {}CpiAccounts<'a>,\n", ix_camel));
    }
    for arg in &ix.args {
        let arg_snake = heck::AsSnakeCase(&arg.name).to_string();
        let arg_ty = if crate::rust::is_trailing_bytes_type(&arg.ty) {
            "&'a [u8]".to_string()
        } else {
            crate::rust::map_type_to_rust_cpi(&arg.ty, idl.is_zero_copy, "crate::types::")
        };
        cpi_content.push_str(&format!("    pub {}: {},\n", arg_snake, arg_ty));
    }
    cpi_content.push_str("    pub signer_seeds: &'a [crate::sdk_core_cpi::CpiSigner<'a, 'a>],\n");
    cpi_content.push_str(
        "    pub remaining_accounts: &'a [(crate::sdk_core_cpi::UncheckedAccount, bool, bool)],\n",
    );
    cpi_content.push_str("}\n\n");

    cpi_content.push_str("#[cfg(feature = \"cpi\")]\n");
    cpi_content.push_str(&format!("pub trait {}Cpi<'info> {{\n", ix_camel));

    let mut params = Vec::new();
    let mut params_signed = Vec::new();

    if !declared.is_empty() {
        let acc_type = format!("{}CpiAccounts<'a>", ix_camel);
        params.push(format!("accounts: {}", acc_type));
        params_signed.push(format!("accounts: {}", acc_type));
    }

    for arg in &ix.args {
        let arg_snake = heck::AsSnakeCase(&arg.name).to_string();
        let arg_ty = if crate::rust::is_trailing_bytes_type(&arg.ty) {
            "&[u8]".to_string()
        } else {
            crate::rust::map_type_to_rust_cpi(&arg.ty, idl.is_zero_copy, "crate::types::")
        };
        params.push(format!("{}: {}", arg_snake, arg_ty));
        params_signed.push(format!("{}: {}", arg_snake, arg_ty));
    }

    let mut call_fields = Vec::new();
    if !declared.is_empty() {
        call_fields.push("accounts".to_string());
    }
    for arg in &ix.args {
        call_fields.push(heck::AsSnakeCase(&arg.name).to_string());
    }

    let unsigned_call_arguments = if call_fields.is_empty() {
        "&[]".to_string()
    } else {
        format!("{}, &[]", call_fields.join(", "))
    };

    let signed_call_literal = {
        let field_lines = call_fields
            .iter()
            .map(|field| format!("        {},", field))
            .collect::<Vec<_>>()
            .join("\n");
        if field_lines.is_empty() {
            format!(
                "{}CpiCall {{\n        signer_seeds,\n        remaining_accounts: &[],\n    }}",
                ix_camel
            )
        } else {
            format!(
                "{}CpiCall {{\n{}\n        signer_seeds,\n        remaining_accounts: &[],\n    }}",
                ix_camel, field_lines
            )
        }
    };

    cpi_content.push_str(&crate::rust::render_docs(&ix.docs, "    "));
    cpi_content.push_str(&format!(
        "    fn {}<'a>(\n\
         \x20       &self,\n\
         \x20       {}\n\
         \x20   ) -> crate::sdk_core_cpi::Result<()> {{\n\
         \x20       self.{}_signed({})\n\
         \x20   }}\n\n",
        ix_snake,
        params.join(",\n        "),
        ix_snake,
        unsigned_call_arguments
    ));

    params_signed.push("signer_seeds: &[crate::sdk_core_cpi::CpiSigner<'_, '_>]".to_string());
    cpi_content.push_str(&format!(
        "    fn {}_signed<'a>(\n\
         \x20       &self,\n\
         \x20       {}\n\
         \x20   ) -> crate::sdk_core_cpi::Result<()>;\n\n",
        ix_snake,
        params_signed.join(",\n        ")
    ));

    match remaining {
        Some(list) => {
            let max = list.remaining.as_ref().map_or(0, |remaining| remaining.max);
            cpi_content.push_str(&format!(
                "    /// Calls `{ix_snake}` with the accounts of `{}`: at most {max}.{}{}\n",
                list.name,
                if list.writable {
                    " Each is sent writable."
                } else {
                    ""
                },
                if list.signer {
                    " Each is sent as a signer."
                } else {
                    ""
                }
            ));
        }
        None => cpi_content.push_str("    #[doc(hidden)]\n"),
    }
    cpi_content.push_str(&format!(
        "    fn {call_fn}<'a>(\n\
         \x20       &self,\n\
         \x20       call: {ix_camel}CpiCall<'a>\n\
         \x20   ) -> crate::sdk_core_cpi::Result<()>;\n\n",
    ));

    cpi_content.push_str("}\n\n");

    // 2.3 Implementation Block
    cpi_content.push_str("#[cfg(feature = \"cpi\")]\n");
    cpi_content.push_str(&format!(
        "impl<'info> {}Cpi<'info> for crate::sdk_core_cpi::Program<crate::{}> {{\n",
        ix_camel, program_camel
    ));

    let list_max = remaining
        .and_then(|list| list.remaining.as_ref())
        .map(|list| list.max);
    let count = declared.len();
    if count as u64 + list_max.unwrap_or(0) > INLINABLE_ACCOUNTS as u64 {
        cpi_content.push_str("    #[inline(never)]\n");
    }
    cpi_content.push_str(&format!(
        "    fn {call_fn}<'a>(\n\
         \x20       &self,\n\
         \x20       call: {ix_camel}CpiCall<'a>\n\
         \x20   ) -> crate::sdk_core_cpi::Result<()> {{\n",
    ));

    let mut destructure_fields = Vec::new();
    if !declared.is_empty() {
        destructure_fields.push("accounts".to_string());
    }
    for arg in &ix.args {
        destructure_fields.push(heck::AsSnakeCase(&arg.name).to_string());
    }
    destructure_fields.push("signer_seeds".to_string());
    destructure_fields.push("remaining_accounts".to_string());
    cpi_content.push_str(&format!(
        "        let {}CpiCall {{ {} }} = call;\n",
        ix_camel,
        destructure_fields.join(", ")
    ));
    let (force_writable, force_signer) =
        remaining.map_or((false, false), |list| (list.writable, list.signer));
    let too_long = match list_max {
        Some(max) => format!("remaining_accounts.len() > {max}"),
        None => "!remaining_accounts.is_empty()".to_string(),
    };
    cpi_content.push_str(&format!(
        "        if {too_long} {{\n\
         \x20           return Err(crate::sdk_core_cpi::NaclacError::TooManyExtraAccounts.into());\n\
         \x20       }}\n"
    ));
    // internal body
    let encoded = crate::rust::encoded_args(ix);
    let args_struct_init = if encoded.is_empty() {
        "".to_string()
    } else {
        let mut arg_fields = Vec::new();
        for arg in encoded {
            let arg_snake = heck::AsSnakeCase(&arg.name).to_string();
            arg_fields.push(format!("            {},", arg_snake));
        }
        format!(
            "        let args = {}CpiIxArgs {{\n\
             {}\n\
             \x20       }};\n",
            ix_camel,
            arg_fields.join("\n")
        )
    };

    let disc_str = ix
        .discriminator
        .iter()
        .map(|b| b.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let pinocchio_data_code = data_code(ix, idl, &ix_camel, &disc_str, false);
    let solana_data_code = data_code(ix, idl, &ix_camel, &disc_str, true);

    let has_optional_accounts = declared.iter().any(|a| a.optional.unwrap_or(false));

    let mut pinocchio_metas = Vec::new();
    for acc in &declared {
        let acc_snake = heck::AsSnakeCase(&acc.name).to_string();
        let is_signer = acc.signer;
        let is_writable = acc.writable;

        let method = if is_writable {
            if is_signer {
                "writable_signer"
            } else {
                "writable"
            }
        } else {
            if is_signer {
                "readonly_signer"
            } else {
                "readonly"
            }
        };

        if acc.optional.unwrap_or(false) {
            // Sentinel scheme: the slot is always present. When the caller
            // passed `None`, fill it with the target program's own address
            // via `__cpi_self_handle` (a `CpiHandle` derived from `self`,
            // computed once above) — same field-access shape as the `Some`
            // case, and avoids returning a reference borrowed from a
            // temporary out of a closure. `self.address()` isn't used here
            // directly: on the pinocchio backend it returns naclac's
            // `Address` newtype, not the native pinocchio address type this
            // call site expects.
            pinocchio_metas.push(format!(
                "            metas_arr[idx].write(crate::sdk_core_cpi::pinocchio::instruction::InstructionAccount::{}(accounts.{}.as_ref().map(|info| info.info.view.address()).unwrap_or_else(|| __cpi_self_handle.info.view.address())));\n\
                 \x20           idx += 1;",
                method, acc_snake
            ));
        } else {
            pinocchio_metas.push(format!(
                "            metas_arr[idx].write(crate::sdk_core_cpi::pinocchio::instruction::InstructionAccount::{}(accounts.{}.info.view.address()));\n\
                 \x20           idx += 1;",
                method, acc_snake
            ));
        }
    }

    let mut impl_body = String::new();
    impl_body.push_str(&args_struct_init);

    // Each declared account is one entry, in declared order; an absent optional account is the
    // target program.
    let mut entries_code = String::new();
    let handle_exprs = declared_handle_exprs(&declared);
    let declared_entries: Vec<String> = declared
        .iter()
        .zip(&handle_exprs)
        .map(|(acc, handle)| format!("({handle}, {}, {})", acc.writable, acc.signer))
        .collect();
    entries_code.push_str(&format!(
        "            let declared: [(crate::sdk_core_cpi::CpiHandle, bool, bool); {count}] = [{}];\n",
        declared_entries.join(", ")
    ));
    if list_max.is_some() {
        let (writable_pattern, writable) = if force_writable {
            ("_", "true")
        } else {
            ("is_writable", "*is_writable")
        };
        let (signer_pattern, signer) = if force_signer {
            ("_", "true")
        } else {
            ("is_signer", "*is_signer")
        };
        entries_code.push_str(&format!(
            "            let listed = remaining_accounts.iter().map(|(acc, {writable_pattern}, {signer_pattern})| (crate::sdk_core_cpi::ToCpiHandle::to_cpi_handle(acc), {writable}, {signer}));\n"
        ));
    } else {
        entries_code.push_str("            let listed = core::iter::empty();\n");
    }
    let entries = entries_code;

    // Pinocchio CPI
    impl_body.push_str("        #[cfg(feature = \"pinocchio\")]\n        {\n");
    let bound = cpi_bound_expr(count, list_max.unwrap_or(0));
    if list_max.is_some() {
        impl_body.push_str("            let __cpi_self_handle = crate::sdk_core_cpi::ToCpiHandle::to_cpi_handle(self);\n");
        impl_body.push_str(&entries);
        impl_body.push_str(&format!(
            "            let send = |ix_data: &[u8]| -> crate::sdk_core_cpi::Result<()> {{\n\
             \x20               crate::sdk_core_cpi::cpi::invoke_signed_pinocchio_listed::<{{ {bound} }}>(&__cpi_self_handle, declared.iter().copied().chain(listed), ix_data, signer_seeds)\n\
             \x20           }};\n\
             {pinocchio_data_code}\
             \x20       }}\n"
        ));
    } else {
        let slots = count.to_string();
        let sends_accounts = count > 0;
        if sends_accounts {
            impl_body.push_str(&format!("            let mut metas_arr = [const {{ core::mem::MaybeUninit::<crate::sdk_core_cpi::pinocchio::instruction::InstructionAccount>::uninit() }}; {slots}];\n"));
            impl_body.push_str("            let mut idx = 0;\n");
        }
        if has_optional_accounts {
            impl_body.push_str("            let __cpi_self_handle: crate::sdk_core_cpi::CpiHandle = crate::sdk_core_cpi::ToCpiHandle::to_cpi_handle(self);\n");
        }
        for meta in &pinocchio_metas {
            impl_body.push_str(&format!("{}\n", meta));
        }
        if sends_accounts {
            impl_body.push_str("            let account_metas = unsafe { core::slice::from_raw_parts(metas_arr.as_ptr() as *const crate::sdk_core_cpi::pinocchio::instruction::InstructionAccount, idx) };\n");
        } else {
            impl_body.push_str("            let account_metas: &[crate::sdk_core_cpi::pinocchio::instruction::InstructionAccount] = &[];\n");
        }
        if sends_accounts {
            impl_body.push_str(&format!("            let mut handles_arr = [const {{ core::mem::MaybeUninit::<crate::sdk_core_cpi::CpiHandle>::uninit() }}; {slots}];\n"));
            impl_body.push_str("            let mut h_idx = 0;\n");
        }
        // One handle per meta above, in the same order.
        for handle in &handle_exprs {
            impl_body.push_str(&format!(
                "            handles_arr[h_idx].write({handle});\n"
            ));
            impl_body.push_str("            h_idx += 1;\n");
        }
        if sends_accounts {
            impl_body.push_str("            let account_handles = unsafe { core::slice::from_raw_parts(handles_arr.as_ptr() as *const crate::sdk_core_cpi::CpiHandle, h_idx) };\n");
        } else {
            impl_body.push_str(
                "            let account_handles: &[crate::sdk_core_cpi::CpiHandle] = &[];\n",
            );
        }
        impl_body.push_str(&format!(
            "            let program_id_address = self.address();\n\
         \x20           let send = |ix_data: &[u8]| -> crate::sdk_core_cpi::Result<()> {{\n\
         \x20               let instruction = crate::sdk_core_cpi::pinocchio::instruction::InstructionView {{\n\
         \x20                   program_id: program_id_address.as_address(),\n\
         \x20                   accounts: account_metas,\n\
         \x20                   data: ix_data,\n\
         \x20               }};\n\
         \x20               crate::sdk_core_cpi::cpi::invoke_signed_pinocchio_paired_with_bounds::<{{ {bound} }}>(&instruction, account_handles, signer_seeds)\n\
         \x20           }};\n\
         {pinocchio_data_code}\
         \x20       }}\n"
        ));
    }

    // Solana CPI
    impl_body.push_str("        #[cfg(feature = \"solana\")]\n        {\n");
    impl_body.push_str(&entries);
    impl_body.push_str(&format!(
        "            let program_id_address = self.address();\n\
         \x20           let send = |ix_data: &[u8]| -> crate::sdk_core_cpi::Result<()> {{\n\
         \x20               crate::sdk_core_cpi::cpi::invoke_signed_accounts::<{{ {bound} }}>(&program_id_address, &declared, listed, ix_data, signer_seeds)\n\
         \x20           }};\n\
         {solana_data_code}\
         \x20       }}\n"
    ));

    cpi_content.push_str(&impl_body);
    cpi_content.push_str("    }\n\n");
    cpi_content.push_str(&fixed_size_signed_fn(
        &declared,
        &call_fn,
        &ix_snake,
        &params_signed,
        &args_struct_init,
        &pinocchio_data_code,
        &signed_call_literal,
    ));
    cpi_content.push_str("}\n\n");

    cpi_content
}

/// The `<ix>_signed` method of the generated CPI trait for the program: it
/// sends exactly the instruction's declared accounts. On pinocchio it puts
/// them in two arrays of the instruction's account count and sends them
/// through naclac-core's paired invoke. On Solana it calls
/// the instruction's call method with none. The handles are built first and
/// each meta takes its address from the handle at the same index, which is
/// what the paired invoke requires, and keeps the moved account handles from
/// being borrowed.
fn fixed_size_signed_fn(
    declared: &[&IdlAccount],
    call_fn: &str,
    ix_snake: &str,
    params_signed: &[String],
    args_struct_init: &str,
    data_code: &str,
    signed_call_literal: &str,
) -> String {
    const META: &str = "crate::sdk_core_cpi::pinocchio::instruction::InstructionAccount";
    let mut metas = Vec::new();
    for (index, acc) in declared.iter().enumerate() {
        let method = match (acc.writable, acc.signer) {
            (true, true) => "writable_signer",
            (true, false) => "writable",
            (false, true) => "readonly_signer",
            (false, false) => "readonly",
        };
        metas.push(format!(
            "{META}::{method}(handles[{index}].info.view.address())"
        ));
    }
    let handles = declared_handle_exprs(declared);
    let count = declared.len();
    let bound = cpi_bound_expr(count, 0);
    let inline_never = if count > INLINABLE_ACCOUNTS {
        "    #[inline(never)]\n"
    } else {
        ""
    };
    format!(
        "{inline_never}    fn {ix_snake}_signed<'a>(\n\
         \x20       &self,\n\
         \x20       {params}\n\
         \x20   ) -> crate::sdk_core_cpi::Result<()> {{\n\
         \x20       #[cfg(feature = \"pinocchio\")]\n\
         \x20       {{\n\
         {args_struct_init}\
         \x20           let __cpi_self_handle: crate::sdk_core_cpi::CpiHandle = crate::sdk_core_cpi::ToCpiHandle::to_cpi_handle(self);\n\
         \x20           let handles: [crate::sdk_core_cpi::CpiHandle; {count}] = [{handles}];\n\
         \x20           let metas: [{META}; {count}] = [{metas}];\n\
         \x20           let send = |ix_data: &[u8]| -> crate::sdk_core_cpi::Result<()> {{\n\
         \x20               let instruction = crate::sdk_core_cpi::pinocchio::instruction::InstructionView {{ program_id: __cpi_self_handle.info.view.address(), accounts: &metas, data: ix_data }};\n\
         \x20               crate::sdk_core_cpi::cpi::invoke_signed_pinocchio_paired_with_bounds::<{{ {bound} }}>(&instruction, &handles, signer_seeds)\n\
         \x20           }};\n\
         {data_code}\
         \x20       }}\n\
         \x20       #[cfg(feature = \"solana\")]\n\
         \x20       {{\n\
         \x20           self.{call_fn}({signed_call_literal})\n\
         \x20       }}\n\
         \x20   }}\n",
        params = params_signed.join(",\n        "),
        metas = metas.join(", "),
        handles = handles.join(", "),
    )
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
                "name": "act", "discriminator": [1], "accounts": [], "args": args
            }],
            "accounts": [], "events": [], "errors": [], "constants": [],
        })
        .to_string();
        let idl = Idl::from_json(&idl).unwrap();
        generate_cpi_ix(&idl.instructions[0], &idl)
    }

    fn generated_with_account_list(accounts: serde_json::Value) -> String {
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
        generate_cpi_ix(&idl.instructions[0], &idl)
    }

    #[test]
    fn a_remaining_entry_keeps_the_remaining_method_with_its_limit_and_flags() {
        let code = generated_with_account_list(json!([
            { "name": "payer", "signer": true, "writable": true },
            { "name": "bets", "writable": true, "remaining": { "max": 61 } }
        ]));
        assert!(
            code.contains("fn batch_with_remaining_accounts<'a>("),
            "{code}"
        );
        assert!(!code.contains("__cpi_batch"), "{code}");
        assert!(
            code.contains(
                "Calls `batch` with the accounts of `bets`: at most 61. Each is sent writable."
            ),
            "{code}"
        );
        assert!(
            code.contains("if remaining_accounts.len() > 61 {"),
            "{code}"
        );
        assert!(
            code.contains(
                "map(|(acc, _, is_signer)| (crate::sdk_core_cpi::ToCpiHandle::to_cpi_handle(acc), true, *is_signer))"
            ),
            "{code}"
        );
        assert!(!code.contains("|| false"), "{code}");
        assert!(!code.contains("pub bets:"), "{code}");
    }

    #[test]
    fn a_list_call_reserves_room_for_the_declared_accounts_and_the_list() {
        let code = generated_with_account_list(json!([
            { "name": "payer", "signer": true },
            { "name": "bets", "remaining": { "max": 70 } }
        ]));
        const BOUND: &str = "<{ crate::sdk_core_cpi::cpi::cpi_account_bound(1, 70) }>(";
        for invoke in [
            "invoke_signed_pinocchio_listed::",
            "invoke_signed_accounts::",
        ] {
            assert!(code.contains(&format!("{invoke}{BOUND}")), "{code}");
        }
        assert!(!code.contains("MaybeUninit"), "{code}");
        assert!(!code.contains("Vec"), "{code}");
        assert!(
            code.contains("#[inline(never)]\n    fn batch_with_remaining_accounts"),
            "{code}"
        );
    }

    #[test]
    fn a_call_without_a_list_refuses_extra_accounts_and_sizes_its_arrays_exactly() {
        let code = generated_with_accounts();
        assert!(
            code.contains("if !remaining_accounts.is_empty() {"),
            "{code}"
        );
        assert!(!code.contains("in remaining_accounts {"), "{code}");
        assert_eq!(code.matches("uninit() }; 4];").count(), 2, "{code}");
        assert!(!code.contains("#[inline(never)]"), "{code}");
    }

    #[test]
    fn an_instruction_without_a_remaining_entry_has_no_public_remaining_method() {
        let code = generated_with_account_list(json!([{ "name": "payer", "signer": true }]));
        assert!(!code.contains("batch_with_remaining_accounts"), "{code}");
        assert!(code.contains("fn __cpi_batch<'a>("), "{code}");
        assert!(
            code.contains("#[doc(hidden)]\n    fn __cpi_batch"),
            "{code}"
        );
        assert!(!code.contains("remaining_accounts.len() >"), "{code}");
    }

    fn pinocchio_block(args: serde_json::Value) -> String {
        let code = generated(args);
        let start = code
            .find("#[cfg(feature = \"pinocchio\")]")
            .expect("pinocchio block");
        let end = code
            .find("#[cfg(feature = \"solana\")]")
            .expect("solana block");
        code[start..end].to_string()
    }

    #[test]
    fn pod_args_are_viewed_in_place_without_a_vec() {
        let block = pinocchio_block(json!([{ "name": "amount", "type": "u64" }]));
        assert!(block.contains("bytes_of(&ix_wire)"), "{block}");
        assert!(!block.contains("Vec::new()"), "{block}");
    }

    #[test]
    fn fixed_wincode_args_are_given_stack_room_of_exactly_their_size() {
        let block = pinocchio_block(json!([{ "name": "amount", "type": "u64" }]));
        assert!(
            block.contains(
                "with_wincode_data::<{ crate::sdk_core_cpi::cpi::wincode_stack_len::<ActCpiIxArgs>(1) }, _, ()>("
            ),
            "{block}"
        );
        assert!(!block.contains("with_data::<"), "{block}");
    }

    #[test]
    fn only_args_of_a_fixed_size_are_checked_against_the_limit_when_compiling() {
        const LIMIT: &str = "> crate::sdk_core_cpi::cpi::STACK_DATA_LEN {";
        let fixed = generated(json!([{ "name": "amount", "type": "u64" }]));
        let checked_layouts: usize = [
            "#[cfg(not(feature = \"wincode\"))]",
            "#[cfg(not(any(feature = \"borsh\", feature = \"wincode\")))]",
            "#[cfg(feature = \"borsh\")]",
        ]
        .iter()
        .map(|cfg| fixed.matches(cfg).count())
        .sum();
        assert!(checked_layouts > 0, "{fixed}");
        assert_eq!(fixed.matches(LIMIT).count(), checked_layouts, "{fixed}");
        assert!(
            fixed.contains("if 1 + core::mem::size_of::<u64>() > crate"),
            "{fixed}"
        );
        let run_time = generated(json!([{ "name": "title", "type": "string" }]));
        assert!(!run_time.contains(LIMIT), "{run_time}");
    }

    #[test]
    fn no_generated_cpi_path_unwraps_a_result() {
        for args in [
            json!([{ "name": "amount", "type": "u64" }]),
            json!([{ "name": "limit", "type": { "option": "u64" } }]),
            json!([{ "name": "title", "type": "string" }]),
        ] {
            let code = generated(args);
            assert!(!code.contains(".unwrap()"), "{code}");
        }
    }

    #[test]
    fn an_option_arg_is_written_into_an_exactly_sized_stack_buffer() {
        let block = pinocchio_block(json!([
            { "name": "amount", "type": "u64" },
            { "name": "limit", "type": { "option": "u64" } }
        ]));
        assert!(
            block.contains(
                "CpiDataBuffer::<{ 1 + core::mem::size_of::<u64>() + 1 + core::mem::size_of::<u64>() }>"
            ),
            "{block}"
        );
        assert!(block.contains("send(ix_data.bytes()?)"), "{block}");
        assert!(!block.contains("Vec::new()"), "{block}");
    }

    const RUN_TIME_DATA: &str = "with_data::<{ crate::sdk_core_cpi::cpi::STACK_DATA_LEN }, ()>(";

    #[test]
    fn a_zc_string_arg_is_given_the_stack_room_of_run_time_data() {
        let block = pinocchio_block(json!([
            { "name": "amount", "type": "u64" },
            { "name": "title", "type": "string" }
        ]));
        assert!(block.contains(RUN_TIME_DATA), "{block}");
        assert!(block.contains("ix_data.write_wincode(&args)?;"), "{block}");
        assert!(!block.contains("Vec"), "{block}");
    }

    #[test]
    fn a_trailing_bytes_arg_is_written_raw_after_the_other_args() {
        let block = pinocchio_block(json!([
            { "name": "tag", "type": "u64" },
            { "name": "payload", "type": "bytes" }
        ]));
        assert!(block.contains(RUN_TIME_DATA), "{block}");
        let wincode = &block[block.find("ix_data.write_wincode(&args)?;").unwrap()..];
        assert!(
            wincode.contains("ix_data.extend_from_slice(payload);"),
            "{block}"
        );
        assert!(!block.contains("bytes_of(&ix_wire)"), "{block}");
        assert!(!block.contains("CpiDataBuffer"), "{block}");
    }

    #[test]
    fn a_lone_trailing_bytes_arg_is_the_discriminator_then_the_raw_bytes() {
        let block = pinocchio_block(json!([{ "name": "payload", "type": "bytes" }]));
        assert!(block.contains(RUN_TIME_DATA), "{block}");
        assert!(
            block.contains("ix_data.extend_from_slice(payload);"),
            "{block}"
        );
        assert!(!block.contains("write_wincode"), "{block}");
        assert!(!block.contains("IxArgs"), "{block}");
    }

    #[test]
    fn the_call_struct_and_methods_borrow_a_trailing_bytes_arg() {
        let code = generated(json!([
            { "name": "tag", "type": "u64" },
            { "name": "payload", "type": "bytes" }
        ]));
        assert!(code.contains("pub payload: &'a [u8],"), "{code}");
        assert!(code.contains("payload: &[u8]"), "{code}");
        let solana = &code[code.find("#[cfg(feature = \"solana\")]").unwrap()..];
        assert!(
            solana.contains("ix_data.extend_from_slice(payload);"),
            "{solana}"
        );
    }

    fn accounts_written_by(block: &str, marker: &str) -> Vec<String> {
        block
            .lines()
            .filter(|line| line.contains(marker))
            .filter_map(|line| {
                let rest = line.split("accounts.").nth(1)?;
                Some(
                    rest.chars()
                        .take_while(|c| c.is_alphanumeric() || *c == '_')
                        .collect(),
                )
            })
            .collect()
    }

    #[test]
    fn the_metas_and_the_handles_are_built_from_the_same_accounts_in_the_same_order() {
        let code = generated_with_accounts();
        let start = code
            .find("#[cfg(feature = \"pinocchio\")]")
            .expect("pinocchio block");
        let end = code
            .find("#[cfg(feature = \"solana\")]")
            .expect("solana block");
        let block = &code[start..end];
        let metas = accounts_written_by(block, "metas_arr[idx].write(");
        let handles = accounts_written_by(block, "handles_arr[h_idx].write(");
        assert_eq!(
            metas,
            vec!["payer", "vault", "owner", "token_program"],
            "{block}"
        );
        assert_eq!(metas, handles, "{block}");
        assert!(
            block.contains(
                "invoke_signed_pinocchio_paired_with_bounds::<{ crate::sdk_core_cpi::cpi::cpi_account_bound(4, 0) }>("
            ),
            "{block}"
        );
        assert!(
            !block.contains("invoke_signed_pinocchio_handles("),
            "{block}"
        );
    }

    /// The `act_signed` method of the generated impl, not the trait's
    /// declaration of it.
    fn fixed_size_fn(code: &str) -> &str {
        let start = code.rfind("fn act_signed<'a>(").expect("act_signed impl");
        &code[start..]
    }

    fn accounts_in(line_start: &str, text: &str) -> Vec<String> {
        let line = text
            .lines()
            .find(|line| line.trim_start().starts_with(line_start))
            .expect(line_start);
        line.split("accounts.")
            .skip(1)
            .map(|rest| {
                rest.chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect()
            })
            .collect()
    }

    /// The handle indices the metas line reads their addresses from, in order.
    fn handle_indices_in_metas(text: &str) -> Vec<usize> {
        let line = text
            .lines()
            .find(|line| line.trim_start().starts_with("let metas:"))
            .expect("let metas:");
        line.split("handles[")
            .skip(1)
            .map(|rest| {
                rest.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
                    .parse()
                    .expect("an index")
            })
            .collect()
    }

    #[test]
    fn the_declared_accounts_are_sent_through_the_fixed_size_invoke_in_order() {
        let code = generated_with_accounts();
        let body = fixed_size_fn(&code);
        let handles = accounts_in("let handles:", body);
        assert_eq!(
            handles,
            vec!["payer", "vault", "owner", "token_program"],
            "{body}"
        );
        assert_eq!(handle_indices_in_metas(body), vec![0, 1, 2, 3], "{body}");
        assert!(
            body.find("let handles:") < body.find("let metas:"),
            "the handles are built before the metas borrow them: {body}"
        );
        assert!(body.contains("; 4] = ["), "{body}");
        assert!(
            body.contains("cpi_account_bound(4, 0) }>(&instruction, &handles, signer_seeds)"),
            "{body}"
        );
        let pinocchio_part = &body[..body.find("#[cfg(feature = \"solana\")]").expect("solana")];
        assert!(
            !pinocchio_part.contains("remaining_accounts"),
            "{pinocchio_part}"
        );
    }

    #[test]
    fn the_unsigned_method_calls_the_signed_one_with_no_signers() {
        let code = generated(json!([{ "name": "amount", "type": "u64" }]));
        assert!(code.contains("self.act_signed(amount, &[])"), "{code}");
        let code = generated_with_accounts();
        assert!(code.contains("self.act_signed(accounts, &[])"), "{code}");
    }

    #[test]
    fn an_absent_optional_account_still_fills_its_slot_in_the_fixed_size_call() {
        let idl = json!({
            "address": "11111111111111111111111111111111",
            "metadata": {
                "name": "p", "version": "0.1.0", "description": "d",
                "serialization": "bytemuck"
            },
            "instructions": [{
                "name": "act", "discriminator": [1],
                "accounts": [
                    { "name": "payer", "writable": true, "signer": true },
                    { "name": "extra", "optional": true }
                ],
                "args": []
            }],
            "accounts": [], "events": [], "errors": [], "constants": [],
        })
        .to_string();
        let idl = Idl::from_json(&idl).unwrap();
        let code = generate_cpi_ix(&idl.instructions[0], &idl);
        let body = fixed_size_fn(&code);
        assert!(body.contains("; 2] = ["), "{body}");
        assert_eq!(accounts_in("let handles:", body), vec!["payer", "extra"]);
        assert_eq!(handle_indices_in_metas(body), vec![0, 1], "{body}");
        assert!(
            body.contains(
                "unwrap_or_else(|| crate::sdk_core_cpi::ToCpiHandle::to_cpi_handle(self))"
            ),
            "{body}"
        );
    }

    fn generated_with_accounts() -> String {
        let idl = json!({
            "address": "11111111111111111111111111111111",
            "metadata": {
                "name": "p", "version": "0.1.0", "description": "d",
                "serialization": "bytemuck"
            },
            "instructions": [{
                "name": "act", "discriminator": [1],
                "accounts": [
                    { "name": "payer", "writable": true, "signer": true },
                    { "name": "vault", "writable": true },
                    { "name": "owner" },
                    { "name": "token_program" }
                ],
                "args": []
            }],
            "accounts": [], "events": [], "errors": [], "constants": [],
        })
        .to_string();
        let idl = Idl::from_json(&idl).unwrap();
        generate_cpi_ix(&idl.instructions[0], &idl)
    }

    #[test]
    fn the_pinocchio_block_has_no_borsh_branch() {
        for args in [
            json!([]),
            json!([{ "name": "amount", "type": "u64" }]),
            json!([{ "name": "limit", "type": { "option": "u64" } }]),
            json!([{ "name": "title", "type": "string" }]),
        ] {
            let block = pinocchio_block(args);
            assert!(!block.contains("borsh"), "{block}");
        }
    }
}
