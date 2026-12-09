//! A frame on its way out: the application draws itself on a grid, and
//! the renderer sends what changed since the frame before.

use std::io::Write;

use anyhow::Result;
use crossterm::queue;
use crossterm::terminal::{Clear, ClearType};

use super::paint;
use crate::app::App;
use crate::canvas::grid::Grid;

/// Holds the frame last sent, so that the next one costs only its difference.
/// Two grids trade places every frame; nothing is allocated between resizes.
#[derive(Debug)]
pub struct Renderer {
    previous: Option<Grid>,
    scratch: Grid,
}

impl Renderer {
    pub fn new() -> Self {
        Self {
            previous: None,
            scratch: Grid::new(0, 0),
        }
    }

    /// Draws a frame of `width` by `height` cells. A change of size throws
    /// the previous frame away, since nothing on it is where it was, and
    /// clears the terminal, since the frame may now cover less of it.
    pub fn draw(
        &mut self,
        out: &mut impl Write,
        app: &App,
        (width, height): (usize, usize),
    ) -> Result<()> {
        if self.scratch.width() != width || self.scratch.height() != height {
            self.scratch = Grid::new(width, height);
            self.previous = None;
            queue!(out, Clear(ClearType::All))?;
        }
        self.scratch.clear();
        app.draw(&mut self.scratch);
        paint::paint(out, &self.scratch, self.previous.as_ref())?;

        let spare = self
            .previous
            .take()
            .unwrap_or_else(|| Grid::new(width, height));
        self.previous = Some(std::mem::replace(&mut self.scratch, spare));
        Ok(())
    }
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::super::paint::visible;
    use super::*;
    use crate::buffer::Buffer;
    use crate::editor::Command as EditorCommand;
    use crate::text::Text;

    #[test]
    fn a_frame_after_a_keystroke_costs_its_difference() {
        let mut app = App::new(Buffer::from_text(Text::from_str("hello\n")));
        app.resize(80, 5);
        let mut renderer = Renderer::new();
        let mut first = Vec::new();
        renderer.draw(&mut first, &app, (80, 5)).unwrap();
        assert!(visible(&first).contains("1 hello"));

        app.execute(EditorCommand::Type("H".to_owned()));
        let mut second = Vec::new();
        renderer.draw(&mut second, &app, (80, 5)).unwrap();

        // Only the cells that changed: the second `l` landed where an `l`
        // already was, so it is not among them. The status bar follows suit:
        // the modified mark pushes the name over, and the column advances.
        assert_eq!(visible(&second), "Hhelo[scratch]*2");
    }
}
