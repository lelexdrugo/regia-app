//! Domain model and rules of the product. Dependencies point inwards: adapters (GitHub, git, agent
//! services) implement the ports defined here, and this crate never starts a process or opens a
//! socket. See `docs/adr/0001-product-architecture.md`.

pub mod brief;
pub mod checks;
pub mod comment;
pub mod daily;
pub mod deadline;
pub mod decision;
pub mod due;
pub mod graph;
pub mod init;
pub mod link;
pub mod markdown;
pub mod memo;
pub mod model;
pub mod moviola;
pub mod pack;
pub mod plan;
pub mod policy;
pub mod product;
pub mod project;
pub mod project_field;
pub mod pystr;
pub mod reads;
pub mod reference;
pub mod registry;
pub mod sub_issues;
pub mod text;
pub mod time;
pub mod tracker;
pub mod v1;

pub use brief::{
    Brief, BriefOptions, BriefTask, ControllerWarnings, DossierProblem, DossierWarning,
    GraphWarnings, HeldChat, OutsideTracker, OutsideTrackerProject, Standup, StandupOutcome,
    UNSET_STATUS, build_brief,
};
pub use checks::{CheckId, Finding, Thresholds};
pub use comment::{
    Comment, InstantError, SignatureRole, comment_id, comments, marker_role, parse_instant, sign,
    signature_role, summary_line, without_signature,
};
pub use deadline::{Deadline, FallbackReason, JobState, Verdict};
pub use decision::{
    Answer, ApplyError, Plan, Refusal, Written, answer_body, apply, spec_hash, waiting_on,
};
pub use due::{DueMark, IgnoredDue, parse_date};
pub use graph::{GraphOrder, Metrics, graph_order};
pub use link::{LinkRefusal, LinkTarget, check_link};
pub use markdown::{Block, Document, Inline, TextPart, parse_document, split_links};
pub use memo::{
    Memo, MemoError, MemoFields, MemoOption, Question, is_irreversible, last_memo, read_memo,
};
pub use model::{CloseReason, DueDate, IssueState, Maturity, Status, Task};
pub use plan::{
    Issues, Note, PlanGraph, PlanNode, PlanOutput, Quoted, Scope, TreeLine, TreeTask, plan_graph,
};
pub use policy::{
    Lever, LeverValue, Local, LocalStatus, Origin, Policy, PolicyError, Room, Values,
};
pub use project::{
    LeverError, NotRealigned, ObjectiveWords, ProductsLine, ProjectLever, Realigned, ScaffoldFile,
    ScaffoldValues, default_playbook, locations_list, no_locations_word, no_products_word,
    objective_body, products_list, realign_products, registry_key_count, repo_argument,
    scaffold_agents, scaffold_claude, scaffold_files, scaffold_folder, scaffold_folders,
    scaffold_root_files,
};
pub use project_field::{
    ConfigFile, DEFAULT_PAUSE, FieldError, FieldIds, FillReport, Mirror, rewrite_config,
};
pub use reads::{BodyEdit, ListOptions, ListedTask, ShownTask, task_list};
pub use reference::{NotAPathForm, Reference, ReferenceKind, Unresolved, data_root, resolve};
pub use registry::{
    EntryError, Registry, full_repo, project_entry, registry_key, registry_marker, registry_with,
};
pub use sub_issues::{
    ParentFull, ParentRoom, SUB_ISSUE_CAP, SUB_ISSUE_WARNING, archive_children_command,
};
pub use text::{Normalized, normalize, normalize_document, normalize_title};
pub use tracker::{
    ClosedIssue, IssueRef, ProjectItem, RawComment, RawIssue, RecentComments, StatusHistory,
    Tracker, TrackerError, TrackerLabels, add_children_from_parents, created_issue_number,
};
pub use v1::{
    ANCHOR_FILE, BaseLabel, TrackerAnchor, TrackerBinding, TrackerConfigV1, TrackerNames, V1Error,
    anchor_file, base_labels, config_file, label_names_of, local_config_file, project_field_keys,
    project_field_name, project_label_prefix, project_of_labels, status_option_names,
};
