//! The app's path of the first project (#846) in a process of its own, for `tests/first_project_cross.rs`: the functions
//! of `regia-runtime` the app's command calls, in its order, on the folders and the `gh` of the environment it is given.
//! The desk is `desk`, the words are English. It prints one JSON object, and exits with 0 whatever happened.
//!
//! - `look <folder> [<made>]`: the look at the tracker, with the folder a new desk would have, and the Objective a run
//!   that stopped had made;
//! - `make <folder> <words> [<made>]`: the desk, then the idea; with `<made>`, the desk of that Objective is finished;
//! - `idea <words>`: the idea by the tracker's list alone, as «Leave an idea» does.

use std::process::ExitCode;

use regia_i18n::{Catalog, Language};
use regia_runtime::project::{self, DeskPlan, Made, ProjectError, Standing};
use regia_runtime::setup::DeskProject;
use regia_runtime::{IdeaError, Left, leave_idea, leave_idea_in};
use serde_json::{Value, json};

const DESK: &str = "desk";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let number = |text: &str| text.parse::<u64>().expect("an Objective's number");
    let said = match args.as_slice() {
        ["look", folder] => look(folder, None),
        ["look", folder, made] => look(folder, Some(number(made))),
        ["make", folder, words] => make(folder, words, None),
        ["make", folder, words, made] => make(folder, words, Some(number(made))),
        ["idea", words] => left(leave_idea(DESK, words)),
        other => {
            eprintln!("first-probe: {other:?}");
            return ExitCode::FAILURE;
        }
    };
    println!("{said}");
    ExitCode::SUCCESS
}

fn look(folder: &str, made: Option<u64>) -> Value {
    let desk = DeskProject::parse(DESK).expect("an id");
    let made = made.map(|number| Made {
        number,
        folder: Some(folder.to_owned()),
    });
    match project::look(&desk, made.as_ref(), folder) {
        Err(error) => json!({"error": error.to_string()}),
        Ok((Standing::Exists, repo)) => json!({"standing": "exists", "repo": repo}),
        Ok((Standing::Desk(plan), repo)) => {
            json!({"standing": "desk", "number": plan.number(), "folder": plan.folder(), "repo": repo})
        }
    }
}

fn make(folder: &str, words: &str, made: Option<u64>) -> Value {
    let desk = DeskProject::parse(DESK).expect("an id");
    let folder = folder.to_owned();
    let plan = match made {
        None => DeskPlan::Create { folder },
        Some(number) => DeskPlan::Complete { number, folder },
    };
    let mut warnings = Vec::new();
    let made = project::ready_desk(&desk, &plan, &Catalog::new(Language::En), &mut |warning| {
        warnings.push(warning.to_owned())
    });
    match made {
        Err(ProjectError::Changed) => json!({"changed": true}),
        Err(ProjectError::After { number, reason }) => json!({"stopped": number, "reason": reason}),
        Err(error) => json!({"error": error.to_string()}),
        Ok(made) => {
            let mut said = left(leave_idea_in(DESK, Some(&made), words));
            said["desk"] = json!(made.number);
            said["warnings"] = json!(warnings);
            said
        }
    }
}

fn left(outcome: Result<Left, IdeaError>) -> Value {
    match outcome {
        Ok(left) => json!({
            "idea": left.number, "parent": left.parent, "folder": left.folder, "warning": left.field_warning,
        }),
        Err(IdeaError::UnknownProject(project)) => json!({"unknown": project}),
        Err(error) => json!({"error": error.to_string()}),
    }
}
