use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;

use anyhow::Result;

use nj::term::socket::{self, Server};
use nj::term::system_clipboard::SystemClipboard;
use nj::term::system_opener::SystemOpener;
use nj::term::terminal::{self, Terminal};
use nj::term::{event_loop, launch};

fn main() -> Result<ExitCode> {
    terminal::install_panic_hook();
    // Before the terminal: from here on a signal ends the editor in order,
    // and the terminal is never left as `Terminal::enter` set it.
    let signals = event_loop::signals()?;
    let args = launch::args(std::env::args().skip(1))?;
    let pipe = (!io::stdin().is_terminal()).then(|| io::stdin().lock());
    let start = launch::start(&args, pipe)?;

    let mut downstream: Box<dyn Write> = match terminal::claim_stdout()? {
        Some(pipe) => Box::new(pipe),
        None => Box::new(io::sink()),
    };
    let term = Terminal::enter()?;
    let mut server = Server::new();
    let size = server.frame_size(event_loop::terminal_size()?);
    let mut app = start
        .app(size)
        .with_desktop(SystemClipboard::new())
        .with_opener(SystemOpener);
    if !term.keyboard_enhanced {
        app.say("Legacy keyboard: some combinations are unavailable");
    }
    // Held until the editor is done, so the socket's file goes with it.
    let _listener = match &args.socket {
        Some(path) => Some(socket::listen(path, app.sender())?),
        None => None,
    };

    // The terminal is restored before anything else is printed, or it would
    // land on the alternate screen and vanish with it.
    let result = event_loop::run(&mut app, &mut io::stdout(), &mut server, signals);
    drop(term);
    result?;

    let code = launch::conclude(&app, &mut downstream)?;
    // The process is ending and its memory goes with it. Freeing a large
    // text and its syntax tree piece by piece first only delays the exit.
    std::mem::forget(app);
    Ok(ExitCode::from(code))
}
