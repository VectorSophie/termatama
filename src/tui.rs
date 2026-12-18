//! Terminal view of the 32x16 LCD.
//!
//! Drawing the LCD into a cell frame buffer is app code; terminal session
//! handling (raw mode, alternate screen, cursor, restore on drop and on
//! panic) and differential output come from `vcts-ttylib`.

use std::io::{self, Stdout, Write, stdout};

use vcts_ttylib::output::Renderer;
use vcts_ttylib::session::crossterm_backend::{self, CrosstermBackend};
use vcts_ttylib::session::{Session, SessionOptions, install_panic_hook};
use vcts_ttylib::{Color, ColorMode, FrameBuffer};

/// LCD width in pixels.
pub const LCD_WIDTH: usize = 32;
/// LCD height in pixels.
pub const LCD_HEIGHT: usize = 16;
/// One LCD frame: `true` = pixel on.
pub type Lcd = [[bool; LCD_WIDTH]; LCD_HEIGHT];

/// Size of the drawn view in terminal cells (LCD plus a one-cell border).
pub const VIEW_COLS: u16 = LCD_WIDTH as u16 + 2;
/// Size of the drawn view in terminal rows.
pub const VIEW_ROWS: u16 = LCD_HEIGHT as u16 + 2;

const ON: char = '█';
const OFF: char = ' ';

/// Draw the bordered LCD into `fb` at the top-left corner.
pub fn draw_lcd(fb: &mut FrameBuffer, lcd: &Lcd) {
    let d = Color::Default;
    let right = VIEW_COLS as i32 - 1;
    let bottom = VIEW_ROWS as i32 - 1;
    fb.put_char(0, 0, '┌', d, d);
    fb.put_char(right, 0, '┐', d, d);
    fb.put_char(0, bottom, '└', d, d);
    fb.put_char(right, bottom, '┘', d, d);
    for x in 1..right {
        fb.put_char(x, 0, '─', d, d);
        fb.put_char(x, bottom, '─', d, d);
    }
    for (y, row) in lcd.iter().enumerate() {
        let y = y as i32 + 1;
        fb.put_char(0, y, '│', d, d);
        for (x, &pixel) in row.iter().enumerate() {
            fb.put_char(x as i32 + 1, y, if pixel { ON } else { OFF }, d, d);
        }
        fb.put_char(right, y, '│', d, d);
    }
}

/// Frame buffer plus differential renderer, independent of the real
/// terminal (used by [`TuiRenderer`] and by tests).
#[derive(Debug)]
pub struct LcdView {
    fb: FrameBuffer,
    renderer: Renderer,
}

impl Default for LcdView {
    fn default() -> Self {
        Self::new()
    }
}

impl LcdView {
    /// A view whose first presented frame is a full redraw.
    pub fn new() -> Self {
        Self {
            fb: FrameBuffer::new(VIEW_COLS, VIEW_ROWS),
            // The LCD is monochrome: no colour sequences are needed.
            renderer: Renderer::new(ColorMode::NoColor),
        }
    }

    /// Draw `lcd` into the frame buffer.
    pub fn draw(&mut self, lcd: &Lcd) {
        draw_lcd(&mut self.fb, lcd);
    }

    /// The current frame.
    pub fn frame(&self) -> &FrameBuffer {
        &self.fb
    }

    /// Write what changed since the last presented frame to `w` (nothing if
    /// the LCD did not change).
    pub fn present<W: Write>(&mut self, w: &mut W) -> io::Result<()> {
        self.renderer.present(&self.fb, w).map(|_| ())
    }

    /// Force a full redraw on the next [`present`](Self::present).
    pub fn invalidate(&mut self) {
        self.renderer.invalidate();
    }
}

/// Full-screen terminal renderer for the LCD. The terminal is restored when
/// this is dropped, and by a panic hook if the program panics.
pub struct TuiRenderer {
    view: LcdView,
    stdout: Stdout,
    _session: Session<CrosstermBackend>,
}

impl TuiRenderer {
    pub fn new() -> io::Result<Self> {
        install_panic_hook(crossterm_backend::restore_if_active);
        let session = crossterm_backend::enter(SessionOptions::fullscreen())?;
        Ok(Self {
            view: LcdView::new(),
            stdout: stdout(),
            _session: session,
        })
    }

    pub fn render(&mut self, lcd: &Lcd) -> io::Result<()> {
        self.view.draw(lcd);
        self.view.present(&mut self.stdout)
    }

    /// Repaint everything on the next frame (after a terminal resize).
    pub fn invalidate(&mut self) {
        self.view.invalidate();
    }
}
