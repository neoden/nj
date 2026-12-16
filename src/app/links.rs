//! Opening the links of the page of the preview. The application does not
//! open anything itself: it is given an opener from outside, as it is
//! given the desktop's clipboard. What it decides is which addresses may
//! be handed to the opener at all.

use anyhow::Result;

use super::App;
use super::job::Report;

/// What is left once an address has been handed over: waiting for how the
/// program that opens it ends. It is run on a worker, since the program
/// may run as long as a browser does. An error is what the program ended
/// with, if it failed.
pub type Ending = Box<dyn FnOnce() -> Result<()> + Send>;

/// Whatever opens an address outside the editor: the desktop's browser or
/// mail program. A test can stand in for the desktop.
pub trait Opener {
    /// Hands the address over and returns at once, with what is left to
    /// wait for. An error here is one of handing it over: the program
    /// could not be started.
    fn open(&mut self, address: &str) -> Result<Ending>;
}

/// The starts of the addresses that are opened. The document may be
/// someone else's, and the desktop's opener runs whatever a file or a
/// scheme is bound to. So the web and mail are opened, and nothing else
/// is: not `file:`, not a path, not a place in the same document.
const OPENED: [&str; 3] = ["http://", "https://", "mailto:"];

fn may_open(address: &str) -> bool {
    OPENED.iter().any(|start| {
        address
            .get(..start.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(start))
    })
}

/// The name of a heading as a link may spell it after `#`: each `%XX` is
/// the byte with that number, as a browser's address bar writes letters
/// that are not Latin. A `%` with no two hex digits after it is itself.
fn unescaped(name: &str) -> String {
    let bytes = name.as_bytes();
    let mut plain = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let escaped = bytes
            .get(at + 1..at + 3)
            .filter(|hex| bytes[at] == b'%' && hex.iter().all(u8::is_ascii_hexdigit))
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escaped {
            Some(byte) => {
                plain.push(byte);
                at += 3;
            }
            None => {
                plain.push(bytes[at]);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&plain).into_owned()
}

impl App {
    /// Puts the desktop's opener behind the links of the preview. Left out
    /// by default, so that tests never open anything for real unless they
    /// hand in an opener of their own.
    pub fn with_opener(mut self, opener: impl Opener + 'static) -> Self {
        self.opener = Some(Box::new(opener));
        self
    }

    /// Follows a link of the page. An address that starts with `#` names
    /// a heading of the same document: the reader scrolls to it, and
    /// nothing is handed to the opener. Any other address is opened.
    pub(super) fn follow_link(&mut self, address: &str) {
        let Some(name) = address.strip_prefix('#') else {
            self.open_link(address);
            return;
        };
        let Some(reader) = &mut self.reader else {
            return;
        };
        if !reader.go_to(&unescaped(name)) {
            self.say(format!("No heading: {address}"));
        }
    }

    /// Opens the address of a link, if it is one that is opened. An
    /// address that is not is named in a message and nothing is run. How
    /// the program that opens it ends is waited for on a worker; if it
    /// fails, that is said when it is known.
    fn open_link(&mut self, address: &str) {
        if !may_open(address) {
            self.say(format!("Not opened: {address}"));
            return;
        }
        let Some(opener) = &mut self.opener else {
            return;
        };
        match opener.open(address) {
            Ok(ending) => {
                self.jobs.spawn(move |worker| {
                    if let Err(error) = ending() {
                        worker.report(Report::Said(format!("{error:#}")));
                    }
                });
            }
            Err(error) => self.say(format!("{error:#}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use anyhow::bail;

    use super::*;
    use crate::app::command::{File, ProgramCommand, ReaderCommand};
    use crate::buffer::Buffer;
    use crate::text::Text;

    #[test]
    fn the_web_and_mail_are_opened_and_nothing_else() {
        assert!(may_open("http://example.com"));
        assert!(may_open("https://example.com/a?b#c"));
        assert!(may_open("HTTPS://EXAMPLE.COM"));
        assert!(may_open("mailto:someone@example.com"));

        assert!(!may_open("file:///etc/passwd"));
        assert!(!may_open("../README.md"));
        assert!(!may_open("#section"));
        assert!(!may_open("javascript:alert(1)"));
        assert!(!may_open("ftp://example.com"));
        // Not the scheme, only a path that starts like it.
        assert!(!may_open("http"));
        assert!(!may_open("https:/example.com"));
        assert!(!may_open(""));
        // A character of several bytes where the scheme would end.
        assert!(!may_open("httpё://x"));
    }

    #[test]
    fn a_name_with_escaped_bytes_is_read_as_its_letters() {
        assert_eq!(unescaped("plain-name_1"), "plain-name_1");
        assert_eq!(unescaped("%D1%82%D0%B0%D0%BC-a"), "там-a");
        assert_eq!(unescaped("a%20b"), "a b");
        // Not an escape: too short, or not hex.
        assert_eq!(unescaped("100%"), "100%");
        assert_eq!(unescaped("%4"), "%4");
        assert_eq!(unescaped("%zz%+1"), "%zz%+1");
    }

    /// Starts every address, and every one fails as a program would that
    /// has nothing to open it with.
    struct Failing;

    impl Opener for Failing {
        fn open(&mut self, address: &str) -> Result<Ending> {
            let address = address.to_owned();
            Ok(Box::new(move || bail!("nothing opens {address}")))
        }
    }

    /// The program that opens a link may fail after it has started. That
    /// is known only later, on a worker, and is said then.
    #[test]
    fn an_opener_that_fails_after_it_started_is_heard_of() {
        let buffer = Buffer::from_text(Text::from_str("[x](mailto:a@b)\n"));
        let mut app = App::new(buffer).with_opener(Failing);
        app.execute(ProgramCommand::File(File::SetLanguage("Markdown".into())));
        app.resize(40, 5);
        app.execute(ProgramCommand::Preview);
        app.execute(ReaderCommand::NextLabels);
        app.execute(ReaderCommand::PickLink('a'));
        app.execute(ReaderCommand::OpenLink);
        app.finish_jobs();
        assert_eq!(app.message.as_deref(), Some("nothing opens mailto:a@b"));
    }
}
