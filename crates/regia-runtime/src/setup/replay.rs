//! The two ports the setup's apply wraps around `gh` (#928), so that it writes only from the plan it checked and asks
//! `gh` no more than `init apply` does. [`Recording`] passes every read on and keeps its answer; [`Replaying`] gives
//! those answers back, in order, to the plan `apply` computes first, then passes every read and write on. A read that
//! is not the next one recorded, or any write, ends the replay: from there on `gh` answers.

use std::collections::{BTreeSet, VecDeque};

use regia_core::init::{
    GhUser, InitError, InitReads, InitWrite, InitWrites, ProjectNode, RepoFacts, WriteAnswer,
};

/// A read, with what it was asked and what it answered.
#[derive(Debug, Clone)]
pub(super) enum Answer {
    User(Result<GhUser, InitError>),
    Repository {
        owner: String,
        repo: String,
        answer: Result<RepoFacts, InitError>,
    },
    Projects {
        owner: String,
        answer: Result<Option<Vec<ProjectNode>>, InitError>,
    },
    Labels {
        owner: String,
        repo: String,
        answer: Result<BTreeSet<String>, InitError>,
    },
}

/// The reads of `port`, each answer kept.
pub(super) struct Recording<'a, P> {
    port: &'a mut P,
    answers: Vec<Answer>,
}

impl<'a, P> Recording<'a, P> {
    pub(super) fn new(port: &'a mut P) -> Self {
        Self {
            port,
            answers: Vec::new(),
        }
    }

    /// The answers, in the order the reads were made.
    pub(super) fn into_answers(self) -> Vec<Answer> {
        self.answers
    }
}

impl<P: InitReads> InitReads for Recording<'_, P> {
    fn user(&mut self) -> Result<GhUser, InitError> {
        let answer = self.port.user();
        self.answers.push(Answer::User(answer.clone()));
        answer
    }

    fn repository(&mut self, owner: &str, repo: &str) -> Result<RepoFacts, InitError> {
        let answer = self.port.repository(owner, repo);
        self.answers.push(Answer::Repository {
            owner: owner.to_owned(),
            repo: repo.to_owned(),
            answer: answer.clone(),
        });
        answer
    }

    fn projects(&mut self, owner: &str) -> Result<Option<Vec<ProjectNode>>, InitError> {
        let answer = self.port.projects(owner);
        self.answers.push(Answer::Projects {
            owner: owner.to_owned(),
            answer: answer.clone(),
        });
        answer
    }

    fn label_names(&mut self, owner: &str, repo: &str) -> Result<BTreeSet<String>, InitError> {
        let answer = self.port.label_names(owner, repo);
        self.answers.push(Answer::Labels {
            owner: owner.to_owned(),
            repo: repo.to_owned(),
            answer: answer.clone(),
        });
        answer
    }

    fn calls(&self) -> Vec<String> {
        self.port.calls()
    }
}

impl<P: InitWrites> InitWrites for Recording<'_, P> {
    fn write(&mut self, write: &InitWrite) -> Result<WriteAnswer, InitError> {
        self.port.write(write)
    }
}

/// The recorded answers first, then `port`.
pub(super) struct Replaying<'a, P> {
    port: &'a mut P,
    answers: VecDeque<Answer>,
}

impl<'a, P> Replaying<'a, P> {
    pub(super) fn new(answers: Vec<Answer>, port: &'a mut P) -> Self {
        Self {
            port,
            answers: answers.into(),
        }
    }

    /// The next recorded answer, if `pick` says it is the one of this read; else the replay ends.
    fn next<T>(&mut self, pick: impl FnOnce(Answer) -> Option<T>) -> Option<T> {
        let found = self.answers.pop_front().and_then(pick);
        if found.is_none() {
            self.answers.clear();
        }
        found
    }
}

impl<P: InitReads> InitReads for Replaying<'_, P> {
    fn user(&mut self) -> Result<GhUser, InitError> {
        match self.next(|answer| match answer {
            Answer::User(answer) => Some(answer),
            _ => None,
        }) {
            Some(answer) => answer,
            None => self.port.user(),
        }
    }

    fn repository(&mut self, owner: &str, repo: &str) -> Result<RepoFacts, InitError> {
        match self.next(|answer| match answer {
            Answer::Repository {
                owner: asked,
                repo: named,
                answer,
            } if asked == owner && named == repo => Some(answer),
            _ => None,
        }) {
            Some(answer) => answer,
            None => self.port.repository(owner, repo),
        }
    }

    fn projects(&mut self, owner: &str) -> Result<Option<Vec<ProjectNode>>, InitError> {
        match self.next(|answer| match answer {
            Answer::Projects {
                owner: asked,
                answer,
            } if asked == owner => Some(answer),
            _ => None,
        }) {
            Some(answer) => answer,
            None => self.port.projects(owner),
        }
    }

    fn label_names(&mut self, owner: &str, repo: &str) -> Result<BTreeSet<String>, InitError> {
        match self.next(|answer| match answer {
            Answer::Labels {
                owner: asked,
                repo: named,
                answer,
            } if asked == owner && named == repo => Some(answer),
            _ => None,
        }) {
            Some(answer) => answer,
            None => self.port.label_names(owner, repo),
        }
    }

    fn calls(&self) -> Vec<String> {
        self.port.calls()
    }
}

impl<P: InitWrites> InitWrites for Replaying<'_, P> {
    /// A write changes the tracker: every read after it is `gh`'s.
    fn write(&mut self, write: &InitWrite) -> Result<WriteAnswer, InitError> {
        self.answers.clear();
        self.port.write(write)
    }
}
