//! The desktop's own way of opening an address: `xdg-open`, which hands it
//! to the browser or the mail program the desktop is set up with.

use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

use crate::app::links::{Ending, Opener};

/// The program run with the address as its one argument.
const PROGRAM: &str = "xdg-open";

pub struct SystemOpener;

impl Opener for SystemOpener {
    /// Starts the program and does not wait for it: it may take as long as
    /// a browser takes to start. It gets none of the editor's terminal,
    /// which is in raw mode and is the editor's to draw on. Waiting for it
    /// is what is returned, so that it does not stay behind as a zombie
    /// and so that a failure is heard of: no program for `mailto:`, no
    /// display.
    fn open(&mut self, address: &str) -> Result<Ending> {
        let mut child = Command::new(PROGRAM)
            .arg(address)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .with_context(|| format!("cannot run {PROGRAM}"))?;
        let address = address.to_owned();
        Ok(Box::new(move || {
            let status = child.wait()?;
            if !status.success() {
                bail!("{PROGRAM} could not open {address}: {status}");
            }
            Ok(())
        }))
    }
}
