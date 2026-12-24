//! An extract of GitHub's public GraphQL schema: the types the reads of the product and of the prototype go
//! through, each with its fields, the type each field names, whether it is a connection and the names of its
//! arguments (#655). The fake `gh` walks a read with it ([`crate::check_connections`]), so a field the type does
//! not have, an argument the field does not take and a connection read with neither `first` nor `last` are refused
//! as GitHub refuses them, inside a fragment too.
//!
//! The extract is data, taken by introspection, not a table written from memory: `github_schema.txt` beside this
//! file, built into the binary. To take it again, with `gh` signed in, run
//! `cargo test -p regia-conformance --test fake_gh -- --ignored the_schema_extract_is_github_s`: one read of the
//! schema (`__schema`, which GitHub answers to an introspection of no more than two uses of `fields`), no data of a
//! repo and no write. It writes the file and fails if the file changed. A type a new read goes through is added to
//! [`EXTRACT_TYPES`] first.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::Value;

/// The extract, as `github_schema.txt` holds it.
pub const EXTRACT: &str = include_str!("github_schema.txt");

/// The types the extract holds, in its order: those the reads go through, from the root `Query`, and the types of
/// their fragments.
pub const EXTRACT_TYPES: &[&str] = &[
    "Query",
    "Repository",
    "RepositoryOwner",
    "User",
    "Organization",
    "Node",
    "IssueConnection",
    "Issue",
    "PageInfo",
    "LabelConnection",
    "Label",
    "IssueCommentConnection",
    "IssueComment",
    "ProjectV2Connection",
    "ProjectV2",
    "ProjectV2ItemConnection",
    "ProjectV2Item",
    "ProjectV2ItemContent",
    "ProjectV2ItemFieldValueConnection",
    "ProjectV2ItemFieldValue",
    "ProjectV2ItemFieldSingleSelectValue",
    "ProjectV2FieldConfigurationConnection",
    "ProjectV2FieldConfiguration",
    "ProjectV2FieldCommon",
    "ProjectV2Field",
    "ProjectV2SingleSelectField",
    "ProjectV2SingleSelectFieldOption",
    "IssueTimelineItemsConnection",
    "IssueTimelineItems",
    "ProjectV2ItemStatusChangedEvent",
];

/// The read of the schema the extract is taken from: every type with its kind and its fields, each field with the
/// names of its arguments and its type, unwrapped from lists and non-null.
pub const INTROSPECTION: &str = "query{__schema{types{name kind fields{name args{name} type{kind name ofType{kind name ofType{kind name ofType{kind name}}}}}}}}";

const HEADER: &str = "\
# The types of GitHub's public GraphQL schema that the reads of the product and of the prototype go through, for the
# fake gh (src/schema.rs). A block to a type, `=<name> <kind>`, then a line to a field: its name, the type it names
# (lists and non-null left out), `*` when it is a connection (a type named ...Connection with a `first` argument),
# `+` when that type is not a scalar or an enum, and the names of the field's arguments.
# Taken by introspection; to take it again, with gh signed in:
#   cargo test -p regia-conformance --test fake_gh -- --ignored the_schema_extract_is_github_s
";

/// A field of a type of the extract.
#[derive(Debug)]
pub struct Field {
    /// The type the field names, lists and non-null left out.
    pub type_name: String,
    /// A connection: GitHub refuses it without `first` or `last`.
    pub connection: bool,
    /// The type is a scalar or an enum, so nothing is selected in it.
    pub leaf: bool,
    pub arguments: Vec<String>,
}

/// A type of the extract: its kind (`OBJECT`, `INTERFACE`, `UNION`) and its fields; a union has none.
#[derive(Debug)]
pub struct Type {
    pub kind: String,
    pub fields: HashMap<String, Field>,
}

/// The types of the extract, by name, read once.
pub fn types() -> &'static HashMap<String, Type> {
    static TYPES: OnceLock<HashMap<String, Type>> = OnceLock::new();
    TYPES.get_or_init(|| parse(EXTRACT))
}

fn parse(text: &str) -> HashMap<String, Type> {
    let mut types: HashMap<String, Type> = HashMap::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut words = line.split(' ');
        let first = words.next().unwrap_or_default();
        if let Some(name) = first.strip_prefix('=') {
            let kind = words.next().unwrap_or_default().to_owned();
            types.insert(
                name.to_owned(),
                Type {
                    kind,
                    fields: HashMap::new(),
                },
            );
            current = Some(name.to_owned());
            continue;
        }
        let (Some(owner), Some(marked)) = (current.as_ref(), words.next()) else {
            continue;
        };
        let type_name = marked.trim_end_matches(['*', '+']);
        let field = Field {
            type_name: type_name.to_owned(),
            connection: marked.contains('*'),
            leaf: !marked.contains('+'),
            arguments: words.map(str::to_owned).collect(),
        };
        if let Some(owner) = types.get_mut(owner) {
            owner.fields.insert(first.to_owned(), field);
        }
    }
    types
}

/// The extract of [`EXTRACT_TYPES`], header included, from the answer of [`INTROSPECTION`]: what
/// `github_schema.txt` holds when the schema has not changed.
pub fn extract(answer: &Value) -> Result<String, String> {
    let all = answer
        .pointer("/data/__schema/types")
        .and_then(Value::as_array)
        .ok_or("the answer holds no types")?;
    let mut out = HEADER.to_owned();
    for name in EXTRACT_TYPES {
        let found = all
            .iter()
            .find(|candidate| candidate["name"] == *name)
            .ok_or_else(|| format!("the schema has no type {name}"))?;
        out.push_str(&format!(
            "={name} {}\n",
            found["kind"].as_str().unwrap_or_default()
        ));
        let mut fields: Vec<&Value> = found["fields"]
            .as_array()
            .map(|fields| fields.iter().collect())
            .unwrap_or_default();
        fields.sort_by_key(|field| field["name"].as_str().unwrap_or_default().to_owned());
        for field in fields {
            let mut named = &field["type"];
            while named["ofType"].is_object() {
                named = &named["ofType"];
            }
            let type_name = named["name"].as_str().unwrap_or_default();
            let mut arguments: Vec<&str> = field["args"]
                .as_array()
                .map(|args| args.iter().filter_map(|arg| arg["name"].as_str()).collect())
                .unwrap_or_default();
            arguments.sort_unstable();
            let connection = type_name.ends_with("Connection") && arguments.contains(&"first");
            let leaf = matches!(named["kind"].as_str(), Some("SCALAR" | "ENUM"));
            let mut line = format!(
                "{} {type_name}{}{}",
                field["name"].as_str().unwrap_or_default(),
                if connection { "*" } else { "" },
                if leaf { "" } else { "+" }
            );
            for argument in arguments {
                line.push(' ');
                line.push_str(argument);
            }
            out.push_str(&line);
            out.push('\n');
        }
    }
    Ok(out)
}
