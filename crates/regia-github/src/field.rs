//! The Project's field that mirrors the project label (ADR 0021 of the dossier), as the prototype reads and writes it:
//! the Project's fields, read as a list, since a field asked by its name that is not there makes `gh` fail; the field
//! created with its first option, or its options written again, all of them, those it has with their ids; the items of
//! the Project with the field's value, page after page. A field is written with a mutation whose values are in the
//! query, as literals, and answers with its id and its options; the value of an item is the status's mutation
//! ([`GhTracker::field_option`]). Each text is the prototype's, its variables' names included, but the alias of the
//! value, which is English here; the field's name is the vocabulary's.

use regia_core::init::{FieldNode, OptionInput};
use regia_core::{ProjectItem, TrackerError};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::init::{FieldWire, FieldsWire, literal, options_literal};
use crate::write::parse;
use crate::{GhTracker, PageInfo};

/// The Project's fields, the first fifty, each with its kind, its id and its name, and a single select's options.
const FIELDS_QUERY: &str = "query($p:ID!){node(id:$p){... on ProjectV2{fields(first:50){nodes{__typename
  ... on ProjectV2FieldCommon{id name} ... on ProjectV2SingleSelectField{options{id name color description}}}}}}}";

/// What a write of the field answers with: its id and its options.
const FIELD_ANSWER: &str =
    "projectV2Field{... on ProjectV2SingleSelectField{id options{id name color description}}}";

/// The Project's items, a hundred a page, each with its issue's number and labels and the value of the field named
/// `{FIELD}`, a GraphQL string.
const ITEMS_QUERY: &str = r#"query($p:ID!,$after:String){node(id:$p){... on ProjectV2{items(first:100,after:$after){
  pageInfo{hasNextPage endCursor}
  nodes{id content{__typename ... on Issue{number labels(first:30){nodes{name}}}}
    projectValue:fieldValueByName(name:{FIELD}){... on ProjectV2ItemFieldSingleSelectValue{name}}}}}}}"#;

/// The kind of an item's content that is an issue.
const ISSUE: &str = "Issue";

impl GhTracker {
    pub(crate) fn fields_of_project(&self) -> Result<Vec<FieldNode>, TrackerError> {
        let data = self.request(FIELDS_QUERY, self.project_variables(None))?;
        let fields: FieldsWire = parse(&data["node"]["fields"])?;
        Ok(fields
            .nodes
            .into_iter()
            .flatten()
            .map(FieldWire::into_node)
            .collect())
    }

    pub(crate) fn field_create(
        &self,
        name: &str,
        options: &[OptionInput],
    ) -> Result<FieldNode, TrackerError> {
        let data = self.request(&create_text(&self.project_id, name, options), Map::new())?;
        field_of(&data["createProjectV2Field"]["projectV2Field"])
    }

    pub(crate) fn field_update(
        &self,
        field: &str,
        options: &[OptionInput],
    ) -> Result<FieldNode, TrackerError> {
        let data = self.request(&update_text(field, options), Map::new())?;
        field_of(&data["updateProjectV2Field"]["projectV2Field"])
    }

    /// The items that are issues, as the tracker pages them: a page asks for the next with its cursor, the first with
    /// none.
    pub(crate) fn items_of_project(&self, field: &str) -> Result<Vec<ProjectItem>, TrackerError> {
        let query = ITEMS_QUERY.replace("{FIELD}", &literal(field));
        let mut out = Vec::new();
        let mut after: Option<String> = None;
        loop {
            let data = self.request(&query, self.project_variables(after.as_deref()))?;
            let page: ItemsPage = parse(&data["node"]["items"])?;
            for node in page.nodes {
                let Some(content) = node.content.filter(|content| content.kind == ISSUE) else {
                    continue;
                };
                let (Some(number), Some(labels)) = (content.number, content.labels) else {
                    return Err(TrackerError::BadResponse(format!(
                        "the issue of item {} has no number or labels",
                        node.id
                    )));
                };
                out.push(ProjectItem {
                    id: node.id,
                    number,
                    labels: labels.nodes.into_iter().map(|label| label.name).collect(),
                    value: node.project_value.and_then(|value| value.name),
                });
            }
            if !page.page_info.has_next_page {
                return Ok(out);
            }
            after = page.page_info.end_cursor;
        }
    }

    /// The Project's node, and the cursor of the page when there is one, as the prototype passes them.
    fn project_variables(&self, after: Option<&str>) -> Map<String, Value> {
        let mut variables = Map::new();
        variables.insert("p".to_owned(), json!(self.project_id));
        if let Some(after) = after.filter(|after| !after.is_empty()) {
            variables.insert("after".to_owned(), json!(after));
        }
        variables
    }
}

/// The creation of the single-select field `name` of the Project `project`, with its options.
fn create_text(project: &str, name: &str, options: &[OptionInput]) -> String {
    format!(
        "mutation{{createProjectV2Field(input:{{projectId:{},dataType:SINGLE_SELECT,name:{},singleSelectOptions:[{}]}}){{{FIELD_ANSWER}}}}}",
        literal(project),
        literal(name),
        options_literal(options)
    )
}

/// The options of the field `field`, all of them.
fn update_text(field: &str, options: &[OptionInput]) -> String {
    format!(
        "mutation{{updateProjectV2Field(input:{{fieldId:{},singleSelectOptions:[{}]}}){{{FIELD_ANSWER}}}}}",
        literal(field),
        options_literal(options)
    )
}

/// The field a write answered with; an answer with no field does not read.
fn field_of(value: &Value) -> Result<FieldNode, TrackerError> {
    parse::<FieldWire>(value).map(FieldWire::into_node)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItemsPage {
    page_info: PageInfo,
    nodes: Vec<ItemNode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItemNode {
    id: String,
    #[serde(default)]
    content: Option<ContentWire>,
    #[serde(default)]
    project_value: Option<ValueWire>,
}

#[derive(Deserialize)]
struct ContentWire {
    #[serde(rename = "__typename", default)]
    kind: String,
    #[serde(default)]
    number: Option<u64>,
    #[serde(default)]
    labels: Option<LabelsWire>,
}

#[derive(Deserialize)]
struct LabelsWire {
    nodes: Vec<LabelWire>,
}

#[derive(Deserialize)]
struct LabelWire {
    name: String,
}

#[derive(Deserialize)]
struct ValueWire {
    #[serde(default)]
    name: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn option(id: Option<&str>, name: &str, color: &str) -> OptionInput {
        OptionInput {
            id: id.map(str::to_owned),
            name: name.to_owned(),
            color: color.to_owned(),
            description: String::new(),
        }
    }

    /// The mutations of the field are the prototype's, byte for byte: the values in the query, as JSON strings, and
    /// the options it had with their ids. The texts below are those its code builds for the same values.
    #[test]
    fn the_mutations_of_the_field_are_the_prototype_s() {
        assert_eq!(
            create_text("PROJECT_X", "Name", &[option(None, "gamma", "BLUE")]),
            r#"mutation{createProjectV2Field(input:{projectId:"PROJECT_X",dataType:SINGLE_SELECT,name:"Name",singleSelectOptions:[{name:"gamma",color:BLUE,description:""}]}){projectV2Field{... on ProjectV2SingleSelectField{id options{id name color description}}}}}"#
        );
        let options = [
            option(Some("opt-1"), "al\"pha", "BLUE"),
            option(None, "città", "GREEN"),
        ];
        assert_eq!(
            update_text("FIELD_X", &options),
            r#"mutation{updateProjectV2Field(input:{fieldId:"FIELD_X",singleSelectOptions:[{id:"opt-1",name:"al\"pha",color:BLUE,description:""},{name:"città",color:GREEN,description:""}]}){projectV2Field{... on ProjectV2SingleSelectField{id options{id name color description}}}}}"#
        );
    }

    /// The reads: the fields as a list, the first fifty; the items a hundred a page, each issue's first thirty labels,
    /// and the field's value by its name.
    #[test]
    fn the_reads_are_the_prototype_s() {
        assert!(FIELDS_QUERY.contains("fields(first:50)"));
        let items = ITEMS_QUERY.replace("{FIELD}", &literal("Name"));
        assert!(items.contains(r#"fieldValueByName(name:"Name")"#));
        assert!(items.contains("items(first:100,after:$after)"));
        assert!(items.contains("labels(first:30)"));
    }

    /// An item's content that is not an issue is skipped; a value of another kind is none.
    #[test]
    fn an_item_that_is_not_an_issue_is_none_of_the_items() {
        let page: ItemsPage = parse(&json!({
            "pageInfo": {"hasNextPage": false, "endCursor": null},
            "nodes": [
                {"id": "A", "content": {"__typename": "PullRequest"}, "projectValue": null},
                {"id": "B", "content": null},
                {"id": "C", "content": {"__typename": "Issue", "number": 3, "labels": {"nodes": [{"name": "x"}]}},
                 "projectValue": {}},
            ]
        }))
        .unwrap();
        let kinds: Vec<Option<String>> = page
            .nodes
            .iter()
            .map(|node| node.content.as_ref().map(|content| content.kind.clone()))
            .collect();
        assert_eq!(
            kinds,
            [Some("PullRequest".to_owned()), None, Some(ISSUE.to_owned())]
        );
        assert!(
            page.nodes[2]
                .project_value
                .as_ref()
                .is_some_and(|value| value.name.is_none())
        );
    }
}
