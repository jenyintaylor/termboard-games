//! Parametric viewport layout math for gridded cell boards and scaled intersection boards.

const MAX_CELL_H: u16 = 12;
const MIN_PANEL_W: u16 = 26;
const MAX_PANEL_W: u16 = 44;
const MIN_FULL_PANEL_H: u16 = 22;
const PANEL_GAP: u16 = 1;

const INTERSECTION_LADDER: [(u16, u16); 6] = [(10, 5), (8, 4), (6, 3), (4, 2), (3, 1), (2, 1)];

/// Computed dynamic board and optional right-panel geometry for the viewport.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct Layout {
    /// Left column of the rank label gutter.
    pub board_x: u16,
    /// Top row of the board body or border.
    pub board_y: u16,
    /// Total rendered width of the board including rank labels.
    pub board_w: u16,
    /// Row index containing file coordinate labels.
    pub file_y: u16,
    /// Width of each square interior or horizontal intersection step in terminal columns.
    pub cell_w: u16,
    /// Height of each square interior or vertical intersection step in terminal rows.
    pub cell_h: u16,
    /// Whether an outer frame border wraps the board.
    pub framed: bool,
    /// Whether inner horizontal and vertical dividers separate every square.
    pub grid_lines: bool,
    /// Left column of the right-side panel (`0` when hidden).
    pub panel_x: u16,
    /// Top row of the right-side panel.
    pub panel_y: u16,
    /// Width of the right-side panel (`0` when hidden).
    pub panel_w: u16,
    /// Height of the right-side panel (`0` when hidden).
    pub panel_h: u16,
}

impl Layout {
    /// Returns true when the viewport fits a side-by-side right panel.
    #[inline]
    pub const fn has_panel(&self) -> bool {
        self.panel_w > 0
    }
}

/// Returns `(left_pad, right_pad, top_pad, bot_pad)` around perimeter intersections for `(cw, ch)`.
#[inline]
pub(crate) const fn intersection_margins(cw: u16, ch: u16) -> (u16, u16, u16, u16) {
    if cw >= 10 && ch >= 5 {
        (5, 4, 1, 2)
    } else if cw >= 8 && ch >= 4 {
        (4, 3, 1, 1)
    } else if cw >= 6 && ch >= 3 {
        (3, 2, 0, 1)
    } else if cw >= 4 && ch >= 2 {
        (2, 2, 0, 1)
    } else if cw >= 3 {
        (2, 1, 0, 0)
    } else {
        (1, 1, 0, 0)
    }
}

/// Returns `(board_w, board_h)` for an intersection board of `(rows, cols)` at step `(cw, ch)`.
#[inline]
pub(crate) const fn intersection_board_dims(rows: u16, cols: u16, cw: u16, ch: u16) -> (u16, u16) {
    let (lp, rp, tp, bp) = intersection_margins(cw, ch);
    let bw = 2 + lp + cols.saturating_sub(1) * cw + 1 + rp;
    let bh = tp + rows.saturating_sub(1) * ch + 1 + bp + 1;
    (bw, bh)
}

/// Returns minimum `(width, height)` required to render a board cleanly without wrapping.
pub(crate) fn min_viewport_for(rows: u16, cols: u16, is_intersections: bool) -> (u16, u16) {
    if is_intersections {
        let (min_bw, min_bh) = intersection_board_dims(rows, cols, 2, 1);
        ((min_bw + 2).max(24), (min_bh + 3).max(12))
    } else {
        let (min_bw, min_bh) = cell_board_dims(rows, cols, 2, 1);
        ((min_bw + 2).max(24), (min_bh + 3).max(12))
    }
}

/// Computes the largest clean board+panel `Layout` for `(w, h)`, or `None` when too small.
pub(crate) fn compute_layout(
    w: u16,
    h: u16,
    rows: u16,
    cols: u16,
    is_intersections: bool,
) -> Option<Layout> {
    let (min_w, min_h) = min_viewport_for(rows, cols, is_intersections);
    if w < min_w || h < min_h || rows == 0 || cols == 0 {
        return None;
    }

    let header_h = 1u16;
    let min_full_h = if is_intersections {
        rows + 7
    } else {
        1 + 3 + 1 + rows.saturating_mul(2) + 1
    };
    let avail_w = w.saturating_sub(2);
    let avail_h_panel = h.saturating_sub(header_h + 2);
    let avail_h_nopanel = h.saturating_sub(header_h + if h >= min_full_h { 3 } else { 2 });

    if is_intersections {
        return compute_intersection_layout(
            w,
            header_h,
            avail_w,
            avail_h_panel,
            avail_h_nopanel,
            rows,
            cols,
        );
    }

    let max_ch = (avail_h_panel.saturating_sub(2) / rows)
        .saturating_sub(1)
        .min(MAX_CELL_H);
    for ch in (3..=max_ch).rev() {
        let sprite_w = ch.saturating_mul(2);
        let gutter_w = sprite_w + 2;
        for cw in [gutter_w, sprite_w] {
            let (bw, bh) = cell_board_dims(rows, cols, cw, ch);
            let panel_ok = fits_panel(avail_w, bw, bh);
            let eff_h = if panel_ok {
                avail_h_panel
            } else {
                avail_h_nopanel
            };
            if bw <= avail_w && bh <= eff_h {
                return Some(make_layout(
                    w, header_h, eff_h, avail_w, bw, bh, cw, ch, true, true,
                ));
            }
        }
    }

    let compact_candidates = [
        (5u16, 2u16),
        (4, 2),
        (3, 2),
        (2, 2),
        (5, 1),
        (4, 1),
        (3, 1),
        (2, 1),
    ];
    for &(cw, ch) in &compact_candidates {
        let (bw, bh) = cell_board_dims(rows, cols, cw, ch);
        let panel_ok = fits_panel(avail_w, bw, bh);
        let eff_h = if panel_ok {
            avail_h_panel
        } else {
            avail_h_nopanel
        };
        if bw <= avail_w && bh <= eff_h {
            return Some(make_layout(
                w, header_h, eff_h, avail_w, bw, bh, cw, ch, true, true,
            ));
        }
    }
    None
}

fn compute_intersection_layout(
    w: u16,
    header_h: u16,
    avail_w: u16,
    avail_h_panel: u16,
    avail_h_nopanel: u16,
    rows: u16,
    cols: u16,
) -> Option<Layout> {
    for &(cw, ch) in &INTERSECTION_LADDER {
        let (bw, bh) = intersection_board_dims(rows, cols, cw, ch);
        if bw <= avail_w && bh <= avail_h_panel && fits_panel(avail_w, bw, bh) {
            return Some(make_layout(
                w,
                header_h,
                avail_h_panel,
                avail_w,
                bw,
                bh,
                cw,
                ch,
                false,
                false,
            ));
        }
    }
    for &(cw, ch) in &INTERSECTION_LADDER {
        let (bw, bh) = intersection_board_dims(rows, cols, cw, ch);
        if bw <= avail_w && bh <= avail_h_nopanel {
            return Some(make_layout(
                w,
                header_h,
                avail_h_nopanel,
                avail_w,
                bw,
                bh,
                cw,
                ch,
                false,
                false,
            ));
        }
    }
    None
}

#[inline]
const fn fits_panel(avail_w: u16, bw: u16, bh: u16) -> bool {
    avail_w.saturating_sub(bw + PANEL_GAP) >= MIN_PANEL_W && bh >= 13
}

#[inline]
const fn cell_board_dims(rows: u16, cols: u16, cw: u16, ch: u16) -> (u16, u16) {
    (3 + 1 + cols * (cw + 1), 1 + rows * (ch + 1) + 1)
}

#[allow(clippy::too_many_arguments)]
#[inline]
const fn make_layout(
    w: u16,
    header_h: u16,
    avail_h: u16,
    avail_w: u16,
    bw: u16,
    bh: u16,
    cell_w: u16,
    cell_h: u16,
    framed: bool,
    grid_lines: bool,
) -> Layout {
    let rem_w = avail_w.saturating_sub(bw + PANEL_GAP);
    let panel_w = if rem_w >= MIN_PANEL_W && bh >= 13 {
        if rem_w > MAX_PANEL_W {
            MAX_PANEL_W
        } else {
            rem_w
        }
    } else {
        0
    };
    let total_w = if panel_w > 0 {
        bw + PANEL_GAP + panel_w
    } else {
        bw
    };
    let board_x = w.saturating_sub(total_w) / 2;
    let board_y = header_h + avail_h.saturating_sub(bh) / 2;
    let file_y = board_y + bh - 1;
    let natural_h = bh.saturating_sub(1);
    let expanded_h = if avail_h < MIN_FULL_PANEL_H {
        avail_h
    } else {
        MIN_FULL_PANEL_H
    };
    let (panel_x, panel_y, panel_h) = if panel_w > 0 {
        if natural_h < expanded_h {
            let py = header_h + avail_h.saturating_sub(expanded_h) / 2;
            (board_x + bw + PANEL_GAP, py, expanded_h)
        } else {
            (board_x + bw + PANEL_GAP, board_y, natural_h)
        }
    } else {
        (0, 0, 0)
    };
    Layout {
        board_x,
        board_y,
        board_w: bw,
        file_y,
        cell_w,
        cell_h,
        framed,
        grid_lines,
        panel_x,
        panel_y,
        panel_w,
        panel_h,
    }
}
