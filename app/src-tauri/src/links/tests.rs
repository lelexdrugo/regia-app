//! The links on a browser of paper: what the checks let through, what is asked first, and one at a time.

use std::sync::PoisonError;
use std::sync::mpsc::{Receiver, Sender, channel};

use regia_i18n::Language;

use super::*;

/// A browser of paper: it keeps the addresses it was given, and fails when it is told to.
#[derive(Default)]
pub struct Paper {
    pub opened: Mutex<Vec<String>>,
    pub fails: bool,
}

impl Paper {
    pub fn opened(&self) -> Vec<String> {
        self.opened
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Browser for Paper {
    fn open(&self, address: &WebAddress) -> Result<(), String> {
        if self.fails {
            return Err("no browser here\nat all".to_owned());
        }
        self.opened
            .lock()
            .unwrap()
            .push(address.as_str().to_owned());
        Ok(())
    }
}

/// Answers `yes` and keeps what it was asked.
pub struct Asked {
    pub yes: bool,
    pub texts: Mutex<Vec<String>>,
}

impl Asked {
    pub fn new(yes: bool) -> Arc<Asked> {
        Arc::new(Asked {
            yes,
            texts: Mutex::default(),
        })
    }

    pub fn texts(&self) -> Vec<String> {
        self.texts.lock().unwrap().clone()
    }
}

impl Confirm for Asked {
    fn confirm(&self, _title: &str, text: &str) -> bool {
        self.texts.lock().unwrap().push(text.to_owned());
        self.yes
    }

    fn tell(&self, _title: &str, _text: &str) {}
}

fn catalog() -> Catalog {
    Catalog::new(Language::En)
}

/// Each address the check writes passes the browser's own type, so the second lock never refuses what the first let
/// through; and what the browser gets is that address, with nothing in it that could end an argument.
#[test]
fn the_browser_gets_the_address_the_check_wrote() {
    for (written, address) in [
        (
            "https://GitHub.com/example/garden issues?q=a b",
            "https://github.com/example/garden%20issues?q=a%20b",
        ),
        (
            "https://github.com/example?q=\"&calc\\",
            "https://github.com/example?q=%22&calc%5C",
        ),
        (
            "https://github.com/example#`{|}^'\\",
            "https://github.com/example#%60%7B%7C%7D%5E'%5C",
        ),
        (" https://github.com/a\tb\n", "https://github.com/ab"),
    ] {
        let paper = Arc::new(Paper::default());
        let links = Links::new(paper.clone());
        let no = Asked::new(false);
        assert_eq!(
            links.open(written, no.as_ref(), &catalog()),
            LinkOutcome::Opened,
            "{written}"
        );
        assert_eq!(paper.opened(), [address], "{written}");
        assert!(no.texts().is_empty(), "{written}: github.com asks nothing");
    }
}

/// Whatever could pass for github.com is asked about, with its own host first and the whole address after it.
#[test]
fn another_host_is_asked_about_with_its_host_and_the_whole_address() {
    let long = format!("https://example.invalid/{}", "a".repeat(1_900));
    for (written, host) in [
        (long.as_str(), "example.invalid"),
        (
            "https://github.com.example.invalid/",
            "github.com.example.invalid",
        ),
        ("https://gist.github.com/x", "gist.github.com"),
        ("https://github.com:8443/x", "github.com"),
        ("https://g\u{456}thub.com/x", "xn--gthub-n2e.com"),
    ] {
        let paper = Arc::new(Paper::default());
        let links = Links::new(paper.clone());
        let LinkTarget::External { url, .. } = check_link(written) else {
            panic!("{written}")
        };
        let no = Asked::new(false);
        assert_eq!(
            links.open(written, no.as_ref(), &catalog()),
            LinkOutcome::Declined
        );
        assert!(paper.opened().is_empty(), "{written}: a no opens nothing");
        let asked = no.texts().concat();
        let (at_host, at_url) = (asked.find(host), asked.find(&url));
        assert!(at_host.is_some() && at_host < at_url, "{asked}");

        let yes = Asked::new(true);
        assert_eq!(
            links.open(written, yes.as_ref(), &catalog()),
            LinkOutcome::Opened
        );
        assert_eq!(paper.opened(), [url], "{written}");
    }
}

#[test]
fn a_browser_that_does_not_open_is_said_on_one_line() {
    let links = Links::new(Arc::new(Paper {
        fails: true,
        ..Paper::default()
    }));
    assert_eq!(
        links.open(
            "https://github.com/x",
            Asked::new(true).as_ref(),
            &catalog()
        ),
        LinkOutcome::Failed {
            reason: "no browser here at all".to_owned()
        }
    );
}

/// Says that it is asking, then waits to be told.
struct Waiting {
    asking: Mutex<Sender<()>>,
    answer: Mutex<Receiver<bool>>,
}

impl Confirm for Waiting {
    fn confirm(&self, _title: &str, _text: &str) -> bool {
        self.asking.lock().unwrap().send(()).unwrap();
        self.answer.lock().unwrap().recv().unwrap()
    }

    fn tell(&self, _title: &str, _text: &str) {}
}

/// While a question waits, no other link opens or asks, not even one of github.com; after its answer one does.
#[test]
fn one_link_at_a_time() {
    let paper = Arc::new(Paper::default());
    let links = Links::new(paper.clone());
    let ((asking, asked), (say, answer)) = (channel(), channel());
    let waiting = Waiting {
        asking: Mutex::new(asking),
        answer: Mutex::new(answer),
    };
    std::thread::scope(|scope| {
        let first = scope.spawn(|| links.open("https://example.invalid/", &waiting, &catalog()));
        asked.recv().unwrap();
        let none = Asked::new(true);
        for other in ["https://example.invalid/2", "https://github.com/x"] {
            assert!(
                matches!(
                    links.open(other, none.as_ref(), &catalog()),
                    LinkOutcome::Failed { .. }
                ),
                "{other}"
            );
        }
        assert!(none.texts().is_empty() && paper.opened().is_empty());
        say.send(true).unwrap();
        assert_eq!(first.join().unwrap(), LinkOutcome::Opened);
    });
    let after = links.open(
        "https://github.com/x",
        Asked::new(false).as_ref(),
        &catalog(),
    );
    assert_eq!(after, LinkOutcome::Opened);
    assert_eq!(
        paper.opened(),
        ["https://example.invalid/", "https://github.com/x"]
    );
}

/// An encoded address leaves here as it is written, and the window's own point doubles its `%` once where GTK reads them
/// (#1002): doubled here too, a `%20` would be seen as `%%20`. What the browser gets is never touched.
#[test]
fn an_encoded_address_is_doubled_once_for_the_system_s_window() {
    let paper = Arc::new(Paper::default());
    let links = Links::new(paper.clone());
    let yes = Asked::new(true);
    let url = "https://example.invalid/a%20b%n%s";
    assert_eq!(
        links.open(url, yes.as_ref(), &catalog()),
        LinkOutcome::Opened
    );
    let asked = yes.texts().concat();
    assert!(asked.contains(url), "{asked}");
    let held = if cfg!(target_os = "linux") {
        "https://example.invalid/a%%20b%%n%%s"
    } else {
        url
    };
    let window = crate::dialog::as_rfd_takes_it(&asked);
    assert!(window.contains(held), "{window}");
    assert_eq!(paper.opened(), [url]);
}
