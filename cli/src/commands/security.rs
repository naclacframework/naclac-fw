//! `naclac security upload` — publishes `programs/<name>/security.json` as the
//! program's canonical `security` metadata account in Solana's Program
//! Metadata Program, the account Solana Explorer reads for a program's name,
//! logo and security contacts. Reuses the IDL command's transaction, rent and
//! buffer handling; only the seed, the validated content and the change
//! confirmation are specific to security metadata.

use {
    crate::{
        commands::{
            idl::{self, OnChainAccount, Session},
            workspace,
        },
        ui,
    },
    flate2::{write::ZlibEncoder, Compression as ZlibCompression},
    naclac_idl::program_metadata::{data_source, encoding, format, header},
    serde_json::{Map, Value},
    std::{
        fs,
        io::Write as _,
        path::{Path, PathBuf},
    },
};

const SEED: &str = "security";
const BUFFER_SEED: &str = "security-buffer";
const FILE_NAME: &str = "security.json";

const REQUIRED_FIELDS: &[&str] = &["name", "project_url", "contacts", "policy"];
const TEXT_FIELDS: &[&str] = &[
    "name",
    "project_url",
    "policy",
    "encryption",
    "source_code",
    "source_release",
    "source_revision",
    "acknowledgements",
    "expiry",
    "logo",
    "description",
    "notification",
    "sdk",
    "version",
];
const LIST_FIELDS: &[&str] = &["contacts", "preferred_languages", "auditors"];
const HTTPS_FIELDS: &[&str] = &["project_url", "logo"];

/// Where the security metadata of the program named `program_name` in
/// Naclac.toml is kept.
pub fn path(workspace_root: &Path, program_name: &str) -> PathBuf {
    workspace_root
        .join("programs")
        .join(program_name)
        .join(FILE_NAME)
}

/// Marks every value of a scaffolded `security.json` that its author still
/// has to fill in. A file holding it anywhere is never uploaded.
pub const PLACEHOLDER: &str = "REPLACE_ME";

/// The `security.json` written into a new program's folder: the values known
/// at scaffold time, and [`PLACEHOLDER`] for the required ones that are not.
pub fn template(program_name: &str, version: &str) -> String {
    format!(
        r#"{{
  "name": "{program_name}",
  "version": "{version}",
  "sdk": "naclac",
  "project_url": "https://{PLACEHOLDER}",
  "contacts": ["{PLACEHOLDER}"],
  "policy": "https://{PLACEHOLDER}",
  "logo": "https://{PLACEHOLDER}"
}}
"#
    )
}

fn holds_placeholder(value: &Value) -> bool {
    match value {
        Value::String(text) => text.contains(PLACEHOLDER),
        Value::Array(items) => items.iter().any(holds_placeholder),
        _ => false,
    }
}

fn is_https_url(text: &str) -> bool {
    text.strip_prefix("https://")
        .is_some_and(|rest| !rest.is_empty() && !rest.contains(char::is_whitespace))
}

fn is_expiry(text: &str) -> bool {
    let bytes = text.as_bytes();
    let pattern = b"dddd-dd-ddTdd:dd:ddZ";
    if bytes.len() != pattern.len()
        || !bytes.iter().zip(pattern).all(|(byte, shape)| {
            if *shape == b'd' {
                byte.is_ascii_digit()
            } else {
                byte == shape
            }
        })
    {
        return false;
    }
    let number =
        |from: usize| u32::from(bytes[from] - b'0') * 10 + u32::from(bytes[from + 1] - b'0');
    (1..=12).contains(&number(5))
        && (1..=31).contains(&number(8))
        && number(11) < 24
        && number(14) < 60
        && number(17) < 60
}

fn check_text(key: &str, value: &Value) -> Result<(), String> {
    let text = value
        .as_str()
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| format!("`{key}` must be a non-empty string."))?;
    if HTTPS_FIELDS.contains(&key) && !is_https_url(text) {
        return Err(format!("`{key}` must be an https:// URL."));
    }
    if key == "expiry" && !is_expiry(text) {
        return Err("`expiry` must look like 2027-11-29T00:00:00Z.".to_string());
    }
    Ok(())
}

fn check_list(key: &str, value: &Value) -> Result<(), String> {
    let items = value
        .as_array()
        .filter(|items| !items.is_empty())
        .ok_or_else(|| format!("`{key}` must be a non-empty array of strings."))?;
    if items
        .iter()
        .all(|item| item.as_str().is_some_and(|text| !text.trim().is_empty()))
    {
        Ok(())
    } else {
        Err(format!("`{key}` must contain only non-empty strings."))
    }
}

/// Parses `text` as the content of a `security.json`: one JSON object with
/// every required field, only fields Solana Explorer reads, and each field of
/// the type Explorer expects. Anything else is an error naming the field, so
/// a misspelt or empty field is never uploaded silently.
fn parse(text: &str) -> Result<Map<String, Value>, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("Not valid JSON: {e}."))?;
    let Value::Object(fields) = value else {
        return Err("The file must hold one JSON object.".to_string());
    };
    for required in REQUIRED_FIELDS {
        if !fields.contains_key(*required) {
            return Err(format!("Missing required field `{required}`."));
        }
    }
    for (key, value) in &fields {
        if LIST_FIELDS.contains(&key.as_str()) {
            check_list(key, value)?;
        } else if TEXT_FIELDS.contains(&key.as_str()) {
            check_text(key, value)?;
        } else {
            return Err(format!(
                "Unknown field `{key}`; see `naclac security upload --help` for the allowed fields."
            ));
        }
    }
    let unfinished: Vec<&str> = fields
        .iter()
        .filter(|(_, value)| holds_placeholder(value))
        .map(|(key, _)| key.as_str())
        .collect();
    if !unfinished.is_empty() {
        return Err(format!(
            "Replace the {PLACEHOLDER} values in: {}.",
            unfinished.join(", ")
        ));
    }
    Ok(fields)
}

/// The fields of `new` that differ from `old`, as one line for the
/// confirmation prompt.
fn change_summary(old: &Map<String, Value>, new: &Map<String, Value>) -> String {
    let changed: Vec<&str> = new
        .iter()
        .filter(|(key, value)| old.get(*key).is_some_and(|previous| previous != *value))
        .map(|(key, _)| key.as_str())
        .collect();
    let added: Vec<&str> = new
        .keys()
        .filter(|key| !old.contains_key(*key))
        .map(String::as_str)
        .collect();
    let removed: Vec<&str> = old
        .keys()
        .filter(|key| !new.contains_key(*key))
        .map(String::as_str)
        .collect();
    let parts: Vec<String> = [("changed", changed), ("added", added), ("removed", removed)]
        .into_iter()
        .filter(|(_, fields)| !fields.is_empty())
        .map(|(label, fields)| format!("{label}: {}", fields.join(", ")))
        .collect();
    if parts.is_empty() {
        "no field changes, only formatting".to_string()
    } else {
        parts.join("; ")
    }
}

/// The fields stored in `account`, or `None` when it does not hold a UTF-8
/// JSON object stored directly.
fn stored_fields(account: &OnChainAccount) -> Option<Map<String, Value>> {
    let parsed = header::parse_header(&account.data)?;
    if parsed.encoding != encoding::UTF8
        || parsed.format != format::JSON
        || parsed.data_source != data_source::DIRECT
    {
        return None;
    }
    let payload = header::payload(&account.data, &parsed)?;
    let text = idl::decompress(parsed.compression, payload).ok()?;
    match serde_json::from_slice(&text).ok()? {
        Value::Object(fields) => Some(fields),
        _ => None,
    }
}

fn compress(text: &str) -> Result<Vec<u8>, String> {
    let mut encoder = ZlibEncoder::new(Vec::new(), ZlibCompression::default());
    encoder
        .write_all(text.as_bytes())
        .map_err(|e| format!("Failed to compress the security metadata: {e}"))?;
    encoder
        .finish()
        .map_err(|e| format!("Failed to compress the security metadata: {e}"))
}

/// Uploads `programs/<name>/security.json` for the program at
/// `program_id_str`, creating the metadata account when absent and updating
/// it in place otherwise. An account that already holds exactly this content
/// is left alone unless `force`. Replacing existing content asks for
/// confirmation, listing the fields that change, unless `yes`; with neither
/// `yes` nor a terminal to ask on, it is an error.
pub fn execute_upload(program_id_str: &str, force: bool, yes: bool) -> Result<(), String> {
    let session = Session::open_for(program_id_str, SEED, BUFFER_SEED, "security metadata")?;
    let root = workspace::root();
    let program_name =
        idl::find_program_name(&root, program_id_str, &session.cluster).ok_or_else(|| {
            format!(
                "Could not find program '{program_id_str}' in Naclac.toml under [programs.{}].",
                session.cluster
            )
        })?;

    let file = path(&root, &program_name);
    let text = fs::read_to_string(&file).map_err(|e| {
        format!(
            "Cannot read {}: {e}. Create it with at least name, project_url, contacts and policy.",
            file.display()
        )
    })?;
    let fields = parse(&text).map_err(|e| format!("{}: {e}", file.display()))?;

    idl::require_authorized(&session)?;
    let existing = idl::fetch_account(&session.client, &session.metadata_pda)?;
    let pda = ui::short(&session.metadata_pda.to_string());

    if !force
        && existing
            .as_ref()
            .is_some_and(|account| idl::holds_exactly(account, &text))
    {
        ui::success(format!("Security metadata unchanged {pda}"));
        return Ok(());
    }

    let updating = existing.as_ref().is_some_and(idl::is_metadata_account);
    if updating {
        let summary = match existing.as_ref().and_then(stored_fields) {
            Some(old) => change_summary(&old, &fields),
            None => "the stored content could not be read as security.json".to_string(),
        };
        idl::confirm_irreversible(
            &format!(
                "Replace the security metadata of {program_name} on {} ({summary})?",
                session.cluster
            ),
            yes,
        )?;
    }

    let compressed = compress(&text)?;
    let step = ui::Step::start("Uploading the security metadata");
    let written = if updating {
        idl::update_existing(&session, &compressed)
    } else {
        idl::create_new(&session, &session.seed, &compressed)
    };
    match written {
        Ok(()) => {
            let transactions = session.transactions.get();
            step.done(format!(
                "Security metadata {} {pda} ({transactions} transaction{})",
                if updating { "updated" } else { "uploaded" },
                if transactions == 1 { "" } else { "s" }
            ));
            Ok(())
        }
        Err(error) => {
            step.clear();
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = r#"{
        "name": "na",
        "project_url": "https://example.com",
        "contacts": ["email:security@example.com"],
        "policy": "https://example.com/policy"
    }"#;

    fn fields(text: &str) -> Map<String, Value> {
        parse(text).expect("fixture parses")
    }

    #[test]
    fn minimal_file_is_accepted() {
        assert!(parse(VALID).is_ok());
    }

    #[test]
    fn every_optional_field_is_accepted() {
        let text = r#"{
            "name": "na", "project_url": "https://example.com",
            "contacts": ["email:a@b.c"], "policy": "https://example.com",
            "preferred_languages": ["en"], "encryption": "https://example.com/key",
            "source_code": "https://github.com/a/b", "source_release": "v1",
            "source_revision": "abc", "auditors": ["https://example.com/audit"],
            "acknowledgements": "https://example.com/thanks",
            "expiry": "2027-11-29T00:00:00Z", "logo": "https://example.com/l.png",
            "description": "d", "notification": "https://example.com/n",
            "sdk": "naclac", "version": "0.1.0"
        }"#;
        assert!(parse(text).is_ok());
    }

    #[test]
    fn missing_required_field_is_named() {
        for required in REQUIRED_FIELDS {
            let mut value: Value = serde_json::from_str(VALID).unwrap();
            value.as_object_mut().unwrap().remove(*required);
            let error = parse(&value.to_string()).unwrap_err();
            assert!(error.contains(required), "{error}");
        }
    }

    #[test]
    fn unknown_field_is_rejected() {
        let text = VALID.replace(
            "\"name\": \"na\",",
            "\"name\": \"na\", \"project_ulr\": \"x\",",
        );
        assert!(parse(&text).unwrap_err().contains("project_ulr"));
    }

    #[test]
    fn empty_and_mistyped_fields_are_rejected() {
        let empty = VALID.replace("\"na\"", "\"\"");
        assert!(parse(&empty).unwrap_err().contains("`name`"));
        let wrong_type = VALID.replace("[\"email:security@example.com\"]", "\"email:a@b.c\"");
        assert!(parse(&wrong_type).unwrap_err().contains("`contacts`"));
        let empty_item = VALID.replace("email:security@example.com", "");
        assert!(parse(&empty_item).unwrap_err().contains("`contacts`"));
        let empty_list = VALID.replace("[\"email:security@example.com\"]", "[]");
        assert!(parse(&empty_list).unwrap_err().contains("`contacts`"));
    }

    #[test]
    fn non_object_and_invalid_json_are_rejected() {
        assert!(parse("[]").is_err());
        assert!(parse("not json").is_err());
    }

    #[test]
    fn url_fields_must_be_https() {
        let http = VALID.replace("https://example.com\"", "http://example.com\"");
        assert!(parse(&http).unwrap_err().contains("`project_url`"));
        let logo = VALID.replace(
            "\"name\": \"na\",",
            "\"name\": \"na\", \"logo\": \"ftp://x/y.png\",",
        );
        assert!(parse(&logo).unwrap_err().contains("`logo`"));
    }

    #[test]
    fn expiry_shape_is_enforced() {
        assert!(is_expiry("2027-11-29T00:00:00Z"));
        assert!(is_expiry("2027-12-31T23:59:59Z"));
        assert!(!is_expiry("2027-11-29"));
        assert!(!is_expiry("2027-13-29T00:00:00Z"));
        assert!(!is_expiry("2027-11-32T00:00:00Z"));
        assert!(!is_expiry("2027-11-29T24:00:00Z"));
        assert!(!is_expiry("2027-11-29T00:00:00+01:00"));
        assert!(!is_expiry("2027-11-29 00:00:00Z"));
    }

    #[test]
    fn change_summary_lists_changed_added_and_removed_fields() {
        let old = fields(VALID);
        let mut new = old.clone();
        new.insert("name".to_string(), Value::String("other".to_string()));
        new.insert("sdk".to_string(), Value::String("naclac".to_string()));
        new.remove("policy");
        assert_eq!(
            change_summary(&old, &new),
            "changed: name; added: sdk; removed: policy"
        );
    }

    #[test]
    fn change_summary_of_equal_fields_says_formatting_only() {
        let old = fields(VALID);
        assert_eq!(
            change_summary(&old, &old),
            "no field changes, only formatting"
        );
    }

    #[test]
    fn scaffolded_file_is_rejected_until_every_placeholder_is_replaced() {
        let scaffold = template("counter", "0.1.0");
        let error = parse(&scaffold).unwrap_err();
        for field in ["project_url", "contacts", "policy", "logo"] {
            assert!(error.contains(field), "{error}");
        }
        assert!(!error.contains("name"), "{error}");
        let filled = scaffold.replace(PLACEHOLDER, "example.com");
        let parsed = fields(&filled);
        assert_eq!(parsed["name"], "counter");
        assert_eq!(parsed["version"], "0.1.0");
        assert_eq!(parsed["sdk"], "naclac");
    }

    #[test]
    fn one_remaining_placeholder_is_still_rejected() {
        let text = VALID.replace("\"na\"", "\"REPLACE_ME\"");
        assert!(parse(&text).unwrap_err().contains("name"));
        let in_list = VALID.replace("email:security@example.com", "email:REPLACE_ME");
        assert!(parse(&in_list).unwrap_err().contains("contacts"));
    }

    #[test]
    fn path_is_inside_the_program_folder() {
        assert_eq!(
            path(Path::new("/w"), "counter"),
            Path::new("/w/programs/counter/security.json")
        );
    }
}
