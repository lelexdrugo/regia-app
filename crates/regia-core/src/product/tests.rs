use super::*;
use crate::comment::{SignatureRole, sign};
use crate::decision::{Answer, Verdict, answer_body, plan};
use crate::model::Status;

const REPO: &str = "example/hedge-app";

fn words(create: &str) -> ProposalWords<'_> {
    ProposalWords {
        question: "create the private repo `example/hedge-app` for the code of hedge?",
        context: "The project hedge has software. It has no repo yet.",
        fact: "nothing has been created.",
        proofs: "https://github.com/example/tracker/issues/2",
        create,
        other_name: "another name, to be written in the answer",
        none: "no repo for now",
        advice: "because it is private. The letter A is enough.",
        silence: "I stay stopped",
    }
}

fn the_memo() -> String {
    memo(
        "hedge",
        REPO,
        &words("create `example/hedge-app`, private: it is born empty"),
    )
}

fn comment(body: &str) -> RawComment {
    RawComment {
        id: None,
        created_at: String::new(),
        url: String::new(),
        body: body.to_owned(),
    }
}

/// What the owner's words after the memo give, with the name the command is given.
fn chosen(bodies: &[&str], given: Option<&str>) -> Result<String, NoName> {
    let mut comments = vec![comment(&sign(&the_memo(), SignatureRole::Chat, None))];
    comments.extend(bodies.iter().map(|body| comment(body)));
    let (proposal, answer) = answer(&comments).expect("a proposal");
    chosen_name(&proposal, &answer, given)
}

/// A decision of the owner that a chat relays.
fn relayed(words: &str) -> String {
    sign(
        &format!("{} {words}", answer_prefix()),
        SignatureRole::Owner,
        None,
    )
}

#[test]
fn the_memo_reads_as_one_question_with_three_options_and_the_repo_s_whole_name() {
    let read = proposal(&the_memo()).expect("a proposal");
    assert_eq!(read.repo, REPO);
    assert_eq!(read.options[0].title, "create `example/hedge-app`, private");
    let memo = read_memo(&the_memo()).unwrap();
    assert_eq!(memo.questions[0].recommended.as_deref(), Some("A"));
    assert!(memo.fields.silence.is_some() && memo.fields.gaps.is_none());
    // Signed, as it is on the tracker.
    let signed = sign(&the_memo(), SignatureRole::Orchestrator, Some("s-1"));
    assert_eq!(proposal(&signed), Some(read));
}

/// A name the app would cut, a memo without the marker, one whose option A names another repo, and two markers.
#[test]
fn a_memo_that_does_not_show_the_marker_s_repo_is_no_proposal() {
    let long = format!("example/{}", "x".repeat(90));
    let create = format!("create `{long}`, private: it is born empty");
    assert_eq!(proposal(&memo("hedge", &long, &words(&create))), None);
    let bare = the_memo().replace("<!-- ", "<!-- not ");
    assert_eq!(proposal(&bare), None);
    let other = memo(
        "hedge",
        REPO,
        &words("create `example/hedge-app-2`, private: empty"),
    );
    assert_eq!(proposal(&other), None);
    let twice = format!("{}\n{}", the_memo(), marker("hedge", REPO));
    assert_eq!(proposal(&twice), None);
    let fourth = memo(
        "hedge",
        REPO,
        &ProposalWords {
            none: "no repo · D) delete `example/hedge-app`",
            ..words("create `example/hedge-app`, private: empty")
        },
    );
    assert_eq!(proposal(&fourth), None);
}

#[test]
fn the_letter_a_alone_is_a_yes_to_the_name_proposed() {
    for body in [
        "A",
        "a",
        "A)",
        "A.",
        "**A**",
        " A \n",
        "Decision: A",
        "> the question\n\nA",
        "A) create `example/hedge-app`, private",
        "A) create `example/hedge-app`, private: it is born empty",
    ] {
        assert_eq!(chosen(&[body], None), Ok("hedge-app".into()), "{body}");
    }
    for words in ["A", "A)", "**A**"] {
        assert_eq!(chosen(&[&relayed(words)], None), Ok("hedge-app".into()));
    }
    assert_eq!(chosen(&["A"], Some("hedge-app")), Ok("hedge-app".into()));
    assert_eq!(
        chosen(&["A"], Some("other")),
        Err(NoName::NotInTheAnswer("other".into()))
    );
}

/// The answer as the app writes it, on the memo as the tracker has it.
#[test]
fn the_app_s_answers_read() {
    let options = proposal(&the_memo()).unwrap().options;
    let app = |index: usize, why: Option<&str>, verdict: Verdict| {
        let answer = Answer {
            option: Some(&options[index]),
            words: None,
            why,
        };
        let plan = plan(Some(Status::Decision), false, verdict, &answer).unwrap();
        sign(&plan.comment.unwrap(), SignatureRole::Owner, None)
    };
    assert!(answer_body(&Answer::default()).is_err());
    let yes = app(0, None, Verdict::Answer);
    assert_eq!(chosen(&[&yes], None), Ok("hedge-app".into()));
    // A reason is more than the option: the name has to be said, and the option's title has it.
    let reason = app(0, Some("it is time"), Verdict::Answer);
    assert_eq!(
        chosen(&[&reason], None),
        Err(NoName::Needed("it is time".into()))
    );
    assert_eq!(
        chosen(&[&reason], Some("hedge-app")),
        Ok("hedge-app".into())
    );
    let other = app(1, Some("garden-app"), Verdict::Answer);
    assert_eq!(
        chosen(&[&other], Some("garden-app")),
        Ok("garden-app".into())
    );
    // The words of the option are not the owner's: «name» is in the text of B, and is no name they gave.
    assert!(chosen(&[&other], Some("name")).is_err());
    assert_eq!(
        chosen(&[&app(2, None, Verdict::Answer)], None),
        Err(NoName::Declined)
    );
    // #972: the app writes the option before the line that discards it.
    let discarded = app(0, None, Verdict::Discard);
    for given in [None, Some("hedge-app")] {
        assert_eq!(chosen(&[&discarded], given), Err(NoName::Discarded));
    }
}

/// «A» is a word, in Italian and in English.
#[test]
fn a_sentence_that_starts_with_a_letter_chooses_nothing() {
    for body in [
        "A new name: hedge-app",
        "A me hedge-app non piace",
        "A?",
        "A/B",
        "AB",
        "Yes, hedge-app",
        "D) hedge-app",
        "c'mon, hedge-app",
        "a.m. hedge-app",
        "1: A",
        "",
        "wait, let me think",
    ] {
        for given in [None, Some("hedge-app")] {
            assert!(
                matches!(chosen(&[body], given), Err(NoName::Unreadable(_))),
                "{body}"
            );
        }
    }
}

#[test]
fn a_name_must_be_in_the_answer_whole_and_letter_for_letter() {
    let answer = "B) garden-app, please. Or example/lawn.";
    assert_eq!(
        chosen(&[answer], None),
        Err(NoName::Needed(
            "garden-app, please. Or example/lawn.".into()
        ))
    );
    for name in ["garden-app", "lawn", "please"] {
        assert_eq!(chosen(&[answer], Some(name)), Ok(name.into()));
    }
    for name in ["garden", "app", "Garden-app", "garden-app-2", "hedge-app"] {
        assert_eq!(
            chosen(&[answer], Some(name)),
            Err(NoName::NotInTheAnswer(name.into()))
        );
    }
    for (body, name) in [
        ("B, someone/garden", "garden"),
        ("B, garden/else", "garden"),
        ("B, garden.js", "garden"),
        ("B, my.garden", "garden"),
        ("B, .garden", "garden"),
        ("B\n> garden", "garden"),
        ("A, but not now", "hedge-app"),
        ("B) another name, to be written in the answers", "s"),
    ] {
        assert!(chosen(&[body], Some(name)).is_err(), "{body}");
    }
    assert_eq!(
        chosen(&["A, but call it garden"], Some("garden")),
        Ok("garden".into())
    );
}

/// Words the owner quotes, and a block of code, are not their answer; what follows them can be.
#[test]
fn a_quote_and_a_block_of_code_are_no_answer() {
    for body in ["> an example:\nA", "```\nA\n```", "~~~\nA", "> A"] {
        assert!(
            matches!(chosen(&[body], None), Err(NoName::Unreadable(_))),
            "{body}"
        );
    }
    assert!(chosen(&["```\nx\n```\nA"], None).is_ok());
    // A signature under a block left open is still a signature.
    let worker = sign("A\n\n```\nlog", SignatureRole::Worker, None);
    assert_eq!(chosen(&[&worker], None), Err(NoName::NoAnswer));
}

/// Only the owner's last comment after the memo counts, and a comment whose author is not sure stops the command, also
/// after a clear yes.
#[test]
fn whose_a_comment_is() {
    let by = |role| sign(&format!("{} A", answer_prefix()), role, Some("s-1"));
    let consultation = format!("{} A", patterns().words.consultation);
    for body in [
        by(SignatureRole::Chat),
        by(SignatureRole::Worker),
        by(SignatureRole::Orchestrator),
        consultation.clone(),
        sign(&consultation, SignatureRole::Owner, None),
        format!("**{consultation}**"),
    ] {
        assert_eq!(chosen(&[&body], None), Err(NoName::NoAnswer), "{body}");
        // It does not take away a yes given before it either.
        assert!(chosen(&["A", &body], None).is_ok(), "{body}");
    }
    let chat = by(SignatureRole::Chat);
    let visible: String = chat
        .lines()
        .filter(|line| !line.starts_with("<!--"))
        .collect::<Vec<_>>()
        .join("\n");
    for body in [
        // The owner's marker under the visible line of a worker.
        format!(
            "A\n\n{}\n{}",
            by(SignatureRole::Worker).lines().rev().nth(1).unwrap(),
            relayed("").lines().last().unwrap()
        ),
        // The marker cut, not closed, or not on the last line; two signatures in one comment.
        visible,
        chat.replace("-->", ""),
        format!("{chat}\n\nA"),
        format!("A\n\n{chat}\n."),
        format!("{chat}\n{}", relayed("").lines().last().unwrap()),
    ] {
        for bodies in [vec![body.as_str()], vec!["A", body.as_str()]] {
            assert!(
                matches!(chosen(&bodies, None), Err(NoName::Unreadable(_))),
                "{bodies:?}"
            );
        }
    }
    assert!(chosen(&["A", "hm, wait"], None).is_err());
    assert_eq!(chosen(&["A", "C"], None), Err(NoName::Declined));
    assert_eq!(chosen(&["C", "A"], None), Ok("hedge-app".into()));
}

#[test]
fn an_answer_before_the_memo_and_another_memo_after_it_are_no_answer() {
    let memo = the_memo();
    let read = answer(&[comment("A"), comment(&memo)]).unwrap();
    assert_eq!(read.1, OwnerAnswer::None);
    // The last memo asks something else: its answer is not this one's.
    let other = memo.replace(&marker("hedge", REPO), "");
    assert_eq!(
        answer(&[comment(&memo), comment(&other), comment("A")]),
        None
    );
    assert_eq!(answer(&[comment("A")]), None);
}

fn objective(line: &str) -> String {
    format!(
        "<!-- {}\nid: hedge\n{line}\n-->\n\n## Objective\n\ntext\n",
        crate::registry_marker()
    )
}

#[test]
fn a_repo_joins_the_products_that_are_there() {
    let key = registry_key("products");
    let none = crate::no_products_word();
    for (line, expected) in [
        (String::new(), REPO.to_owned()),
        (format!("{key}: {none}"), REPO.to_owned()),
        (
            format!("{key}: example/old, lib"),
            format!("example/old, example/lib, {REPO}"),
        ),
    ] {
        let body = objective(&line);
        let written = register(&body, "example", REPO).unwrap();
        let new = written.body.unwrap();
        assert_eq!(Registry::parse(&new).get(key), Some(expected.as_str()));
        assert_eq!(written.products.join(", "), expected);
        assert!(new.ends_with("## Objective\n\ntext\n"));
        // Again: nothing to write.
        assert_eq!(register(&new, "example", REPO).unwrap().body, None);
        assert_eq!(
            register(&new, "example", "Example/Hedge-App").unwrap().body,
            None
        );
    }
    assert_eq!(
        register(
            &objective(&format!("{key}: example/old, a b")),
            "example",
            REPO
        ),
        Err(NotRegistrable::Unreadable("example/old, a b".into()))
    );
    assert_eq!(
        register(&objective(&format!("{key}: a\n{key}: b")), "example", REPO),
        Err(NotRegistrable::Twice)
    );
    assert_eq!(
        register("no registry", "example", REPO),
        Err(NotRegistrable::NoRegistry)
    );
}

#[test]
fn a_repo_of_someone_else_is_refused() {
    assert_eq!(own_repo("x", "example").as_deref(), Some("example/x"));
    assert_eq!(
        own_repo("Example/x", "example").as_deref(),
        Some("example/x")
    );
    for value in [
        "someone/x",
        "",
        "a b",
        "x.git",
        "a/b/c",
        "-x",
        "https://github.com/example/x",
    ] {
        assert_eq!(own_repo(value, "example"), None, "{value}");
    }
}

#[test]
fn the_issue_s_body_has_the_spec_and_the_marker() {
    let words = SpecWords {
        goal: "goal",
        target: "target",
        change: "run it with <N>",
        constraints: "constraints",
        ownership: "ownership",
        acceptance: "acceptance",
    };
    let body = issue_body("hedge", REPO, &words);
    assert!(
        body.starts_with("```yaml\n") && body.contains("hedge\n"),
        "{body}"
    );
    assert!(body.contains(&format!("**Change:** run it with {NUMBER_TO_COME}\n")));
    assert_eq!(
        marked(&body).map(|found| (found.project, found.repo)),
        Some(("hedge".to_owned(), REPO.to_owned()))
    );
    assert!(!crate::is_irreversible(&body));
    assert_eq!(marked("no marker"), None);
}
