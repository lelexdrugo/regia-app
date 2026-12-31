//! The system's browser, on an address the owner asked for (threat model §3.6, rule 1, and §3.7, point 6). The one value
//! it takes is a [`WebAddress`], never a text: no option, no shell, and no command line composed here.
//!
//! - **Windows**: the system call `ShellExecuteExW`, which hands the address to the browser the user chose. No program is
//!   started by name, so there is none to find or to pin. The system fills in the command the browser registered, often
//!   `"…\browser.exe" "%1"`: that is why a [`WebAddress`] has no space, quote or backslash.
//! - **macOS**: `open <address>`. **Linux**: `xdg-open <address>`. Each is found and pinned as the other programs are
//!   ([`Program::Browser`]), gets the variables of the desktop, and starts on its own: the browser outlives the call and
//!   the app.
//!
//! Opened means that the system took the address: what the browser does with it is not known here.

#[cfg(any(not(windows), test))]
use std::path::Path;
use std::process::ExitStatus;
#[cfg(any(not(windows), test))]
use std::thread;
use std::time::Duration;
#[cfg(any(not(windows), test))]
use std::time::Instant;

#[cfg(any(not(windows), test))]
use crate::{Args, Pin, neutral_folder};
use crate::{ExecError, Program, WebAddress};

/// Why the browser did not open. None of them repeats the address.
#[derive(Debug, thiserror::Error)]
pub enum BrowserError {
    /// The opener is not on this machine, or did not start.
    #[error(transparent)]
    Exec(#[from] ExecError),
    /// The opener ended with a failure: for `xdg-open`, 3 is a tool it did not find and 4 an action that failed.
    #[error("{program} did not open the address ({status})")]
    Opener {
        program: Program,
        status: ExitStatus,
    },
    #[error("the system did not open the address: {0}")]
    System(#[source] std::io::Error),
    #[error("the system did not answer within {} s", .0.as_secs())]
    Late(Duration),
}

/// How long the opener may take to say that it failed. One that is still there after this is open: `xdg-open` stays for
/// as long as a browser that it started itself.
#[cfg(not(windows))]
const SETTLED: Duration = Duration::from_secs(3);
#[cfg(any(not(windows), test))]
const TICK: Duration = Duration::from_millis(20);

/// Neither what the opener prints nor what the browser does after it is kept: it can say which pages were open.
#[cfg(any(not(windows), test))]
const NOWHERE: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };

/// Opens `address` in the browser the system would use.
///
/// # Errors
///
/// When the system did not take it: see [`BrowserError`].
#[cfg(windows)]
pub fn open(address: &WebAddress) -> Result<(), BrowserError> {
    windows::open(address.clone())
}

/// Opens `address` in the browser the system would use.
///
/// # Errors
///
/// When the system did not take it: see [`BrowserError`].
#[cfg(not(windows))]
pub fn open(address: &WebAddress) -> Result<(), BrowserError> {
    start(&Pin::resolve(Program::Browser)?, address, SETTLED)
}

/// The opener at `pin` on `address`, on its own, in the user's home, with no input and its output thrown away: an error when
/// it did not start, or when it ended with a failure before `settled`. Windows builds it for the tests alone.
#[cfg(any(not(windows), test))]
fn start(pin: &Pin, address: &WebAddress, settled: Duration) -> Result<(), BrowserError> {
    let nowhere = Path::new(NOWHERE);
    let mut opener = pin
        .launch(Args::new().value(address), &neutral_folder())
        .detach(nowhere, nowhere)?;
    let started = Instant::now();
    while started.elapsed() < settled {
        match opener.try_wait()? {
            Some(status) if status.success() => return Ok(()),
            Some(status) => {
                return Err(BrowserError::Opener {
                    program: pin.program(),
                    status,
                });
            }
            None => thread::sleep(TICK),
        }
    }
    // Open, and still there: this thread only reaps it when it ends, and never ends it. Without the thread it is not reaped
    // until the app ends, and the browser is open all the same.
    let _ = thread::Builder::new().spawn(move || {
        let _ = opener.wait();
    });
    Ok(())
}

#[cfg(windows)]
mod windows {
    use std::ffi::OsStr;
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use windows_sys::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
    };
    use windows_sys::Win32::UI::Shell::{
        SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    use super::BrowserError;
    use crate::{WebAddress, neutral_folder};

    /// How long the shell may take. Past it the caller goes on, and the thread that asked is left to end by itself.
    const LIMIT: Duration = Duration::from_secs(30);

    pub fn open(address: WebAddress) -> Result<(), BrowserError> {
        let (sent, received) = mpsc::channel();
        thread::spawn(move || {
            let _ = sent.send(shell_open(&address));
        });
        received
            .recv_timeout(LIMIT)
            .map_err(|_| BrowserError::Late(LIMIT))?
            .map_err(BrowserError::System)
    }

    /// Asks the shell to open `address`. On a thread of its own: the shell may hand it to a component that needs COM in a
    /// single-threaded apartment, so that is how COM starts here, as the function's documentation asks. No error window of
    /// the shell's: the app says what happened. The browser starts in the user's home, never in the app's folder.
    fn shell_open(address: &WebAddress) -> io::Result<()> {
        let wide = |text: &OsStr| text.encode_wide().chain([0]).collect::<Vec<u16>>();
        let verb = wide(OsStr::new("open"));
        let file = wide(OsStr::new(address.as_str()));
        let folder = wide(neutral_folder().as_os_str());
        let mut info = SHELLEXECUTEINFOW {
            cbSize: u32::try_from(size_of::<SHELLEXECUTEINFOW>()).expect("a small struct"),
            fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
            lpVerb: verb.as_ptr(),
            lpFile: file.as_ptr(),
            lpDirectory: folder.as_ptr(),
            nShow: SW_SHOWNORMAL,
            ..Default::default()
        };
        let apartment = (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).cast_unsigned();
        // SAFETY: the three texts end with a zero and outlive the call; the rest of the structure is zero, which the call
        // reads as absent. COM is left only if this thread entered it.
        unsafe {
            let entered = CoInitializeEx(ptr::null(), apartment) >= 0;
            let done = ShellExecuteExW(&raw mut info) != 0;
            let error = io::Error::last_os_error();
            if entered {
                CoUninitialize();
            }
            if done { Ok(()) } else { Err(error) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address() -> WebAddress {
        WebAddress::parse("https://github.com/example/garden?q=a&b=(c)").unwrap()
    }

    /// This test binary, which takes the address as the name of a test it does not have and ends well.
    fn willing() -> Pin {
        Pin::at(Program::Browser, &std::env::current_exe().unwrap()).unwrap()
    }

    /// The address is the whole argv: one token as it is, no option and no word around it.
    #[test]
    fn the_opener_gets_the_address_and_nothing_else() {
        let args = Args::new().value(&address());
        let tokens: Vec<_> = args.tokens().collect();
        assert_eq!(tokens, ["https://github.com/example/garden?q=a&b=(c)"]);
    }

    #[test]
    fn an_opener_that_ended_well_or_is_still_there_has_opened() {
        start(&willing(), &address(), Duration::from_secs(60)).expect("ended well");
        start(&willing(), &address(), Duration::ZERO).expect("still there");
    }

    /// `git` stands in for an opener that fails: an address is none of its commands. The error says the program and how it
    /// ended, and never the address, which would end up in a log.
    #[test]
    fn an_opener_that_fails_is_said_without_the_address() {
        let git = Pin::resolve(Program::Git).expect("git, which the repo's tests need");
        let failing = Pin::at(Program::Browser, git.path()).unwrap();
        let error = start(&failing, &address(), Duration::from_secs(60)).unwrap_err();
        assert!(
            matches!(&error, BrowserError::Opener { program: Program::Browser, status } if !status.success()),
            "{error:?}"
        );
        let text = error.to_string();
        assert!(
            text.contains("browser") && !text.contains("garden"),
            "{text}"
        );
    }

    /// Off Windows a machine may have no opener: the error says the program and the variable that names one.
    #[test]
    fn a_missing_opener_is_said() {
        let nowhere = crate::Search::from_parts(None, Vec::new(), &[]);
        let error = BrowserError::from(Pin::search(Program::Browser, &nowhere).unwrap_err());
        assert!(
            error.to_string().contains(&Program::Browser.env_name()),
            "{error}"
        );
    }
}
