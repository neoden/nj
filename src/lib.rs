//! The editor as a library. `main.rs` is only the process around it: without
//! this split the module tree would belong to the binary, and an integration
//! test could not reach any of it.
//!
//! Five layers, each using only its own and those below:
//! `text` — a buffer's contents and positions in it, nothing about files or
//! screens; `buffer` — an open file with its history; `editor` — the
//! cursors in a buffer and what an edit does to the text; `app` — panels,
//! files, keys, the one boundary; `term` — the terminal and the process
//! around the application. Two more stand beside them, below the editor:
//! `form` — the description of a form, which the editor writes and the
//! application shows; `canvas` — the grid of cells a frame is drawn on.
//! One stands beside the editor, on the same layers below: `preview` — a
//! buffer shown as a page to read, which the application puts on the
//! screen in the editor's place.

// A test comparing hits to `[0..1]` means exactly that array.
#![cfg_attr(test, allow(clippy::single_range_in_vec_init))]

/// The unit tests count allocations as the scenario tests do, so that the
/// sandbox's own tests can state a limit.
#[cfg(all(test, debug_assertions))]
#[global_allocator]
static ALLOCATOR: term::meter::Counting = term::meter::Counting;

pub mod app;
pub mod buffer;
pub mod canvas;
pub mod editor;
pub mod form;
pub mod preview;
pub mod term;
pub mod text;
