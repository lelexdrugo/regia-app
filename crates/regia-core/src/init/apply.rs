//! `init apply` (F010 of the dossier's inventory), as the prototype applies its plan (`cmd_applica` of
//! `tools/inizializza.py`): the plan, with the scope that writes; nothing written while an item that only the user can
//! settle is open; else the writes the plan calls for, in the prototype's order (the repo, private; the labels; the
//! Project, linked to the repo at its creation; its status field; its project field), stopping at the first that
//! fails; then the plan again, from the tracker as the writes left it. A dry run makes none of the writes: it lists
//! them, each answered with the placeholders the CLI words, as the prototype answers them.
//!
//! The writes are data, [`InitWrite`], and go through the port [`InitWrites`]: the adapter turns each into its call to
//! `gh`. Each write is one the plan asked for, so a second run on the tracker the first one left makes none.
//!
//! A missing label is created in the language of the base labels the tracker has, with the format's color: with its v1
//! name and description, the prototype's byte for byte, when one is there by its v1 name; with its English words when
//! one is there by its id alone; when there is none, in the user's language, as `setup` creates it ([`LabelWords`]).
//! The plan finds a label by its v1 name or by its canonical id, and its item keeps the v1 name.
//!
//! The skills (#224): when the command installs them (`apply` for this machine), each is rendered before the first
//! write, and one that cannot be rendered blocks every write. After the tracker's writes, if none failed, each skill is
//! installed in the agents' folders of the home, both copies checked before either is written: a copy the installer
//! did not write as it is stays, with the whole skill, unless the command replaces it. Then the plan is read again; when
//! the tracker got no write, only the items of the skills are, so `gh` is not asked twice.

use std::collections::{BTreeMap, BTreeSet};

use super::skill::{self, CopyChange, SkillCheck};
use super::{
    Action, ApplyFormat, Detail, FieldNode, FieldOption, GhSaid, InitError, InitReads, Item,
    LabelsLanguage, Outcome, Plan, PlanOptions, Scope, label_item, plan, vocabulary,
};
use crate::v1::{base_labels, project_field_name, status_option_names};

/// GitHub's type of a single-select field, as a read names it: the field a dry run gives the Project it would create.
const SINGLE_SELECT: &str = "ProjectV2SingleSelectField";

/// An option of a single-select field, as a write sends it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionInput {
    /// The id of the option it keeps; none for a new option.
    pub id: Option<String>,
    pub name: String,
    /// One of the colors GitHub allows an option.
    pub color: String,
    pub description: String,
}

/// A write of `apply` to the tracker, with every value it sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitWrite {
    /// A private repo named `name`: the user's own, or the organization `owner`'s when `organization`.
    CreateRepo {
        owner: String,
        organization: bool,
        name: String,
    },
    /// A label of the repo `owner/repo`.
    CreateLabel {
        owner: String,
        repo: String,
        name: String,
        color: String,
        description: String,
    },
    /// A Project of the owner whose node is `owner_id`, linked to the repo whose node is `repo_id`.
    CreateProject {
        owner_id: String,
        title: String,
        repo_id: String,
    },
    /// A single-select field of the Project `project_id`, with its options.
    CreateField {
        project_id: String,
        name: String,
        options: Vec<OptionInput>,
    },
    /// The options of the single-select field `field_id`, all of them: GitHub keeps only those it is sent.
    UpdateField {
        field_id: String,
        options: Vec<OptionInput>,
    },
}

/// A Project `apply` created, as GitHub answered it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedProject {
    pub id: String,
    /// Its status field as GitHub created it, with its options; `None` when it has none.
    pub status_field: Option<FieldNode>,
}

/// What a write answered that the writes after it need.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteAnswer {
    Done,
    /// The repo created: its node, and its owner's.
    Repo {
        node_id: Option<String>,
        owner_node_id: Option<String>,
    },
    /// The Project created; `None` when the answer holds none.
    Project(Option<CreatedProject>),
}

/// The writes of `apply` to GitHub, through the user's `gh`. Each is logged among the calls first, as a read is.
pub trait InitWrites {
    /// Makes `write`. GitHub's refusal, or a `gh` that failed, is [`InitError::Gh`] with what it said.
    fn write(&mut self, write: &InitWrite) -> Result<WriteAnswer, InitError>;
}

/// What a dry run answers its writes with, in the user's words: the ids a write would give.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placeholders {
    pub repo_id: String,
    pub owner_id: String,
    pub project_id: String,
    pub status_field_id: String,
    /// The id of each option of [`new_project_statuses`], in that order.
    pub option_ids: Vec<String>,
}

/// The words a missing base label is created with when the tracker has none by its v1 name, each by the label's id,
/// a name and a description as the catalog gives them (`labels.ftl`): the English ones, for a tracker whose base labels
/// are there by their ids; the user's language's, for a tracker that has none yet, as `setup` writes them. An id
/// missing from a map is created with its v1 words.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LabelWords {
    pub english: BTreeMap<String, (String, String)>,
    pub user: BTreeMap<String, (String, String)>,
}

/// Why the writes stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteFailure {
    /// `gh` failed on the write, or GitHub refused it: what it said.
    Gh(GhSaid),
    /// `gh` could not run, or did not finish.
    Unavailable(String),
    /// The answer to the write does not read.
    Unreadable(String),
    /// The node of the repo `repo` or of its owner is not known: a Project cannot be linked to the repo.
    NoNodeId { repo: String },
    /// The creation of the Project answered no Project.
    NoProject,
    /// The status field is of another kind than a single select.
    StatusFieldKind { kind: String },
    /// A file of a skill's copy could not be written or removed.
    Skill { destination: String, error: String },
}

/// What the installation did with a skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallOutcome {
    Written,
    WouldWrite,
    /// Both copies were the render already.
    Same,
    /// A copy the installer did not write as it is stands in the way: nothing was written.
    Different,
}

/// A skill's installation: its item, what happened, and what changes in each copy, made, or that a dry run or the
/// option to replace would make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillInstall {
    pub item: String,
    pub outcome: InstallOutcome,
    pub copies: Vec<CopyChange>,
}

impl From<InitError> for WriteFailure {
    fn from(error: InitError) -> Self {
        match error {
            InitError::Gh { said, .. } => WriteFailure::Gh(said),
            InitError::Unavailable(cause) => WriteFailure::Unavailable(cause),
            InitError::Unreadable(cause) => WriteFailure::Unreadable(cause),
        }
    }
}

/// How `apply` ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applying {
    /// The items that only the user can settle: nothing was written.
    Blocked(Vec<Item>),
    /// A write failed, the last of the writes: the plan was computed again.
    Failed(WriteFailure),
    /// Every write was made, or none was needed, or in a dry run every write was listed. When writes were made the plan
    /// was computed again.
    Done,
}

/// What `apply` did.
#[derive(Debug, Clone)]
pub struct Applied {
    /// The plan the items come from: the first, or the one computed again after the writes.
    pub plan: Plan,
    /// The writes made, the failed one last, or those a dry run would make; each with its item, in order.
    pub writes: Vec<(String, InitWrite)>,
    /// The skills' installations, when the command installs them and the tracker's writes went through.
    pub skills: Vec<SkillInstall>,
    pub outcome: Applying,
}

/// The options GitHub gives the status field of a new Project, in its order.
#[must_use]
pub fn new_project_statuses() -> Vec<String> {
    vocabulary().apply.new_project_statuses
}

/// `apply`: the plan with the scope that writes (`options.writes` does not matter), then its writes, a missing label
/// with `options.label_words` when the tracker has no base label by its v1 name, then the skills' installation when
/// `options.installs`. An error is a plan that cannot be computed, the first or the one after the writes.
pub fn apply<P: InitReads + InitWrites>(
    options: &PlanOptions,
    dry_run: bool,
    placeholders: &Placeholders,
    port: &mut P,
) -> Result<Applied, InitError> {
    let options = PlanOptions {
        writes: true,
        ..options.clone()
    };
    let first = plan(&options, port)?;
    let blockers: Vec<Item> = first
        .items
        .iter()
        .filter(|item| blocks(item, options.installs))
        .cloned()
        .collect();
    if !blockers.is_empty() {
        return Ok(Applied {
            plan: first,
            writes: Vec::new(),
            skills: Vec::new(),
            outcome: Applying::Blocked(blockers),
        });
    }
    let mut writing = Writing {
        dry_run,
        placeholders,
        words: &options.label_words,
        format: vocabulary().apply,
        writes: Vec::new(),
    };
    let made = writing.all(&first, port);
    let writes = writing.writes;
    // After the tracker's writes, before the plan is read again, so the plan after it says what is still to install.
    let mut skills = Vec::new();
    let made = match made {
        Ok(()) if options.installs => install(&first.found.skills, &options, dry_run, &mut skills),
        made => made,
    };
    let installed = skills
        .iter()
        .any(|skill| skill.outcome == InstallOutcome::Written);
    let (plan, outcome) = match made {
        Ok(()) if dry_run => (first, Applying::Done),
        Ok(()) if writes.is_empty() && installed => {
            (first.with_skills_again(&options)?, Applying::Done)
        }
        Ok(()) if writes.is_empty() => (first, Applying::Done),
        Ok(()) => (plan(&options, port)?, Applying::Done),
        Err(failure) => (plan(&options, port)?, Applying::Failed(failure)),
    };
    Ok(Applied {
        plan,
        writes,
        skills,
        outcome,
    })
}

/// Each skill installed, or what a dry run would write, in the plan's order; the first copy that fails stops them.
fn install(
    checks: &[SkillCheck],
    options: &PlanOptions,
    dry_run: bool,
    out: &mut Vec<SkillInstall>,
) -> Result<(), WriteFailure> {
    let prefix = vocabulary().items.skill_prefix;
    for check in checks {
        let item = format!("{prefix}{}", check.name);
        if check.rendered.is_err() {
            continue;
        }
        if check.refused(options.overwrite_skills) {
            out.push(SkillInstall {
                item,
                outcome: InstallOutcome::Different,
                copies: check.changes(true),
            });
            continue;
        }
        let copies = check.changes(options.overwrite_skills);
        let outcome = if copies
            .iter()
            .all(|copy| copy.write.is_empty() && copy.remove.is_empty())
        {
            InstallOutcome::Same
        } else if dry_run {
            InstallOutcome::WouldWrite
        } else {
            for change in &copies {
                skill::install_copy(check, change).map_err(|error| WriteFailure::Skill {
                    destination: change.destination.display().to_string(),
                    error: error.to_string(),
                })?;
            }
            InstallOutcome::Written
        };
        out.push(SkillInstall {
            item,
            outcome,
            copies,
        });
    }
    Ok(())
}

/// An item that a write cannot settle: of the environment or of the tracker, the user must (a public repo, a scope
/// missing, two Projects of one title…); when the command installs the skills, a skill it cannot render, or no home.
fn blocks(item: &Item, installs: bool) -> bool {
    let tracker = matches!(item.scope, Scope::Environment | Scope::Tracker)
        && item.outcome != Outcome::Present
        && item.action == Action::Manual;
    let skill = installs
        && matches!(
            item.detail,
            Detail::SkillUnrenderable { .. } | Detail::NoHome
        );
    tracker || skill
}

/// The writes of one run, made or listed.
struct Writing<'a> {
    dry_run: bool,
    placeholders: &'a Placeholders,
    words: &'a LabelWords,
    format: ApplyFormat,
    writes: Vec<(String, InitWrite)>,
}

impl Writing<'_> {
    /// The writes `plan` calls for, in the prototype's order; the first that fails stops them.
    fn all(&mut self, plan: &Plan, port: &mut dyn InitWrites) -> Result<(), WriteFailure> {
        let names = vocabulary().items;
        let action = |name: &str| {
            plan.items
                .iter()
                .find(|item| item.name == name)
                .map(|item| item.action)
        };
        let found = &plan.found;
        let (owner, repo) = (plan.owner(), plan.repo.clone());
        let mut repo_id = found.repo_node_id.clone();
        let mut owner_id = found.owner_node_id.clone();
        if action(&names.repo) == Some(Action::Create) {
            // The login against the owner the plan names (threat model T22): a repo of another owner than the user is
            // an organization's. GitHub's names are the same in any case.
            let organization = found
                .login
                .as_deref()
                .is_some_and(|login| !login.eq_ignore_ascii_case(&owner));
            let write = InitWrite::CreateRepo {
                owner: owner.clone(),
                organization,
                name: repo.clone(),
            };
            (repo_id, owner_id) = match self.write(port, &names.repo, write)? {
                WriteAnswer::Repo {
                    node_id,
                    owner_node_id,
                } => (node_id, owner_node_id),
                _ => (None, None),
            };
        }
        for label in base_labels() {
            let item = label_item(&names, &label);
            if action(&item) == Some(Action::Create) {
                let words = match found.labels_language {
                    LabelsLanguage::Prototype => None,
                    LabelsLanguage::English => self.words.english.get(&label.id),
                    LabelsLanguage::None => self.words.user.get(&label.id),
                };
                let (name, description) = words.cloned().unwrap_or((label.name, label.description));
                let write = InitWrite::CreateLabel {
                    owner: owner.clone(),
                    repo: repo.clone(),
                    name,
                    color: label.color,
                    description,
                };
                self.write(port, &item, write)?;
            }
        }
        let mut project_id = found.project.as_ref().map(|(_, id, _)| id.clone());
        let mut status_field = found.status_field.clone();
        if action(&names.project) == Some(Action::Create) {
            let known = |id: Option<String>| id.filter(|id| !id.is_empty());
            let Some((owner_id, repo_id)) = known(owner_id).zip(known(repo_id)) else {
                return Err(WriteFailure::NoNodeId {
                    repo: format!("{owner}/{repo}"),
                });
            };
            let write = InitWrite::CreateProject {
                owner_id,
                title: plan.project_title.clone(),
                repo_id,
            };
            let WriteAnswer::Project(Some(created)) = self.write(port, &names.project, write)?
            else {
                return Err(WriteFailure::NoProject);
            };
            project_id = Some(created.id);
            status_field = created.status_field;
        }
        if matches!(action(&names.status), Some(Action::Create | Action::Update)) {
            self.status(
                port,
                &names.status,
                project_id.as_deref(),
                status_field.as_ref(),
            )?;
        }
        if action(&names.project_field) == Some(Action::Create) {
            let options = found
                .project_seeds
                .iter()
                .zip(self.format.project_colors.iter().cycle())
                .map(|(name, color)| OptionInput {
                    id: None,
                    name: name.clone(),
                    color: color.clone(),
                    description: String::new(),
                })
                .collect();
            let write = InitWrite::CreateField {
                project_id: project_id.ok_or(WriteFailure::NoProject)?,
                name: project_field_name(),
                options,
            };
            self.write(port, &names.project_field, write)?;
        }
        Ok(())
    }

    /// The status field with an option for each status: created when the Project has none, else its options written
    /// again, all of them, when some status has none. Nothing when each has one.
    fn status(
        &mut self,
        port: &mut dyn InitWrites,
        item: &str,
        project_id: Option<&str>,
        field: Option<&FieldNode>,
    ) -> Result<(), WriteFailure> {
        let Some(field) = field.filter(|field| field.kind.is_some()) else {
            let write = InitWrite::CreateField {
                project_id: project_id.ok_or(WriteFailure::NoProject)?.to_owned(),
                name: self.format.status_field.clone(),
                options: self.status_options(&[]),
            };
            return self.write(port, item, write).map(drop);
        };
        let Some(options) = &field.options else {
            return Err(WriteFailure::StatusFieldKind {
                kind: field.kind.clone().unwrap_or_default(),
            });
        };
        let wanted = status_option_names();
        if wanted
            .iter()
            .all(|name| options.iter().any(|option| option.name == *name))
        {
            return Ok(());
        }
        let write = InitWrite::UpdateField {
            field_id: field.id.clone().unwrap_or_default(),
            options: self.status_options(options),
        };
        self.write(port, item, write).map(drop)
    }

    /// Every option of the status field, as `opzioni_status` of the prototype gives them (a rule of its own: GitHub's
    /// documentation gives none). A status that has its option keeps it, with its id, color and description. One that
    /// has none takes the place of the option at its position when that option is no status's, as the three of a new
    /// Project, or one renamed: it keeps its id, and takes the status's name and color. Else it is a new option. The
    /// options no status took go last, as they were: an option beyond the statuses is not touched.
    fn status_options(&self, existing: &[FieldOption]) -> Vec<OptionInput> {
        let wanted = status_option_names();
        // By name as a dict built from them would hold them: the last option of each name.
        let last_named = |name: &str| existing.iter().rposition(|option| option.name == name);
        let mut taken: BTreeSet<usize> =
            wanted.iter().filter_map(|name| last_named(name)).collect();
        let mut out = Vec::new();
        for (at, name) in wanted.iter().enumerate() {
            if let Some(kept) = last_named(name) {
                out.push(self.kept(&existing[kept], name));
                continue;
            }
            let color = self
                .format
                .status_colors
                .get(at)
                .unwrap_or(&self.format.other_color)
                .clone();
            let renamed = existing
                .get(at)
                .filter(|option| !wanted.contains(&option.name) && !taken.contains(&at));
            if renamed.is_some() {
                taken.insert(at);
            }
            out.push(OptionInput {
                id: renamed.map(|option| option.id.clone()),
                name: name.clone(),
                color,
                description: String::new(),
            });
        }
        out.extend(
            existing
                .iter()
                .enumerate()
                .filter(|(at, _)| !taken.contains(at))
                .map(|(_, option)| self.kept(option, &option.name)),
        );
        out
    }

    /// `option` written again as it is, named `name`: a color GitHub does not allow, or none, is the other color.
    fn kept(&self, option: &FieldOption, name: &str) -> OptionInput {
        let color = option
            .color
            .as_ref()
            .filter(|color| self.format.option_colors.contains(*color))
            .unwrap_or(&self.format.other_color);
        OptionInput {
            id: Some(option.id.clone()).filter(|id| !id.is_empty()),
            name: name.to_owned(),
            color: color.clone(),
            description: option.description.clone().unwrap_or_default(),
        }
    }

    /// Makes `write` for `item`, or in a dry run answers it with the placeholders; either way it is listed first.
    fn write(
        &mut self,
        port: &mut dyn InitWrites,
        item: &str,
        write: InitWrite,
    ) -> Result<WriteAnswer, WriteFailure> {
        self.writes.push((item.to_owned(), write.clone()));
        if self.dry_run {
            return Ok(self.placeholder(&write));
        }
        port.write(&write).map_err(WriteFailure::from)
    }

    /// What a dry run takes a write to answer: the repo's node and its owner's, a Project with the status field GitHub
    /// gives a new one.
    fn placeholder(&self, write: &InitWrite) -> WriteAnswer {
        let words = self.placeholders;
        match write {
            InitWrite::CreateRepo { .. } => WriteAnswer::Repo {
                node_id: Some(words.repo_id.clone()),
                owner_node_id: Some(words.owner_id.clone()),
            },
            InitWrite::CreateProject { .. } => {
                let options = new_project_statuses()
                    .into_iter()
                    .zip(&words.option_ids)
                    .map(|(name, id)| FieldOption {
                        id: id.clone(),
                        name,
                        color: Some(self.format.other_color.clone()),
                        description: Some(String::new()),
                    })
                    .collect();
                WriteAnswer::Project(Some(CreatedProject {
                    id: words.project_id.clone(),
                    status_field: Some(FieldNode {
                        kind: Some(SINGLE_SELECT.to_owned()),
                        id: Some(words.status_field_id.clone()),
                        name: Some(self.format.status_field.clone()),
                        options: Some(options),
                    }),
                }))
            }
            _ => WriteAnswer::Done,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::init::{GhUser, ProjectNode, RepoFacts};
    use crate::v1::BaseLabel;

    const LOGIN: &str = "me";

    /// A tracker in memory that the writes change, as the prototype's tests' fake `gh` does: the reads answer what
    /// it holds, each write is applied and logged, and the one `refuse` names is refused.
    struct World {
        scopes: Option<BTreeSet<String>>,
        /// `None`: no repo. `Some(private)`.
        repo: Option<bool>,
        projects: Vec<ProjectNode>,
        labels: BTreeSet<String>,
        /// A write whose description contains this is refused, with `boom`.
        refuse: Option<&'static str>,
        writes: Vec<InitWrite>,
        calls: Vec<String>,
        ids: u32,
    }

    impl World {
        /// Everything there: both scopes, a private repo, the Project with the statuses and the project field, the
        /// five labels by their v1 names.
        fn complete() -> Self {
            let mut world = World {
                scopes: Some(["project", "repo"].map(str::to_owned).into()),
                repo: Some(true),
                projects: Vec::new(),
                labels: base_labels().into_iter().map(|label| label.name).collect(),
                refuse: None,
                writes: Vec::new(),
                calls: Vec::new(),
                ids: 0,
            };
            let statuses = status_option_names()
                .into_iter()
                .enumerate()
                .map(|(at, name)| option(&format!("s{at}"), &name, "GREEN", ""))
                .collect();
            let status = select("S", "Status", statuses);
            let mirror = select(
                "F",
                &project_field_name(),
                vec![option("p0", "alpha", "BLUE", "")],
            );
            world.projects.push(ProjectNode {
                number: 1,
                id: "PVT_x".into(),
                title: "T".into(),
                url: "u".into(),
                status_field: None,
                fields: vec![status, mirror],
            });
            world
        }

        /// Nothing there but the user: no repo, no Project, no label.
        fn empty() -> Self {
            World {
                repo: None,
                projects: Vec::new(),
                labels: BTreeSet::new(),
                ..World::complete()
            }
        }

        fn project(&mut self) -> &mut ProjectNode {
            self.projects.first_mut().expect("a Project")
        }

        /// The Project's status field, by its name, as the plan reads it.
        fn status(&mut self) -> Option<&mut FieldNode> {
            self.project()
                .fields
                .iter_mut()
                .find(|field| field.name.as_deref() == Some("Status"))
        }

        fn status_names(&mut self) -> Vec<String> {
            let field = self.status().expect("a status field");
            let options = field.options.as_ref().expect("options");
            options.iter().map(|option| option.name.clone()).collect()
        }

        fn status_ids(&mut self) -> Vec<String> {
            let field = self.status().expect("a status field");
            let options = field.options.as_ref().expect("options");
            options.iter().map(|option| option.id.clone()).collect()
        }

        fn new_id(&mut self, kind: &str) -> String {
            self.ids += 1;
            format!("{kind}_new{}", self.ids)
        }

        fn options_of(&mut self, inputs: &[OptionInput]) -> Vec<FieldOption> {
            inputs
                .iter()
                .map(|input| FieldOption {
                    id: input.id.clone().unwrap_or_else(|| self.new_id("o")),
                    name: input.name.clone(),
                    color: Some(input.color.clone()),
                    description: Some(input.description.clone()),
                })
                .collect()
        }
    }

    fn option(id: &str, name: &str, color: &str, description: &str) -> FieldOption {
        FieldOption {
            id: id.into(),
            name: name.into(),
            color: Some(color.into()),
            description: Some(description.into()),
        }
    }

    fn select(id: &str, name: &str, options: Vec<FieldOption>) -> FieldNode {
        FieldNode {
            kind: Some(SINGLE_SELECT.into()),
            id: Some(id.into()),
            name: Some(name.into()),
            options: Some(options),
        }
    }

    impl InitReads for World {
        fn user(&mut self) -> Result<GhUser, InitError> {
            self.calls.push("user".into());
            Ok(GhUser {
                login: LOGIN.into(),
                scopes: self.scopes.clone(),
            })
        }
        fn repository(&mut self, owner: &str, repo: &str) -> Result<RepoFacts, InitError> {
            self.calls.push(format!("repo {owner}/{repo}"));
            match self.repo {
                None => Err(InitError::Gh {
                    said: GhSaid::Text("gh: Not Found (HTTP 404)".into()),
                    not_found: true,
                }),
                Some(private) => Ok(RepoFacts {
                    private,
                    node_id: Some("R_x".into()),
                    owner_node_id: Some("U_x".into()),
                }),
            }
        }
        fn projects(&mut self, owner: &str) -> Result<Option<Vec<ProjectNode>>, InitError> {
            self.calls.push(format!("projects {owner}"));
            let nodes = self
                .projects
                .iter()
                .map(|node| ProjectNode {
                    status_field: node
                        .fields
                        .iter()
                        .find(|field| field.name.as_deref() == Some("Status"))
                        .cloned(),
                    ..node.clone()
                })
                .collect();
            Ok(Some(nodes))
        }
        fn label_names(&mut self, owner: &str, repo: &str) -> Result<BTreeSet<String>, InitError> {
            self.calls.push(format!("labels {owner}/{repo}"));
            Ok(self.labels.clone())
        }
        fn calls(&self) -> Vec<String> {
            self.calls.clone()
        }
    }

    impl InitWrites for World {
        fn write(&mut self, write: &InitWrite) -> Result<WriteAnswer, InitError> {
            self.calls.push(format!("write {write:?}"));
            self.writes.push(write.clone());
            if self
                .refuse
                .is_some_and(|needle| format!("{write:?}").contains(needle))
            {
                return Err(InitError::Gh {
                    said: GhSaid::Text("boom".into()),
                    not_found: false,
                });
            }
            match write {
                InitWrite::CreateRepo { .. } => {
                    self.repo = Some(true);
                    Ok(WriteAnswer::Repo {
                        node_id: Some("R_x".into()),
                        owner_node_id: Some("U_x".into()),
                    })
                }
                InitWrite::CreateLabel { name, .. } => {
                    self.labels.insert(name.clone());
                    Ok(WriteAnswer::Done)
                }
                InitWrite::CreateProject { title, .. } => {
                    let defaults = new_project_statuses()
                        .iter()
                        .enumerate()
                        .map(|(at, name)| option(&format!("d{at}"), name, "GRAY", ""))
                        .collect();
                    let status = select("PVTSSF_new", "Status", defaults);
                    self.projects.push(ProjectNode {
                        number: 7,
                        id: "PVT_new".into(),
                        title: title.clone(),
                        url: "u7".into(),
                        status_field: None,
                        fields: vec![status.clone()],
                    });
                    Ok(WriteAnswer::Project(Some(CreatedProject {
                        id: "PVT_new".into(),
                        status_field: Some(status),
                    })))
                }
                InitWrite::CreateField {
                    project_id,
                    name,
                    options,
                } => {
                    let id = self.new_id("PVTSSF");
                    let options = self.options_of(options);
                    let project = self
                        .projects
                        .iter_mut()
                        .find(|node| node.id == *project_id)
                        .expect("the Project written to");
                    project.fields.push(select(&id, name, options));
                    Ok(WriteAnswer::Done)
                }
                InitWrite::UpdateField { field_id, options } => {
                    let options = self.options_of(options);
                    let field = self
                        .projects
                        .iter_mut()
                        .flat_map(|node| node.fields.iter_mut())
                        .find(|field| field.id.as_deref() == Some(field_id.as_str()))
                        .expect("the field written to");
                    field.options = Some(options);
                    Ok(WriteAnswer::Done)
                }
            }
        }
    }

    /// No home and no skill: nothing of the machine is read or written.
    fn options(owner: Option<&str>) -> PlanOptions {
        PlanOptions {
            owner: owner.map(str::to_owned),
            repo: "r".into(),
            project_title: "T".into(),
            writes: false,
            skills: Vec::new(),
            home: None,
            values: crate::init::SkillValues::default(),
            installs: false,
            overwrite_skills: false,
            label_words: LabelWords::default(),
        }
    }

    /// `apply` with the label words `words`, which the CLI takes from the catalog.
    fn apply<P: InitReads + InitWrites>(
        options: &PlanOptions,
        dry_run: bool,
        placeholders: &Placeholders,
        words: &LabelWords,
        port: &mut P,
    ) -> Result<Applied, InitError> {
        let options = PlanOptions {
            label_words: words.clone(),
            ..options.clone()
        };
        super::apply(&options, dry_run, placeholders, port)
    }

    /// The placeholders a dry run answers with; the CLI takes them from the catalog.
    fn placeholders() -> Placeholders {
        Placeholders {
            repo_id: "<repo>".into(),
            owner_id: "<owner>".into(),
            project_id: "<project>".into(),
            status_field_id: "<status field>".into(),
            option_ids: new_project_statuses()
                .iter()
                .map(|name| format!("<id of {name}>"))
                .collect(),
        }
    }

    /// The words of an Italian user, whose labels are the v1 ones, and English words that say so: the CLI takes them
    /// from the catalog.
    fn words() -> LabelWords {
        let english = base_labels()
            .into_iter()
            .map(|label| {
                let description = format!("English: {}", label.id);
                (label.id.clone(), (label.id, description))
            })
            .collect();
        let user = base_labels()
            .into_iter()
            .map(|label| (label.id, (label.name, label.description)))
            .collect();
        LabelWords { english, user }
    }

    /// The words of an English user.
    fn english_words() -> LabelWords {
        let words = words();
        LabelWords {
            user: words.english.clone(),
            ..words
        }
    }

    /// The label writes of a run, as name and description.
    fn label_writes(world: &World) -> Vec<(String, String)> {
        world
            .writes
            .iter()
            .filter_map(|write| match write {
                InitWrite::CreateLabel {
                    name, description, ..
                } => Some((name.clone(), description.clone())),
                _ => None,
            })
            .collect()
    }

    /// An empty tracker of an English user gets the base labels by their ids, with their English descriptions, as
    /// `setup` would give them; of an Italian user, the v1 ones. A second run writes nothing.
    #[test]
    fn an_empty_tracker_gets_the_labels_of_the_user_s_language() {
        let english: Vec<(String, String)> = base_labels()
            .into_iter()
            .map(|label| (label.id.clone(), format!("English: {}", label.id)))
            .collect();
        let prototype: Vec<(String, String)> = base_labels()
            .into_iter()
            .map(|label| (label.name, label.description))
            .collect();
        for (words, expected) in [(english_words(), &english), (words(), &prototype)] {
            let mut world = World::empty();
            let applied =
                apply(&options(None), false, &placeholders(), &words, &mut world).unwrap();
            assert_eq!(applied.outcome, Applying::Done);
            assert_eq!(&label_writes(&world), expected);
            assert!(
                applied.plan.ready(),
                "the labels are found after the writes"
            );
            let again = apply(&options(None), false, &placeholders(), &words, &mut world).unwrap();
            assert!(again.writes.is_empty(), "{:?}", again.writes);
        }
    }

    /// A tracker that has its base labels in one language gets the missing ones in that language, whatever the user's:
    /// in English when they are there by their ids, the v1 words, byte for byte the prototype's, when they are there by
    /// their v1 names. A second run writes nothing.
    #[test]
    fn a_missing_label_is_created_in_the_language_of_the_tracker_s_labels() {
        let missing = base_labels().remove(3);
        for words in [words(), english_words()] {
            let mut world = World {
                labels: base_labels()
                    .into_iter()
                    .map(|label| label.id)
                    .filter(|id| *id != missing.id)
                    .collect(),
                ..World::complete()
            };
            run_with(&mut world, &words);
            assert_eq!(
                label_writes(&world),
                [(missing.id.clone(), format!("English: {}", missing.id))]
            );
            let mut world = World {
                labels: base_labels()
                    .into_iter()
                    .map(|label| label.name)
                    .filter(|name| *name != missing.name)
                    .collect(),
                ..World::complete()
            };
            run_with(&mut world, &words);
            assert_eq!(
                label_writes(&world),
                [(missing.name.clone(), missing.description.clone())]
            );
        }
    }

    /// `apply` with `words`, done and ready, then again with nothing written.
    fn run_with(world: &mut World, words: &LabelWords) {
        let applied = apply(&options(None), false, &placeholders(), words, world).unwrap();
        assert_eq!(applied.outcome, Applying::Done);
        assert!(applied.plan.ready());
        let writes = world.writes.len();
        let again = apply(&options(None), false, &placeholders(), words, world).unwrap();
        assert!(again.writes.is_empty() && world.writes.len() == writes);
    }

    fn run(world: &mut World) -> Applied {
        apply(&options(None), false, &placeholders(), &words(), world).expect("a plan")
    }

    fn dry(world: &mut World) -> Applied {
        apply(&options(None), true, &placeholders(), &words(), world).expect("a plan")
    }

    fn items(applied: &Applied) -> Vec<&str> {
        applied
            .writes
            .iter()
            .map(|(item, _)| item.as_str())
            .collect()
    }

    fn label_items() -> Vec<String> {
        let names = vocabulary().items;
        base_labels()
            .iter()
            .map(|label| label_item(&names, label))
            .collect()
    }

    /// The writes of an empty tracker, in the prototype's order.
    fn everything() -> Vec<String> {
        let names = vocabulary().items;
        let mut out = vec![names.repo.clone()];
        out.extend(label_items());
        out.extend([names.project.clone(), names.status.clone()]);
        out
    }

    /// `test_repo_mancante_si_crea_privato_e_poi_tutto_il_resto_in_ordine`: the repo, private and the user's, then
    /// every label, the Project and its statuses; the plan computed again is ready, and its configuration has the
    /// new Project and the ids its statuses have after the writes.
    #[test]
    fn an_empty_tracker_gets_the_repo_then_everything_else_in_order() {
        let mut world = World::empty();
        let applied = run(&mut world);
        assert_eq!(applied.outcome, Applying::Done);
        assert_eq!(items(&applied), everything());
        assert_eq!(
            world.writes[0],
            InitWrite::CreateRepo {
                owner: LOGIN.into(),
                organization: false,
                name: "r".into()
            }
        );
        assert_eq!(world.repo, Some(true), "private");
        let names: Vec<String> = base_labels().into_iter().map(|label| label.name).collect();
        assert_eq!(world.labels, names.into_iter().collect());
        assert_eq!(world.status_names(), status_option_names());
        assert!(applied.plan.ready());
        let config = applied.plan.local_config().expect("ready");
        assert_eq!(
            (config.project_number, config.project_id.as_str()),
            (7, "PVT_new")
        );
        assert_eq!(config.status_field_id, "PVTSSF_new");
        let ids: Vec<String> = config
            .status_options
            .iter()
            .map(|(_, id)| id.clone())
            .collect();
        assert_eq!(ids, world.status_ids(), "the ids the statuses have now");
        assert_eq!(
            &ids[..3],
            ["d0", "d1", "d2"],
            "the three of a new Project, kept"
        );
    }

    /// `test_owner_diverso_dall_utente_crea_nel_repo_dell_organizzazione`: another owner than the login is an
    /// organization, whatever its case; the login's own name in another case is the user.
    #[test]
    fn another_owner_than_the_login_gets_the_repo_of_the_organization() {
        for (owner, organization) in [("an-org", true), ("ME", false)] {
            let mut world = World::empty();
            let applied = apply(
                &options(Some(owner)),
                true,
                &placeholders(),
                &words(),
                &mut world,
            )
            .unwrap();
            let (_, first) = &applied.writes[0];
            assert_eq!(
                *first,
                InitWrite::CreateRepo {
                    owner: owner.into(),
                    organization,
                    name: "r".into()
                },
                "{owner}"
            );
        }
    }

    /// `test_repo_pubblico_e_manuale_e_non_si_scrive_niente`: a public repo is the user's to settle; with much to
    /// create, nothing is written.
    #[test]
    fn a_public_repo_blocks_every_write() {
        let mut world = World {
            repo: Some(false),
            labels: BTreeSet::new(),
            projects: Vec::new(),
            ..World::complete()
        };
        let applied = run(&mut world);
        let Applying::Blocked(blockers) = &applied.outcome else {
            panic!("{:?}", applied.outcome)
        };
        assert_eq!(blockers.len(), 1);
        assert_eq!(blockers[0].name, vocabulary().items.repo);
        assert!(applied.writes.is_empty() && world.writes.is_empty());
        assert_eq!(world.repo, Some(false), "not made private");
    }

    /// `test_etichetta_mancante_si_crea_da_sola`: one label missing, one write, with the label's v1 name, color and
    /// description.
    #[test]
    fn a_missing_label_is_created_alone() {
        let mut world = World::complete();
        let label: BaseLabel = base_labels().remove(2);
        world.labels.remove(&label.name);
        let applied = run(&mut world);
        assert_eq!(applied.outcome, Applying::Done);
        assert_eq!(
            world.writes,
            [InitWrite::CreateLabel {
                owner: LOGIN.into(),
                repo: "r".into(),
                name: label.name.clone(),
                color: label.color,
                description: label.description
            }]
        );
        assert!(world.labels.contains(&label.name));
    }

    /// #452: a tracker set up in English has the labels by their canonical ids; they are found, by the plan and by
    /// `apply`, and nothing is written.
    #[test]
    fn labels_named_by_their_ids_are_found_and_nothing_is_written() {
        let mut world = World {
            labels: base_labels().into_iter().map(|label| label.id).collect(),
            ..World::complete()
        };
        let applied = run(&mut world);
        assert_eq!(applied.outcome, Applying::Done);
        assert!(world.writes.is_empty(), "{:?}", world.writes);
        assert!(applied.plan.ready());
        for name in label_items() {
            let item = applied
                .plan
                .items
                .iter()
                .find(|item| item.name == name)
                .unwrap();
            assert_eq!(
                (item.outcome, item.action),
                (Outcome::Present, Action::None),
                "{name}"
            );
        }
    }

    /// `test_project_mancante_si_crea_collegato_al_repo`: the Project is created linked to the repo, then its status
    /// field, which GitHub gave the three options of a new Project, gets the statuses.
    #[test]
    fn a_missing_project_is_created_linked_to_the_repo() {
        let mut world = World {
            projects: Vec::new(),
            ..World::complete()
        };
        let applied = run(&mut world);
        assert_eq!(applied.outcome, Applying::Done);
        assert_eq!(world.writes.len(), 2, "{:?}", world.writes);
        assert_eq!(
            world.writes[0],
            InitWrite::CreateProject {
                owner_id: "U_x".into(),
                title: "T".into(),
                repo_id: "R_x".into()
            }
        );
        assert!(
            matches!(&world.writes[1], InitWrite::UpdateField { field_id, .. } if field_id == "PVTSSF_new")
        );
        assert_eq!(world.status_names(), status_option_names());
    }

    /// The prototype's test of a Status with the three options of a new Project: the field is updated, not created
    /// again; exactly the statuses, in order, the first three with the ids of the three of a new Project.
    #[test]
    fn the_three_options_of_a_new_project_become_the_statuses_and_keep_the_field() {
        let mut world = World::complete();
        let defaults = new_project_statuses()
            .iter()
            .enumerate()
            .map(|(at, name)| option(&format!("d{at}"), name, "GRAY", ""))
            .collect();
        *world.status().unwrap() = select("S", "Status", defaults);
        run(&mut world);
        assert_eq!(world.writes.len(), 1);
        assert!(
            matches!(&world.writes[0], InitWrite::UpdateField { field_id, .. } if field_id == "S")
        );
        assert_eq!(world.status_names(), status_option_names());
        assert_eq!(&world.status_ids()[..3], ["d0", "d1", "d2"]);
        let format = vocabulary().apply;
        let field = world.status().unwrap().clone();
        assert!(field.options.unwrap().iter().all(|option| {
            format
                .option_colors
                .contains(option.color.as_ref().unwrap())
        }));
    }

    /// `test_opzione_rinominata_si_corregge_conservando_l_id`.
    #[test]
    fn a_renamed_option_is_named_again_and_keeps_its_id() {
        let mut world = World::complete();
        let field = world.status().unwrap();
        field.options.as_mut().unwrap()[3].name = "Working".into();
        run(&mut world);
        assert_eq!(world.writes.len(), 1);
        assert_eq!(world.status_names(), status_option_names());
        assert_eq!(world.status_ids()[3], "s3");
    }

    /// The prototype's test of a missing option: it is added, and the others are left alone.
    #[test]
    fn a_missing_option_is_added_and_the_others_are_left_alone() {
        let mut world = World::complete();
        world.status().unwrap().options.as_mut().unwrap().remove(6);
        run(&mut world);
        assert_eq!(world.status_names(), status_option_names());
        assert_eq!(
            &world.status_ids()[..6],
            ["s0", "s1", "s2", "s3", "s4", "s5"]
        );
    }

    /// `test_opzione_in_piu_si_lascia_e_da_sola_non_fa_scrivere`: an option beyond the statuses alone writes nothing;
    /// with a status missing, it is written again as it was, last.
    #[test]
    fn an_option_more_is_left_and_alone_writes_nothing() {
        let mut world = World::complete();
        let extra = option("extra", "Parked", "PINK", "why");
        world
            .status()
            .unwrap()
            .options
            .as_mut()
            .unwrap()
            .push(extra.clone());
        run(&mut world);
        assert!(world.writes.is_empty());
        world.status().unwrap().options.as_mut().unwrap().remove(5);
        run(&mut world);
        assert_eq!(world.writes.len(), 1);
        let field = world.status().unwrap().clone();
        let options = field.options.unwrap();
        assert_eq!(options.last(), Some(&extra));
        assert_eq!(world.status_names()[..7], status_option_names());
    }

    /// The prototype's test of a missing Status field: it is created, single select.
    #[test]
    fn a_missing_status_field_is_created_single_select() {
        let mut world = World::complete();
        world
            .project()
            .fields
            .retain(|field| field.name.as_deref() != Some("Status"));
        run(&mut world);
        assert_eq!(world.writes.len(), 1);
        let InitWrite::CreateField {
            project_id, name, ..
        } = &world.writes[0]
        else {
            panic!("{:?}", world.writes)
        };
        assert_eq!((project_id.as_str(), name.as_str()), ("PVT_x", "Status"));
        assert_eq!(world.status_names(), status_option_names());
    }

    /// Acceptance 1 of #458, `test_tracker_completo_zero_scritture_e_idempotenza`: a complete tracker gets no write;
    /// from an empty one, the second run makes none.
    #[test]
    fn a_complete_tracker_gets_no_write_and_a_second_run_makes_none() {
        let mut world = World::complete();
        let applied = run(&mut world);
        assert!(applied.writes.is_empty() && world.writes.is_empty());
        assert_eq!(applied.outcome, Applying::Done);

        let mut world = World::empty();
        run(&mut world);
        let made = world.writes.len();
        assert!(made > 0);
        let again = run(&mut world);
        assert_eq!(again.outcome, Applying::Done);
        assert!(again.writes.is_empty(), "{:?}", again.writes);
        assert_eq!(world.writes.len(), made, "no write the second time");
        assert!(again.plan.ready());
    }

    /// `test_scrittura_che_fallisce_a_meta`: the creation of the Project refused stops the writes; the plan computed
    /// again says what is missing; once the fault is gone the next run completes only that.
    #[test]
    fn a_write_that_fails_half_way_stops_and_the_next_run_completes_the_rest() {
        let mut world = World::empty();
        world.refuse = Some("CreateProject");
        let applied = run(&mut world);
        assert_eq!(
            applied.outcome,
            Applying::Failed(WriteFailure::Gh(GhSaid::Text("boom".into())))
        );
        assert!(!applied.plan.ready());
        let names = vocabulary().items;
        let missing: BTreeSet<&str> = applied
            .plan
            .items
            .iter()
            .filter(|item| item.scope == Scope::Tracker && item.outcome != Outcome::Present)
            .map(|item| item.name.as_str())
            .collect();
        assert_eq!(
            missing,
            [names.project.as_str(), names.status.as_str()].into()
        );
        assert_eq!(
            world.writes.len(),
            7,
            "the repo, five labels and the refused one"
        );
        assert_eq!(
            applied.writes.last().map(|(item, _)| item.as_str()),
            Some(names.project.as_str())
        );
        world.refuse = None;
        let before = world.writes.len();
        let again = run(&mut world);
        assert_eq!(again.outcome, Applying::Done);
        assert_eq!(
            world.writes.len() - before,
            2,
            "the Project and its statuses"
        );
        assert!(again.plan.ready());
    }

    /// `test_a_secco_non_chiama_la_porta_di_scrittura_e_elenca_le_scritture`: a dry run lists the writes, answered
    /// with the placeholders, and makes none; the plan is not computed again.
    #[test]
    fn a_dry_run_lists_the_writes_and_makes_none() {
        let mut world = World::empty();
        let applied = dry(&mut world);
        assert_eq!(applied.outcome, Applying::Done);
        assert!(world.writes.is_empty());
        assert_eq!(items(&applied), everything());
        let words = placeholders();
        let (_, project) = &applied.writes[6];
        assert_eq!(
            *project,
            InitWrite::CreateProject {
                owner_id: words.owner_id.clone(),
                title: "T".into(),
                repo_id: words.repo_id.clone()
            }
        );
        let (_, InitWrite::UpdateField { field_id, options }) = &applied.writes[7] else {
            panic!("{:?}", applied.writes[7])
        };
        assert_eq!(*field_id, words.status_field_id);
        let ids: Vec<Option<String>> = options.iter().map(|option| option.id.clone()).collect();
        let expected: Vec<Option<String>> = words
            .option_ids
            .iter()
            .cloned()
            .map(Some)
            .chain([None, None, None, None])
            .collect();
        assert_eq!(ids, expected);
        assert_eq!(
            world.calls,
            ["user", "repo me/r", "projects me"],
            "one plan, which reads no label of a repo that is not there"
        );
    }

    /// `test_a_secco_sul_tracker_completo_non_ha_scritture_e_non_scrive_il_file`.
    #[test]
    fn a_dry_run_on_a_complete_tracker_has_no_writes() {
        let mut world = World::complete();
        let applied = dry(&mut world);
        assert!(applied.writes.is_empty());
        assert!(applied.plan.ready());
    }

    /// `test_gh_senza_scope_project_blocca_ogni_scrittura` and `test_applica_con_read_project_rifiuta_e_chiede_project`:
    /// without the scope `project`, even with `read:project`, nothing is written, in a dry run too.
    #[test]
    fn without_the_scope_project_nothing_is_written() {
        for scopes in [vec!["repo"], vec!["repo", "read:project"]] {
            for dry_run in [false, true] {
                let mut world = World {
                    scopes: Some(scopes.iter().map(|scope| (*scope).to_owned()).collect()),
                    ..World::empty()
                };
                let applied = apply(
                    &options(None),
                    dry_run,
                    &placeholders(),
                    &words(),
                    &mut world,
                )
                .unwrap();
                let Applying::Blocked(blockers) = &applied.outcome else {
                    panic!("{scopes:?}: {:?}", applied.outcome)
                };
                assert_eq!(blockers[0].name, vocabulary().items.gh, "{scopes:?}");
                assert!(
                    matches!(&blockers[0].detail, crate::init::Detail::GhScopesMissing { add, .. } if add == &["project"])
                );
                assert!(applied.writes.is_empty() && world.writes.is_empty());
            }
        }
    }

    /// The prototype's two tests of the project field when it writes: the field is created with an option for each
    /// project the labels name, in order, colors in turn; the configuration has it; a second pass writes nothing.
    #[test]
    fn the_project_field_is_created_with_an_option_for_each_project() {
        let mut world = World::complete();
        world
            .project()
            .fields
            .retain(|field| field.name.as_deref() == Some("Status"));
        let prefix = crate::v1::project_label_prefix();
        world
            .labels
            .extend([format!("{prefix}beta"), format!("{prefix}alpha")]);
        let applied = run(&mut world);
        let colors = vocabulary().apply.project_colors;
        let expected: Vec<OptionInput> = ["alpha", "beta"]
            .iter()
            .zip(&colors)
            .map(|(name, color)| OptionInput {
                id: None,
                name: (*name).into(),
                color: color.clone(),
                description: String::new(),
            })
            .collect();
        assert_eq!(
            world.writes,
            [InitWrite::CreateField {
                project_id: "PVT_x".into(),
                name: project_field_name(),
                options: expected
            }]
        );
        let config = applied.plan.local_config().expect("ready");
        let (_, options) = config.project_field.expect("the project field");
        let names: Vec<&str> = options.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["alpha", "beta"]);
        let again = run(&mut world);
        assert!(again.writes.is_empty());
    }

    /// `TestOpzioniStatus` and the goldens computed with the prototype's `opzioni_status`, the statuses' names as the
    /// format has them: none there; the three of a new Project; one renamed first, one kept with its own color; six
    /// kept and one beyond; a name twice; a status in another's place.
    #[test]
    fn the_status_options_are_the_prototype_s() {
        let writing = Writing {
            dry_run: true,
            placeholders: &placeholders(),
            words: &words(),
            format: vocabulary().apply,
            writes: Vec::new(),
        };
        let short = |options: Vec<OptionInput>| -> Vec<String> {
            options
                .into_iter()
                .map(|option| {
                    format!(
                        "{}|{}|{}|{}",
                        option.id.unwrap_or_default(),
                        option.name,
                        option.color,
                        option.description
                    )
                })
                .collect()
        };
        let names = status_option_names();
        let colors = ["GRAY", "YELLOW", "BLUE", "ORANGE", "PURPLE", "GREEN", "RED"];
        let fresh: Vec<String> = names
            .iter()
            .zip(colors)
            .map(|(name, color)| format!("|{name}|{color}|"))
            .collect();
        assert_eq!(fresh.len(), 7);
        assert_eq!(short(writing.status_options(&[])), fresh);

        let defaults: Vec<FieldOption> = new_project_statuses()
            .iter()
            .enumerate()
            .map(|(at, name)| option(&format!("d{at}"), name, "GRAY", ""))
            .collect();
        let mut expected = fresh.clone();
        for at in 0..3 {
            expected[at] = format!("d{at}{}", fresh[at]);
        }
        assert_eq!(short(writing.status_options(&defaults)), expected);

        let renamed = [
            option("x", "Backlog", "BLUE", "b"),
            option("p", &names[1], "PINK", "keep"),
        ];
        let mut expected = fresh.clone();
        expected[0] = format!("x|{}|GRAY|", names[0]);
        expected[1] = format!("p|{}|PINK|keep", names[1]);
        assert_eq!(short(writing.status_options(&renamed)), expected);

        let mut beyond: Vec<FieldOption> = names[..6]
            .iter()
            .enumerate()
            .map(|(at, name)| option(&format!("s{at}"), name, "GREEN", ""))
            .collect();
        beyond.push(FieldOption {
            id: "z".into(),
            name: "Later".into(),
            color: None,
            description: None,
        });
        let mut expected: Vec<String> = names[..6]
            .iter()
            .enumerate()
            .map(|(at, name)| format!("s{at}|{name}|GREEN|"))
            .collect();
        expected.push(format!("z|{}|RED|", names[6]));
        assert_eq!(short(writing.status_options(&beyond)), expected);

        let twice = [
            option("a", &names[0], "RED", ""),
            option("b", &names[0], "BLUE", "second"),
            option("c", "Other", "GRAY", ""),
        ];
        let mut expected = fresh.clone();
        expected[0] = format!("b|{}|BLUE|second", names[0]);
        expected[2] = format!("c|{}|BLUE|", names[2]);
        expected.push(format!("a|{}|RED|", names[0]));
        assert_eq!(short(writing.status_options(&twice)), expected);

        let elsewhere = [
            option("q", &names[5], "GREEN", ""),
            option("r", "Misc", "GRAY", ""),
        ];
        let mut expected = fresh.clone();
        expected[1] = format!("r|{}|YELLOW|", names[1]);
        expected[5] = format!("q|{}|GREEN|", names[5]);
        assert_eq!(short(writing.status_options(&elsewhere)), expected);

        let odd = [FieldOption {
            id: String::new(),
            name: names[0].clone(),
            color: Some("TEAL".into()),
            description: None,
        }];
        assert_eq!(
            short(writing.status_options(&odd))[0],
            fresh[0],
            "no id, and a color GitHub does not allow"
        );
    }

    /// The node ids the repo's read did not give: the Project cannot be linked, and nothing is asked of GitHub for it.
    #[test]
    fn without_the_node_ids_the_project_is_not_created() {
        struct NoIds(World);
        impl InitReads for NoIds {
            fn user(&mut self) -> Result<GhUser, InitError> {
                self.0.user()
            }
            fn repository(&mut self, owner: &str, repo: &str) -> Result<RepoFacts, InitError> {
                let facts = self.0.repository(owner, repo)?;
                Ok(RepoFacts {
                    owner_node_id: Some(String::new()),
                    ..facts
                })
            }
            fn projects(&mut self, owner: &str) -> Result<Option<Vec<ProjectNode>>, InitError> {
                self.0.projects(owner)
            }
            fn label_names(
                &mut self,
                owner: &str,
                repo: &str,
            ) -> Result<BTreeSet<String>, InitError> {
                self.0.label_names(owner, repo)
            }
            fn calls(&self) -> Vec<String> {
                self.0.calls()
            }
        }
        impl InitWrites for NoIds {
            fn write(&mut self, write: &InitWrite) -> Result<WriteAnswer, InitError> {
                self.0.write(write)
            }
        }
        let mut world = NoIds(World {
            projects: Vec::new(),
            ..World::complete()
        });
        let applied = apply(&options(None), false, &placeholders(), &words(), &mut world).unwrap();
        assert_eq!(
            applied.outcome,
            Applying::Failed(WriteFailure::NoNodeId {
                repo: format!("{LOGIN}/r")
            })
        );
        assert!(applied.writes.is_empty() && world.0.writes.is_empty());
    }

    /// A home of its own under `target/`, beside the test's executable: never the user's.
    fn scratch_home(label: &str) -> std::path::PathBuf {
        let exe = std::env::current_exe().unwrap();
        let dir = exe
            .parent()
            .unwrap()
            .join(format!("apply-skill-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The options of `apply` for this machine, with one skill and the home `home`.
    fn installing(home: &std::path::Path, desk: Option<&str>) -> PlanOptions {
        let skill = crate::init::Skill {
            name: "s".into(),
            files: [(
                "SKILL.md".to_owned(),
                b"{{REGIA_HOME}}/x {{TRACKER_REPO}} {{DESK_PROJECT}}\n".to_vec(),
            )]
            .into(),
        };
        PlanOptions {
            skills: vec![skill],
            home: Some(home.to_path_buf()),
            values: crate::init::SkillValues {
                regia_home: Some("sys".into()),
                desk_project: desk.map(str::to_owned),
                ..Default::default()
            },
            installs: true,
            label_words: words(),
            ..options(None)
        }
    }

    fn copy(home: &std::path::Path, agent: &str) -> std::path::PathBuf {
        home.join(format!(".{agent}")).join("skills").join("s")
    }

    /// After the tracker's writes, the skill goes into both agents' folders, its item is present without a second read
    /// of the tracker, and a second run writes nothing; a dry run lists the files and writes none.
    #[test]
    fn apply_installs_the_skill_after_the_tracker_and_a_second_run_writes_nothing() {
        let home = scratch_home("install");
        let options = installing(&home, Some("desk"));
        let mut world = World::complete();
        let dry = super::apply(&options, true, &placeholders(), &mut world).unwrap();
        assert_eq!(dry.skills[0].outcome, InstallOutcome::WouldWrite);
        assert_eq!(dry.skills[0].copies[1].write, ["SKILL.md"]);
        assert!(!copy(&home, "claude").exists(), "a dry run writes nothing");
        world.calls.clear();
        let applied = super::apply(&options, false, &placeholders(), &mut world).unwrap();
        assert_eq!(
            (applied.outcome.clone(), applied.skills[0].outcome),
            (Applying::Done, InstallOutcome::Written)
        );
        assert_eq!(
            std::fs::read(copy(&home, "agents").join("SKILL.md")).unwrap(),
            format!("sys{}x {LOGIN}/r desk\n", std::path::MAIN_SEPARATOR).into_bytes()
        );
        let skill = applied
            .plan
            .items
            .iter()
            .find(|item| item.name == "skill:s")
            .unwrap();
        assert_eq!(skill.outcome, Outcome::Present);
        assert_eq!(
            world.calls.len(),
            4,
            "the tracker read once: {:?}",
            world.calls
        );
        let again = super::apply(&options, false, &placeholders(), &mut world).unwrap();
        assert_eq!(again.skills[0].outcome, InstallOutcome::Same);
        assert!(world.writes.is_empty());
        std::fs::remove_dir_all(&home).unwrap();
    }

    /// Without the desk project the skill cannot be rendered: every write is blocked, the tracker's and the skill's.
    #[test]
    fn a_skill_that_cannot_be_rendered_blocks_every_write() {
        let home = scratch_home("blocked");
        let mut world = World::empty();
        let applied =
            super::apply(&installing(&home, None), false, &placeholders(), &mut world).unwrap();
        let Applying::Blocked(blockers) = &applied.outcome else {
            panic!("{:?}", applied.outcome)
        };
        assert!(matches!(
            blockers[0].detail,
            Detail::SkillUnrenderable { .. }
        ));
        assert!(world.writes.is_empty() && applied.skills.is_empty());
        assert_eq!(std::fs::read_dir(&home).unwrap().count(), 0);
        std::fs::remove_dir_all(&home).unwrap();
    }

    /// A copy with a file the installer did not write stays as it is, the other copy is not written either, and the
    /// tracker gets its writes; the option replaces it.
    #[test]
    fn a_copy_not_written_by_the_installer_stays_unless_the_option_replaces_it() {
        let home = scratch_home("foreign");
        std::fs::create_dir_all(copy(&home, "claude")).unwrap();
        std::fs::write(copy(&home, "claude").join("notes.md"), b"mine").unwrap();
        let mut world = World::empty();
        let applied = super::apply(
            &installing(&home, Some("desk")),
            false,
            &placeholders(),
            &mut world,
        )
        .unwrap();
        assert_eq!(applied.outcome, Applying::Done);
        assert!(!world.writes.is_empty(), "the tracker is written");
        assert_eq!(applied.skills[0].outcome, InstallOutcome::Different);
        assert_eq!(applied.skills[0].copies[0].remove, ["notes.md"]);
        assert!(!copy(&home, "agents").exists());
        assert_eq!(
            std::fs::read(copy(&home, "claude").join("notes.md")).unwrap(),
            b"mine"
        );
        let options = PlanOptions {
            overwrite_skills: true,
            ..installing(&home, Some("desk"))
        };
        let replaced = super::apply(&options, false, &placeholders(), &mut world).unwrap();
        assert_eq!(replaced.skills[0].outcome, InstallOutcome::Written);
        assert!(!copy(&home, "claude").join("notes.md").exists());
        std::fs::remove_dir_all(&home).unwrap();
    }
}
