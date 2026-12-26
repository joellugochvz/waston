use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Config as TermConfig, Term};
use alacritty_terminal::vte::ansi::{Color, NamedColor, Processor};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

pub const DEFAULT_BG: Rgb = Rgb::new(8, 8, 10);
pub const DEFAULT_FG: Rgb = Rgb::new(230, 230, 236);

#[derive(Debug, Clone)]
pub struct RenderCell {
    pub ch: char,
    pub fg: Rgb,
    pub bg: Rgb,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub dim: bool,
}

#[derive(Debug, Clone)]
pub struct RenderSnapshot {
    pub cols: usize,
    pub rows: usize,
    pub cursor_col: usize,
    pub cursor_row: usize,
    pub cursor_visible: bool,
    pub display_offset: usize,
    pub history_size: usize,
    pub cells: Vec<RenderCell>,
    pub recent_lines: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchMatch {
    pub abs_line: i32,
    pub col_start: usize,
    pub col_end: usize,
}

#[derive(Debug, Default)]
pub struct TermEventsState {
    pub title: Option<String>,
    pub bell_count: u64,
    pub pty_writes: Vec<String>,
}

#[derive(Clone, Default)]
pub struct WastonListener {
    pub state: Arc<Mutex<TermEventsState>>,
}

impl EventListener for WastonListener {
    fn send_event(&self, event: Event) {
        if let Ok(mut guard) = self.state.lock() {
            match event {
                Event::Title(t) => guard.title = Some(t),
                Event::ResetTitle => guard.title = None,
                Event::Bell => guard.bell_count = guard.bell_count.saturating_add(1),
                Event::PtyWrite(text) => guard.pty_writes.push(text),
                _ => {}
            }
        }
    }
}

struct TermSize {
    cols: usize,
    rows: usize,
}

impl Dimensions for TermSize {
    fn total_lines(&self) -> usize {
        self.rows
    }

    fn screen_lines(&self) -> usize {
        self.rows
    }

    fn columns(&self) -> usize {
        self.cols
    }
}

pub struct TerminalEmulator {
    term: Term<WastonListener>,
    processor: Processor,
    listener: WastonListener,
    cols: usize,
    rows: usize,
}

impl TerminalEmulator {
    pub fn new(cols: usize, rows: usize) -> Self {
        let cols = cols.max(20);
        let rows = rows.max(5);
        let listener = WastonListener::default();
        let config = TermConfig {
            scrolling_history: 5_000,
            ..TermConfig::default()
        };
        let term = Term::new(config, &TermSize { cols, rows }, listener.clone());
        Self {
            term,
            processor: Processor::new(),
            listener,
            cols,
            rows,
        }
    }

    pub fn feed_bytes(&mut self, bytes: &[u8]) {
        self.processor.advance(&mut self.term, bytes);
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        let cols = cols.max(20);
        let rows = rows.max(5);
        if cols == self.cols && rows == self.rows {
            return;
        }
        self.cols = cols;
        self.rows = rows;
        self.term.resize(TermSize { cols, rows });
    }

    pub fn scroll_display(&mut self, delta_lines: i32) {
        use alacritty_terminal::grid::Scroll;
        self.term.scroll_display(Scroll::Delta(delta_lines));
    }

    pub fn scroll_to_bottom(&mut self) {
        use alacritty_terminal::grid::Scroll;
        self.term.scroll_display(Scroll::Bottom);
    }

    pub fn scroll_to_abs_line(&mut self, abs_line: i32) {
        use alacritty_terminal::grid::Scroll;
        let grid = self.term.grid();
        let display_offset = grid.display_offset() as i32;
        let history_size = grid.history_size() as i32;
        let visible_top = -display_offset;
        let visible_bottom = self.rows as i32 - 1 - display_offset;
        if abs_line >= visible_top && abs_line <= visible_bottom {
            return;
        }
        let target_offset = ((self.rows as i32 / 3) - abs_line).clamp(0, history_size);
        let delta = target_offset - display_offset;
        if delta != 0 {
            self.term.scroll_display(Scroll::Delta(delta));
        }
    }

    pub fn search_text(&self, query: &str) -> Vec<SearchMatch> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Vec::new();
        }
        let needle: Vec<char> = trimmed
            .chars()
            .map(|c| c.to_lowercase().next().unwrap_or(c))
            .collect();
        let nlen = needle.len();
        if nlen == 0 || nlen > self.cols {
            return Vec::new();
        }

        let grid = self.term.grid();
        let history_size = grid.history_size() as i32;
        let mut matches = Vec::new();
        let mut row_chars: Vec<char> = Vec::with_capacity(self.cols);

        for abs_line in -history_size..(self.rows as i32) {
            row_chars.clear();
            let line = Line(abs_line);
            for col_idx in 0..self.cols {
                let cell = &grid[Point::new(line, Column(col_idx))];
                let ch = if cell.c == '\0' { ' ' } else { cell.c };
                row_chars.push(ch.to_lowercase().next().unwrap_or(ch));
            }
            let mut c = 0;
            while c + nlen <= self.cols {
                if row_chars[c..c + nlen] == needle[..] {
                    matches.push(SearchMatch {
                        abs_line,
                        col_start: c,
                        col_end: c + nlen,
                    });
                    c += nlen;
                } else {
                    c += 1;
                }
            }
        }
        matches
    }

    pub fn events_snapshot(&self) -> (Option<String>, u64) {
        self.listener
            .state
            .lock()
            .map(|g| (g.title.clone(), g.bell_count))
            .unwrap_or((None, 0))
    }

    pub fn take_pty_writes(&self) -> Vec<String> {
        self.listener
            .state
            .lock()
            .map(|mut g| std::mem::take(&mut g.pty_writes))
            .unwrap_or_default()
    }

    pub fn snapshot(&self) -> RenderSnapshot {
        let grid = self.term.grid();
        let display_offset = grid.display_offset();
        let history_size = grid.history_size();
        let cols = self.cols;
        let rows = self.rows;
        let mut cells = Vec::with_capacity(cols * rows);
        let mut recent_lines = Vec::new();

        for row_idx in 0..rows {
            let line = Line(row_idx as i32 - display_offset as i32);
            let mut line_str = String::with_capacity(cols);
            for col_idx in 0..cols {
                let point = Point::new(line, Column(col_idx));
                let cell = &grid[point];
                let mut fg = resolve_color(cell.fg, true);
                let mut bg = resolve_color(cell.bg, false);
                let flags = cell.flags;

                if flags.contains(Flags::INVERSE) {
                    std::mem::swap(&mut fg, &mut bg);
                }
                let dim = flags.contains(Flags::DIM);
                if dim {
                    fg = Rgb::new(
                        (fg.r as u16 * 2 / 3) as u8,
                        (fg.g as u16 * 2 / 3) as u8,
                        (fg.b as u16 * 2 / 3) as u8,
                    );
                }

                let ch = if cell.c == '\0' { ' ' } else { cell.c };
                line_str.push(ch);
                cells.push(RenderCell {
                    ch,
                    fg,
                    bg,
                    bold: flags.contains(Flags::BOLD),
                    italic: flags.contains(Flags::ITALIC),
                    underline: flags.contains(Flags::UNDERLINE),
                    dim,
                });
            }
            let trimmed = line_str.trim().to_string();
            if !trimmed.is_empty() {
                recent_lines.push(trimmed);
            }
        }

        let cursor_point = grid.cursor.point;
        let cursor_row_i32 = cursor_point.line.0 + display_offset as i32;
        let show_cursor_mode = self
            .term
            .mode()
            .contains(alacritty_terminal::term::TermMode::SHOW_CURSOR);
        let cursor_visible = show_cursor_mode
            && display_offset == 0
            && cursor_row_i32 >= 0
            && (cursor_row_i32 as usize) < rows;

        RenderSnapshot {
            cols,
            rows,
            cursor_col: cursor_point.column.0.min(cols.saturating_sub(1)),
            cursor_row: cursor_row_i32.max(0) as usize,
            cursor_visible,
            display_offset,
            history_size,
            cells,
            recent_lines,
        }
    }

    pub fn extract_text_rect(
        &self,
        start: (usize, usize),
        end: (usize, usize),
    ) -> String {
        let snap = self.snapshot();
        let ((r0, c0), (r1, c1)) = if start <= end {
            (start, end)
        } else {
            (end, start)
        };
        let mut out = String::new();
        for r in r0..=r1.min(snap.rows.saturating_sub(1)) {
            let from_c = if r == r0 { c0 } else { 0 };
            let to_c = if r == r1 {
                c1.min(snap.cols.saturating_sub(1))
            } else {
                snap.cols.saturating_sub(1)
            };
            let mut row_txt = String::new();
            for c in from_c..=to_c {
                if let Some(cell) = snap.cells.get(r * snap.cols + c) {
                    row_txt.push(cell.ch);
                }
            }
            out.push_str(row_txt.trim_end());
            if r < r1 {
                out.push('\n');
            }
        }
        out
    }
}

fn resolve_color(color: Color, is_fg: bool) -> Rgb {
    match color {
        Color::Spec(rgb) => Rgb::new(rgb.r, rgb.g, rgb.b),
        Color::Named(named) => named_to_rgb(named, is_fg),
        Color::Indexed(idx) => indexed_to_rgb(idx),
    }
}

fn named_to_rgb(named: NamedColor, is_fg: bool) -> Rgb {
    match named {
        NamedColor::Foreground | NamedColor::BrightForeground => DEFAULT_FG,
        NamedColor::Background => DEFAULT_BG,
        NamedColor::Black => Rgb::new(24, 24, 30),
        NamedColor::Red => Rgb::new(239, 95, 95),
        NamedColor::Green => Rgb::new(74, 222, 128),
        NamedColor::Yellow => Rgb::new(250, 204, 21),
        NamedColor::Blue => Rgb::new(96, 165, 250),
        NamedColor::Magenta => Rgb::new(192, 132, 252),
        NamedColor::Cyan => Rgb::new(56, 189, 248),
        NamedColor::White => Rgb::new(224, 224, 232),
        NamedColor::BrightBlack => Rgb::new(108, 108, 122),
        NamedColor::BrightRed => Rgb::new(248, 113, 113),
        NamedColor::BrightGreen => Rgb::new(134, 239, 172),
        NamedColor::BrightYellow => Rgb::new(253, 224, 71),
        NamedColor::BrightBlue => Rgb::new(147, 197, 253),
        NamedColor::BrightMagenta => Rgb::new(216, 180, 254),
        NamedColor::BrightCyan => Rgb::new(125, 211, 252),
        NamedColor::BrightWhite => Rgb::new(250, 250, 255),
        NamedColor::DimForeground => Rgb::new(150, 150, 162),
        _ => {
            if is_fg {
                DEFAULT_FG
            } else {
                DEFAULT_BG
            }
        }
    }
}

fn indexed_to_rgb(idx: u8) -> Rgb {
    match idx {
        0 => named_to_rgb(NamedColor::Black, true),
        1 => named_to_rgb(NamedColor::Red, true),
        2 => named_to_rgb(NamedColor::Green, true),
        3 => named_to_rgb(NamedColor::Yellow, true),
        4 => named_to_rgb(NamedColor::Blue, true),
        5 => named_to_rgb(NamedColor::Magenta, true),
        6 => named_to_rgb(NamedColor::Cyan, true),
        7 => named_to_rgb(NamedColor::White, true),
        8 => named_to_rgb(NamedColor::BrightBlack, true),
        9 => named_to_rgb(NamedColor::BrightRed, true),
        10 => named_to_rgb(NamedColor::BrightGreen, true),
        11 => named_to_rgb(NamedColor::BrightYellow, true),
        12 => named_to_rgb(NamedColor::BrightBlue, true),
        13 => named_to_rgb(NamedColor::BrightMagenta, true),
        14 => named_to_rgb(NamedColor::BrightCyan, true),
        15 => named_to_rgb(NamedColor::BrightWhite, true),
        16..=231 => {
            let n = idx - 16;
            let r = n / 36;
            let g = (n % 36) / 6;
            let b = n % 6;
            let to_c = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            Rgb::new(to_c(r), to_c(g), to_c(b))
        }
        232..=255 => {
            let v = 8 + (idx - 232) * 10;
            Rgb::new(v, v, v)
        }
    }
}
