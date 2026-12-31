//! The git port (ADR 0001 §4). It is the user's own `git`, started through regia-exec, so credential
//! helpers, hooks, signing and worktrees are the user's. Every call is a typed argv of this crate run
//! by the pinned program in the dossier's folder, with regia-exec's environment for git: no prompt, no
//! optional lock, literal pathspecs and no fsmonitor (threat model §3.6, rules 2, 4 and 8).
//!
//! [`sync`] is the prototype's `dossier_sync`, the commit and push that `checkpoint` and `step finish`
//! make of the dossier's named files:
//! - only the named files go into the commit, never what someone else staged;
//! - a fast-forward comes before the commit, and a divergence keeps the commit local;
//! - commits made before and never pushed are pushed when there is nothing new (#159 of the dossier);
//! - the push goes to the branch's upstream only, never with force and never to another branch.
//!
//! A failure of git is an outcome with its reason, never an error.
//!
//! [`link`] and [`first_push`] are the prototype's `_collega_dossier` and `_primo_push`: a new project's dossier
//! linked to its repo, and its scaffold pushed when the folder was made a repo here.
//!
//! [`dossier_warnings`] is the prototype's `avvisi_dossier`, what the brief and the precheck say of each project's
//! dossier, its workers' branches and its products' clones: local git only, each call within a deadline, and a
//! failure of git a warning of its project. [`uncommitted_files`] counts beside them what each dossier has not
//! committed, for the console alone.

mod dossier;
mod git;
mod link;
mod warnings;

pub use dossier::{
    Checkpoint, DossierSync, Outcome, given_paths, named_files, named_paths, sync, sync_only,
    sync_only_with, sync_with,
};
pub use git::{Git, GitDate, LOCAL_TIMEOUT, Run, TIMEOUT, Unlisted};
pub use link::{FirstPush, LinkError, Linked, PushStep, first_push, is_repo, link, other_origin};
pub use warnings::{
    DossierProject, Problem, Uncommitted, Warning, WarningsRequest, dossier_warnings,
    dossier_warnings_with, product_clones, uncommitted_files,
};
