//! Pure stack-allocated helpers for legal-target stepping, default cursor, and promotion picking.

use crate::core::{ActionList, Coord, Game, PromotionChoice, TopologyKind, MAX_GAME_ACTIONS};

use super::input::KeyEvent;

pub(crate) fn collect_unique_targets(
    actions: &ActionList<MAX_GAME_ACTIONS>,
    out: &mut [Coord; MAX_GAME_ACTIONS],
) -> usize {
    let mut len = 0usize;
    for action in actions.iter() {
        let Some(coord) = action.target_coord() else {
            continue;
        };
        if !out[..len].contains(&coord) {
            out[len] = coord;
            len += 1;
        }
    }
    len
}

pub(crate) fn pick_target_in_direction(
    targets: &[Coord],
    current: Coord,
    dr: i16,
    dc: i16,
) -> Option<Coord> {
    let mut best: Option<(Coord, (i16, i16, u8, u8))> = None;
    for &cand in targets {
        if cand == current {
            continue;
        }
        let dy = cand.row as i16 - current.row as i16;
        let dx = cand.col as i16 - current.col as i16;
        let primary = dy * dr + dx * dc;
        if primary <= 0 {
            continue;
        }
        let perp = (dy * dc - dx * dr).abs();
        let score = (perp, primary, cand.row, cand.col);
        if best.is_none_or(|(_, best_score)| score < best_score) {
            best = Some((cand, score));
        }
    }
    best.map(|(coord, _)| coord)
}

pub(crate) fn default_cursor(game: &dyn Game, flipped: bool) -> Coord {
    let geom = game.board().geometry();
    let mid_col = geom.cols / 2;
    if geom.topology == TopologyKind::Intersections {
        if let Some(target) = game.last_action().and_then(|a| a.target_coord()) {
            return target;
        }
        return Coord::new(geom.rows / 2, mid_col);
    }
    let row = if geom.rows >= 4 {
        if flipped {
            1
        } else {
            geom.rows - 2
        }
    } else {
        geom.rows / 2
    };
    Coord::new(row, mid_col)
}

pub(crate) fn pick_promotion(
    choices: &[PromotionChoice],
    key: KeyEvent,
) -> Option<PromotionChoice> {
    if let KeyEvent::Digit(d) = key {
        let idx = d.saturating_sub(1) as usize;
        return choices.get(idx).copied();
    }
    if key == KeyEvent::Enter || key == KeyEvent::SelectConfirm {
        return choices.first().copied();
    }
    let ch = match key {
        KeyEvent::Quit => Some('q'),
        KeyEvent::Restart => Some('r'),
        KeyEvent::Left => Some('h'),
        KeyEvent::Down => Some('j'),
        KeyEvent::Up => Some('k'),
        KeyEvent::Right => Some('l'),
        KeyEvent::ModeMenu => Some('m'),
        KeyEvent::MainMenu => Some('g'),
        KeyEvent::Instructions => Some('i'),
        KeyEvent::DropPiece => Some('d'),
        KeyEvent::PassTurn => Some('x'),
        KeyEvent::TogglePause => Some('p'),
        KeyEvent::StepAgent => Some('n'),
        KeyEvent::FlipBoard => Some('f'),
        KeyEvent::Char(c) => Some(c),
        _ => None,
    }?;
    choices.iter().copied().find(|c| c.key == ch)
}
