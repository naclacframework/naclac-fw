//! Expands every Accounts struct of the compile-fail fixtures, the examples and the suite programs
//! with its keys in the `::` style and in the grouped one, and requires the same output, compile
//! errors included.

use {
    super::{
        field::parser::{read_keys, Key},
        group::Collected,
        with_groups,
    },
    quote::ToTokens,
    std::{
        collections::HashMap,
        fs,
        path::{Path, PathBuf},
    },
    syn::{Attribute, Data, DeriveInput, Field, Item, Meta, Type},
};

fn value_text(key: &Key) -> String {
    let exprs: Vec<String> = key
        .exprs()
        .map(|expr| expr.to_token_stream().to_string())
        .collect();
    if exprs.is_empty() {
        String::new()
    } else {
        let start = if key.has_value() { "=" } else { "@" };
        format!(" {start} {}", exprs.join(" @ "))
    }
}

fn namespace_of(key: &Key) -> Vec<String> {
    let segments = key.namespace.iter().flat_map(|path| &path.segments);
    segments.map(|s| s.ident.to_string()).collect()
}

fn single(key: &Key) -> String {
    match key.name.to_string().as_str() {
        "unsafe" => "unsafe(alias)".to_string(),
        name => format!("{name}{}", value_text(key)),
    }
}

fn plain(keys: &[Key]) -> String {
    let written = keys.iter().map(|key| {
        let namespace = namespace_of(key);
        if namespace.is_empty() {
            single(key)
        } else if namespace == ["realloc"] && key.name == "space" {
            format!("realloc{}", value_text(key))
        } else {
            format!("{}::{}{}", namespace.join("::"), key.name, value_text(key))
        }
    });
    written.collect::<Vec<_>>().join(", ")
}

/// Neighbouring keys of one namespace share its parentheses.
fn grouped(keys: &[Key]) -> String {
    let mut written: Vec<(Vec<String>, Vec<String>)> = Vec::new();
    for key in keys {
        let namespace = namespace_of(key);
        match written.last_mut() {
            Some((last, inner)) if *last == namespace && !namespace.is_empty() => {
                inner.push(single(key));
            }
            _ => written.push((namespace, vec![single(key)])),
        }
    }
    let groups = written.into_iter().map(|(namespace, inner)| {
        let inner = inner.join(", ");
        namespace
            .iter()
            .rev()
            .fold(inner, |inner, word| format!("{word}({inner})"))
    });
    groups.collect::<Vec<_>>().join(", ")
}

fn is_account(attr: &Attribute) -> bool {
    attr.path().is_ident("account") && matches!(attr.meta, Meta::List(_))
}

/// `ast` with the keys of every field written by `style`. Keys that can't be read are kept.
fn restyled(ast: &DeriveInput, style: fn(&[Key]) -> String) -> DeriveInput {
    let mut ast = ast.clone();
    let Data::Struct(data) = &mut ast.data else {
        return ast;
    };
    for field in &mut data.fields {
        let Ok(keys) = read_keys(&field.attrs) else {
            continue;
        };
        let mut text = Some(style(&keys));
        field.attrs.retain_mut(|attr| {
            if !is_account(attr) {
                return true;
            }
            match (&mut attr.meta, text.take()) {
                (Meta::List(list), Some(text)) => {
                    list.tokens = text.parse().unwrap();
                    true
                }
                _ => false,
            }
        });
    }
    ast
}

fn namespaced_keys(ast: &DeriveInput) -> usize {
    let Data::Struct(data) = &ast.data else {
        return 0;
    };
    let keys = |field: &Field| read_keys(&field.attrs).unwrap_or_default();
    let has_namespace = |key: &Key| key.namespace.is_some();
    data.fields
        .iter()
        .map(|field| keys(field).iter().filter(|key| has_namespace(key)).count())
        .sum()
}

fn structs_of(items: Vec<Item>, found: &mut HashMap<String, DeriveInput>) {
    for item in items {
        match item {
            Item::Struct(item) if naclac_syn::parser::derives(&item.attrs, "Accounts") => {
                let name = item.ident.to_string();
                found.insert(name, DeriveInput::from(item));
            }
            Item::Mod(module) => {
                let items = module.content.map(|(_, items)| items);
                structs_of(items.unwrap_or_default(), found);
            }
            _ => {}
        }
    }
}

/// The structs of the account groups `ast` takes, in declared order, or `None` when one is not in
/// `structs`.
fn groups_of<'a>(
    ast: &DeriveInput,
    structs: &'a HashMap<String, DeriveInput>,
) -> Option<Vec<&'a DeriveInput>> {
    let Data::Struct(data) = &ast.data else {
        return Some(Vec::new());
    };
    let is_group = |field: &&Field| {
        let keys = read_keys(&field.attrs).unwrap_or_default();
        matches!(keys.as_slice(), [key] if key.is("group") && !key.has_value())
    };
    data.fields
        .iter()
        .filter(is_group)
        .map(|field| match &field.ty {
            Type::Path(ty) => structs.get(&ty.path.segments.last()?.ident.to_string()),
            _ => None,
        })
        .collect()
}

fn expansion(ast: &DeriveInput, groups: &[DeriveInput]) -> String {
    let collected = Collected {
        outer: ast.to_token_stream(),
        groups: groups.iter().map(ToTokens::to_token_stream).collect(),
    };
    with_groups(collected)
        .unwrap_or_else(|error| error.to_compile_error())
        .to_string()
}

fn rust_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if path.is_dir() {
            if !["target", "artifacts", "node_modules", "unfinished"].contains(&name.as_str()) {
                rust_files(&path, files);
            }
        } else if name.ends_with(".rs") {
            files.push(path);
        }
    }
}

fn sources(dir: &str) -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(dir);
    let mut files = Vec::new();
    rust_files(&root, &mut files);
    files
}

fn structs_in(files: &[PathBuf]) -> HashMap<String, DeriveInput> {
    let mut found = HashMap::new();
    for file in files {
        let text = fs::read_to_string(file).unwrap();
        if let Ok(file) = syn::parse_file(&text) {
            structs_of(file.items, &mut found);
        }
    }
    found
}

/// Compares the styles of every struct in `structs`, and returns how many keys with a namespace
/// they have in all.
fn compare(structs: &HashMap<String, DeriveInput>, origin: &str) -> usize {
    let mut compared = 0;
    for (name, ast) in structs {
        let Some(groups) = groups_of(ast, structs) else {
            continue;
        };
        let keys = namespaced_keys(ast);
        if keys == 0 && !groups.iter().any(|group| namespaced_keys(group) > 0) {
            continue;
        }
        let written: Vec<DeriveInput> = groups.iter().map(|group| (*group).clone()).collect();
        let expected = expansion(ast, &written);
        for style in [plain, grouped] {
            let groups: Vec<DeriveInput> = groups.iter().map(|g| restyled(g, style)).collect();
            let restyled = restyled(ast, style);
            assert!(
                expansion(&restyled, &groups) == expected,
                "{origin}: `{name}` expands differently when written as\n{}",
                restyled.to_token_stream()
            );
        }
        compared += keys;
    }
    compared
}

#[test]
fn every_compile_fail_fixture_gives_the_same_code_and_errors_in_both_styles() {
    let mut keys = 0;
    for file in sources("tests/compile-fail/tests") {
        let structs = structs_in(std::slice::from_ref(&file));
        keys += compare(&structs, &file.display().to_string());
    }
    assert!(keys > 100, "only {keys} keys were compared");
}

/// The folders of `dir` that hold a program, each with all its source files.
fn programs(dir: &str) -> HashMap<PathBuf, Vec<PathBuf>> {
    let mut programs: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();
    for file in sources(dir) {
        let program = file.ancestors().find(|path| path.ends_with("src"));
        if let Some(program) = program.map(Path::to_path_buf) {
            programs.entry(program).or_default().push(file);
        }
    }
    programs
}

#[test]
fn every_program_gives_the_same_code_in_both_styles() {
    for (dir, least) in [("examples", 40), ("tests/token", 40)] {
        let programs = programs(dir);
        let keys: usize = programs
            .iter()
            .map(|(program, files)| compare(&structs_in(files), &program.display().to_string()))
            .sum();
        assert!(keys > least, "only {keys} keys of {dir} were compared");
    }
}
