//! Stack-allocated action types, bounded action buffers, and inline text formatting.

use std::fmt;

use super::coord::Coord;
use super::piece::{PieceView, Side};

/// Fixed capacity of `Game` trait action buffers (covers Chess 218, Go 362, Shogi 593).
pub const MAX_GAME_ACTIONS: usize = 640;

/// Universal board-game action supporting Chess, Shogi, and Go semantics.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum Action {
    /// Moves a piece from one board coordinate to another, with optional promotion kind.
    Move {
        /// Origin coordinate of the moving piece.
        from: Coord,
        /// Target coordinate of the moving piece.
        to: Coord,
        /// Optional target piece kind identifier for promotions.
        promotion: Option<u8>,
    },
    /// Drops a captured reserve piece onto a board coordinate (Shogi).
    Drop {
        /// Piece kind identifier from the player's reserve.
        piece_kind: u8,
        /// Target board coordinate.
        to: Coord,
    },
    /// Places a new piece or stone directly onto an intersection or cell (Go).
    Place {
        /// Target board coordinate.
        at: Coord,
    },
    /// Voluntarily passes the turn (Go).
    Pass,
    /// Resigns the current match.
    Resign,
}

impl Action {
    /// Returns the destination coordinate if this action targets a board position.
    #[inline]
    pub const fn target_coord(self) -> Option<Coord> {
        match self {
            Self::Move { to, .. } | Self::Drop { to, .. } => Some(to),
            Self::Place { at } => Some(at),
            Self::Pass | Self::Resign => None,
        }
    }

    /// Returns the origin coordinate for board-to-board movement actions.
    #[inline]
    pub const fn origin_coord(self) -> Option<Coord> {
        match self {
            Self::Move { from, .. } => Some(from),
            Self::Drop { .. } | Self::Place { .. } | Self::Pass | Self::Resign => None,
        }
    }
}

/// Fixed-capacity stack-allocated list of actions with zero heap allocation.
#[derive(Clone, Debug)]
pub struct ActionList<const CAP: usize> {
    items: [Action; CAP],
    len: usize,
}

impl<const CAP: usize> Default for ActionList<CAP> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const CAP: usize> ActionList<CAP> {
    /// Creates an empty stack-allocated action list.
    #[inline]
    pub const fn new() -> Self {
        Self {
            items: [Action::Pass; CAP],
            len: 0,
        }
    }

    /// Clears all entries without touching heap memory.
    #[inline]
    pub fn clear(&mut self) {
        self.len = 0;
    }

    /// Returns the number of stored actions.
    #[inline]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Returns true if no actions are stored.
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns the fixed maximum capacity of this buffer.
    #[inline]
    pub const fn capacity(&self) -> usize {
        CAP
    }

    /// Appends an action if capacity allows; returns `false` when full.
    #[inline]
    pub fn push(&mut self, action: Action) -> bool {
        if self.len < CAP {
            self.items[self.len] = action;
            self.len += 1;
            true
        } else {
            false
        }
    }

    /// Returns an immutable slice of stored actions.
    #[inline]
    pub fn as_slice(&self) -> &[Action] {
        &self.items[..self.len]
    }

    /// Returns a mutable slice of stored actions.
    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [Action] {
        &mut self.items[..self.len]
    }

    /// Returns the action at `index`, if in range.
    #[inline]
    pub fn get(&self, index: usize) -> Option<Action> {
        if index < self.len {
            Some(self.items[index])
        } else {
            None
        }
    }

    /// Returns true if `action` appears in this list.
    #[inline]
    pub fn contains(&self, action: Action) -> bool {
        self.as_slice().contains(&action)
    }

    /// Iterates over stored actions by value.
    #[inline]
    pub fn iter(&self) -> std::iter::Copied<std::slice::Iter<'_, Action>> {
        self.as_slice().iter().copied()
    }

    /// Swaps two actions in place for zero-allocation move ordering.
    #[inline]
    pub fn swap(&mut self, a: usize, b: usize) {
        self.items.swap(a, b);
    }
}

/// Option presented when a move requires selecting a promoted piece kind.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct PromotionChoice {
    /// Game-specific piece kind identifier stored in `Action::Move::promotion`.
    pub kind_id: u8,
    /// Single-key shortcut for keyboard confirmation.
    pub key: char,
    /// Human-readable label for the promotion choice.
    pub label: &'static str,
    /// Nerd Font v3 symbol for visual rendering.
    pub nerd: &'static str,
    /// Unicode symbol for visual rendering.
    pub unicode: &'static str,
    /// ASCII fallback character.
    pub ascii: char,
}

/// Fixed-capacity UTF-8 text buffer stored inline on the stack.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct InlineText<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> Default for InlineText<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> InlineText<N> {
    /// Creates an empty stack text buffer.
    #[inline]
    pub const fn new() -> Self {
        Self {
            bytes: [0; N],
            len: 0,
        }
    }

    /// Builds an inline text buffer from a string slice, truncating on UTF-8 boundary if needed.
    pub fn from_str_trunc(text: &str) -> Self {
        let mut out = Self::new();
        out.push_str(text);
        out
    }

    /// Resets the buffer length to zero.
    #[inline]
    pub fn clear(&mut self) {
        self.len = 0;
    }

    /// Appends a single character if it fits within `N` bytes.
    #[inline]
    pub fn push_char(&mut self, ch: char) -> bool {
        let mut enc = [0u8; 4];
        let s = ch.encode_utf8(&mut enc);
        let needed = s.len();
        if self.len + needed <= N {
            self.bytes[self.len..self.len + needed].copy_from_slice(s.as_bytes());
            self.len += needed;
            true
        } else {
            false
        }
    }

    /// Appends as many whole UTF-8 characters from `text` as fit within `N` bytes.
    pub fn push_str(&mut self, text: &str) {
        for ch in text.chars() {
            if !self.push_char(ch) {
                break;
            }
        }
    }

    /// Returns the buffer contents as a UTF-8 string slice.
    #[inline]
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }

    /// Returns true if the buffer is empty.
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns the current byte length.
    #[inline]
    pub const fn len(&self) -> usize {
        self.len
    }
}

impl<const N: usize> fmt::Write for InlineText<N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.push_str(s);
        Ok(())
    }
}

impl<const N: usize> fmt::Display for InlineText<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Compact immutable history record emitted when an action is applied to a game.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct MoveRecord {
    /// Executed action.
    pub action: Action,
    /// Side that executed the action.
    pub side: Side,
    /// Human-readable move notation formatted inline without heap allocation.
    pub notation: InlineText<16>,
    /// Piece captured by this action, if any.
    pub captured: Option<PieceView>,
    /// Resulting board Zobrist hash after applying the action.
    pub resulting_hash: u64,
}
