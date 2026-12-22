//! Zero-steady-state-allocation double-buffered screen surface and minimal-diff ANSI emitter.

/// Maximum permitted terminal surface width in columns (bounds buffer memory).
pub const MAX_SURFACE_COLS: u16 = 512;
/// Maximum permitted terminal surface height in rows (bounds buffer memory).
pub const MAX_SURFACE_ROWS: u16 = 256;
const BYTES_PER_CELL_CAP: usize = 40;

/// Terminal foreground or background color specification.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub enum Color {
    /// Inherit the user's native terminal palette color.
    #[default]
    Default,
    /// Standard 16-color ANSI palette entry (`0..=15`) honoring the terminal theme.
    Ansi(u8),
    /// Standard 256-color ANSI palette entry (`0..=255`).
    Indexed(u8),
}

/// Character cell visual attributes.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct Style {
    /// Foreground color.
    pub fg: Color,
    /// Background color.
    pub bg: Color,
    /// Bold weight attribute.
    pub bold: bool,
    /// Dim/faint intensity attribute.
    pub dim: bool,
    /// Reverse-video attribute swapping foreground and background.
    pub reverse: bool,
}

impl Style {
    /// Creates a plain style inheriting terminal defaults.
    #[inline]
    pub const fn plain() -> Self {
        Self {
            fg: Color::Default,
            bg: Color::Default,
            bold: false,
            dim: false,
            reverse: false,
        }
    }

    /// Returns a style with the given foreground color.
    #[inline]
    pub const fn with_fg(mut self, fg: Color) -> Self {
        self.fg = fg;
        self
    }

    /// Returns a style with the given background color.
    #[inline]
    pub const fn with_bg(mut self, bg: Color) -> Self {
        self.bg = bg;
        self
    }

    /// Returns a style with bold enabled.
    #[inline]
    pub const fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    /// Returns a style with dim enabled.
    #[inline]
    pub const fn dim(mut self) -> Self {
        self.dim = true;
        self
    }

    /// Returns a style with reverse video enabled.
    #[inline]
    pub const fn reverse(mut self) -> Self {
        self.reverse = true;
        self
    }
}

/// Single character cell stored in the screen surface.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct Cell {
    /// Unicode scalar value drawn at this terminal cell.
    pub ch: char,
    /// Visual style applied to this cell.
    pub style: Style,
}

impl Default for Cell {
    #[inline]
    fn default() -> Self {
        Self {
            ch: ' ',
            style: Style::plain(),
        }
    }
}

/// Reusable double-buffered terminal surface performing zero steady-state heap allocations.
pub struct ScreenBuffer {
    width: u16,
    height: u16,
    front: Vec<Cell>,
    back: Vec<Cell>,
    out: Vec<u8>,
    force_full: bool,
}

impl ScreenBuffer {
    /// Allocates persistent front/back grids and output buffer clamped to bounded dimensions.
    pub fn new(width: u16, height: u16) -> Self {
        let w = width.clamp(1, MAX_SURFACE_COLS);
        let h = height.clamp(1, MAX_SURFACE_ROWS);
        let cap = (w as usize).saturating_mul(h as usize);
        let out_cap = cap.saturating_mul(BYTES_PER_CELL_CAP).max(8192);
        Self {
            width: w,
            height: h,
            front: vec![Cell::default(); cap],
            back: vec![Cell::default(); cap],
            out: Vec::with_capacity(out_cap),
            force_full: true,
        }
    }

    /// Returns surface width in terminal columns.
    #[inline]
    pub const fn width(&self) -> u16 {
        self.width
    }

    /// Returns surface height in terminal rows.
    #[inline]
    pub const fn height(&self) -> u16 {
        self.height
    }

    /// Resizes buffers only when clamped dimensions change and pre-reserves worst-case output.
    pub fn resize(&mut self, width: u16, height: u16) {
        let w = width.clamp(1, MAX_SURFACE_COLS);
        let h = height.clamp(1, MAX_SURFACE_ROWS);
        if self.width == w && self.height == h {
            return;
        }
        self.width = w;
        self.height = h;
        let len = (w as usize).saturating_mul(h as usize);
        self.front.resize(len, Cell::default());
        self.back.resize(len, Cell::default());
        self.front.fill(Cell::default());
        self.back.fill(Cell::default());
        self.out.clear();
        let needed_out = len.saturating_mul(BYTES_PER_CELL_CAP).max(8192);
        if self.out.capacity() < needed_out {
            self.out.reserve(needed_out);
        }
        self.force_full = true;
    }

    /// Forces the next diff pass to emit every cell (used on full redraws or single-frame dumps).
    #[inline]
    pub fn invalidate(&mut self) {
        self.force_full = true;
    }

    /// Clears the back buffer in place with `style` without allocating.
    #[inline]
    pub fn clear(&mut self, style: Style) {
        self.back.fill(Cell { ch: ' ', style });
    }

    /// Writes a single cell if `(x, y)` lies inside the viewport.
    #[inline]
    pub fn put(&mut self, x: u16, y: u16, ch: char, style: Style) {
        if x < self.width && y < self.height {
            let idx = (y as usize) * (self.width as usize) + (x as usize);
            self.back[idx] = Cell { ch, style };
        }
    }

    /// Reads the back-buffer cell at `(x, y)` for inspection or testing.
    #[inline]
    pub fn back_cell(&self, x: u16, y: u16) -> Option<Cell> {
        if x < self.width && y < self.height {
            Some(self.back[(y as usize) * (self.width as usize) + (x as usize)])
        } else {
            None
        }
    }

    /// Fills a rectangular region with `ch` and `style`.
    pub fn fill_rect(&mut self, x: u16, y: u16, w: u16, h: u16, ch: char, style: Style) {
        let x_end = x.saturating_add(w).min(self.width);
        let y_end = y.saturating_add(h).min(self.height);
        for row in y..y_end {
            let base = (row as usize) * (self.width as usize);
            for col in x..x_end {
                self.back[base + col as usize] = Cell { ch, style };
            }
        }
    }

    /// Writes `text` starting at `(x, y)` clamped to `max_cols` without heap allocation.
    pub fn write_str(&mut self, x: u16, y: u16, max_cols: u16, text: &str, style: Style) {
        if y >= self.height || x >= self.width || max_cols == 0 {
            return;
        }
        let limit = x.saturating_add(max_cols).min(self.width);
        for (col, ch) in (x..limit).zip(text.chars()) {
            self.put(col, y, ch, style);
        }
    }

    /// Draws a box border (rounded Unicode or ASCII) with an optional title.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_box(
        &mut self,
        x: u16,
        y: u16,
        w: u16,
        h: u16,
        title: &str,
        border_style: Style,
        title_style: Style,
        ascii: bool,
    ) {
        if w < 2 || h < 2 {
            return;
        }
        let (tl, tr, bl, br, hz, vt) = if ascii {
            ('+', '+', '+', '+', '-', '|')
        } else {
            ('╭', '╮', '╰', '╯', '─', '│')
        };
        self.put(x, y, tl, border_style);
        self.put(x + w - 1, y, tr, border_style);
        self.put(x, y + h - 1, bl, border_style);
        self.put(x + w - 1, y + h - 1, br, border_style);

        for cx in (x + 1)..(x + w - 1) {
            self.put(cx, y, hz, border_style);
            self.put(cx, y + h - 1, hz, border_style);
        }
        for cy in (y + 1)..(y + h - 1) {
            self.put(x, cy, vt, border_style);
            self.put(x + w - 1, cy, vt, border_style);
        }

        if !title.is_empty() && w > 4 {
            let max_title = w - 4;
            self.put(x + 1, y, ' ', title_style);
            self.write_str(x + 2, y, max_title, title, title_style);
            let used = (title.chars().count().min(max_title as usize)) as u16;
            if x + 2 + used < x + w - 1 {
                self.put(x + 2 + used, y, ' ', title_style);
            }
        }
    }

    /// Diffs `back` against `front`, emits minimal ANSI escape bytes into internal `out`, and swaps.
    pub fn diff_into_output(&mut self) -> &[u8] {
        self.out.clear();
        let w = self.width as usize;
        let h = self.height as usize;
        let full = self.force_full;
        self.force_full = false;

        let mut active_style: Option<Style> = None;
        let mut cursor_x = usize::MAX;
        let mut cursor_y = usize::MAX;
        let mut utf8_buf = [0u8; 4];

        for y in 0..h {
            let row_base = y * w;
            for x in 0..w {
                let idx = row_base + x;
                let cell = self.back[idx];
                if !full && self.front[idx] == cell {
                    continue;
                }
                self.front[idx] = cell;

                if cursor_y != y || cursor_x != x {
                    write_move_cursor(&mut self.out, y + 1, x + 1);
                }
                if active_style != Some(cell.style) {
                    write_style(&mut self.out, cell.style);
                    active_style = Some(cell.style);
                }
                let encoded = cell.ch.encode_utf8(&mut utf8_buf);
                self.out.extend_from_slice(encoded.as_bytes());
                cursor_y = y;
                cursor_x = x + 1;
            }
        }

        if !self.out.is_empty() {
            self.out.extend_from_slice(b"\x1b[0m");
        }
        &self.out
    }

    /// Renders every row sequentially separated by `\n` (suitable for `--once` stdout snapshots).
    pub fn render_snapshot_lines(&mut self) -> &[u8] {
        self.out.clear();
        let w = self.width as usize;
        let h = self.height as usize;
        let mut utf8_buf = [0u8; 4];

        for y in 0..h {
            let row_base = y * w;
            let mut active_style: Option<Style> = None;
            for x in 0..w {
                let cell = self.back[row_base + x];
                if active_style != Some(cell.style) {
                    write_style(&mut self.out, cell.style);
                    active_style = Some(cell.style);
                }
                let encoded = cell.ch.encode_utf8(&mut utf8_buf);
                self.out.extend_from_slice(encoded.as_bytes());
            }
            self.out.extend_from_slice(b"\x1b[0m\n");
        }
        &self.out
    }
}

#[inline]
fn write_u16_ascii(out: &mut Vec<u8>, mut value: usize) {
    let mut digits = [0u8; 10];
    let mut len = 0usize;
    if value == 0 {
        out.push(b'0');
        return;
    }
    while value > 0 {
        digits[len] = b'0' + (value % 10) as u8;
        value /= 10;
        len += 1;
    }
    while len > 0 {
        len -= 1;
        out.push(digits[len]);
    }
}

#[inline]
fn write_move_cursor(out: &mut Vec<u8>, row_1: usize, col_1: usize) {
    out.extend_from_slice(b"\x1b[");
    write_u16_ascii(out, row_1);
    out.push(b';');
    write_u16_ascii(out, col_1);
    out.push(b'H');
}

#[inline]
fn write_style(out: &mut Vec<u8>, style: Style) {
    out.extend_from_slice(b"\x1b[0");
    if style.bold {
        out.extend_from_slice(b";1");
    }
    if style.dim {
        out.extend_from_slice(b";2");
    }
    if style.reverse {
        out.extend_from_slice(b";7");
    }
    match style.fg {
        Color::Default => out.extend_from_slice(b";39"),
        Color::Ansi(code) => {
            let sgr = if code < 8 {
                30 + code as usize
            } else {
                90 + (code.min(15) - 8) as usize
            };
            out.push(b';');
            write_u16_ascii(out, sgr);
        }
        Color::Indexed(code) => {
            out.extend_from_slice(b";38;5;");
            write_u16_ascii(out, code as usize);
        }
    }
    match style.bg {
        Color::Default => out.extend_from_slice(b";49"),
        Color::Ansi(code) => {
            let sgr = if code < 8 {
                40 + code as usize
            } else {
                100 + (code.min(15) - 8) as usize
            };
            out.push(b';');
            write_u16_ascii(out, sgr);
        }
        Color::Indexed(code) => {
            out.extend_from_slice(b";48;5;");
            write_u16_ascii(out, code as usize);
        }
    }
    out.push(b'm');
}
