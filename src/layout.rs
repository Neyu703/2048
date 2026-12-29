//! Where everything goes for a viewport, so the page never scrolls.

use crate::game::SIDE;

const SPACE: f64 = 12.0;
const PAIR_GAP: f64 = 8.0;
const BUTTON_HEIGHT: f64 = 56.0;
const HEADER_HEIGHT: f64 = 56.0;
/// Title and score rows stacked, for tall phones.
const TALL_HEADER_HEIGHT: f64 = 148.0;
const HINT_HEIGHT: f64 = 36.0;
const SIDEBAR_WIDTH: f64 = 208.0;
const SIDEBAR_TITLE: f64 = 48.0;
const SIDEBAR_GAP: f64 = 16.0;
const MIN_BOARD: f64 = 120.0;
const MAX_BOARD: f64 = 560.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
  pub x: f64,
  pub y: f64,
  pub w: f64,
  pub h: f64,
}

impl Rect {
  pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
    Self { x, y, w, h }
  }

  pub const fn centre(self) -> (f64, f64) {
    (self.x + self.w / 2.0, self.y + self.h / 2.0)
  }

  /// Two equal halves side by side with `gap` between them.
  pub const fn halves(self, gap: f64) -> [Self; 2] {
    let w = (self.w - gap) / 2.0;
    [
      Self::new(self.x, self.y, w, self.h),
      Self::new(self.x + w + gap, self.y, w, self.h),
    ]
  }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
  pub title: Rect,
  pub scores: [Rect; 2],
  pub board: Rect,
  /// The buttons beside or below the board.
  pub actions: [Rect; 2],
  /// The buttons on the win and game over screens.
  pub choices: [Rect; 2],
  /// Room for the controls hint, if any.
  pub hint: Option<Rect>,
  pub gap: f64,
  pub tile: f64,
}

impl Layout {
  pub fn new(width: f64, height: f64) -> Self {
    if width > height && width >= 440.0 {
      Self::landscape(width, height)
    } else {
      Self::portrait(width, height)
    }
  }

  fn landscape(width: f64, height: f64) -> Self {
    let side = (height - 2.0 * SPACE)
      .min(width - SIDEBAR_WIDTH - 3.0 * SPACE)
      .clamp(MIN_BOARD, MAX_BOARD);
    let column_gap = (width - SIDEBAR_WIDTH - side - 2.0 * SPACE).clamp(SPACE, 3.0 * SPACE);
    let x = (width - SIDEBAR_WIDTH - column_gap - side) / 2.0;
    let sidebar = SIDEBAR_TITLE + HEADER_HEIGHT + BUTTON_HEIGHT + 2.0 * SIDEBAR_GAP;
    let y = (height - sidebar) / 2.0;
    let scores = y + SIDEBAR_TITLE + SIDEBAR_GAP;
    let actions = scores + HEADER_HEIGHT + SIDEBAR_GAP;
    let board = Rect::new(
      x + SIDEBAR_WIDTH + column_gap,
      (height - side) / 2.0,
      side,
      side,
    );
    Self::build(
      Rect::new(x, y, SIDEBAR_WIDTH, SIDEBAR_TITLE),
      Rect::new(x, scores, SIDEBAR_WIDTH, HEADER_HEIGHT),
      board,
      Rect::new(x, actions, SIDEBAR_WIDTH, BUTTON_HEIGHT),
      None,
    )
  }

  fn portrait(width: f64, height: f64) -> Self {
    let stacked = HEADER_HEIGHT + BUTTON_HEIGHT + 4.0 * SPACE;
    let side = (width - 2.0 * SPACE)
      .min(height - stacked)
      .clamp(MIN_BOARD, MAX_BOARD);
    let hint = height - stacked - side >= HINT_HEIGHT;
    let used = stacked - 2.0 * SPACE + side + if hint { SPACE + HINT_HEIGHT } else { 0.0 };
    let tall = height - used - (TALL_HEADER_HEIGHT - HEADER_HEIGHT) >= 2.0 * SPACE;
    let header = if tall {
      TALL_HEADER_HEIGHT
    } else {
      HEADER_HEIGHT
    };
    // More space above than below, so the buttons sit near the thumb.
    let y = ((height - used - header + HEADER_HEIGHT) * 0.55).max(SPACE);
    let x = (width - side) / 2.0;
    let (title, scores) = if tall {
      let scores = y + header - HEADER_HEIGHT;
      (
        Rect::new(x, y, side, 68.0),
        Rect::new(x, scores, side, HEADER_HEIGHT),
      )
    } else {
      let scores = (side * 0.54).clamp(152.0, 224.0).min(side);
      (
        Rect::new(x, y, side - scores - SPACE, HEADER_HEIGHT),
        Rect::new(x + side - scores, y, scores, HEADER_HEIGHT),
      )
    };
    let board = Rect::new(x, y + header + SPACE, side, side);
    let actions = Rect::new(x, board.y + side + SPACE, side, BUTTON_HEIGHT);
    let hint = hint.then(|| {
      let y = actions.y + BUTTON_HEIGHT + SPACE;
      Rect::new(x, y, side, HINT_HEIGHT)
    });
    Self::build(title, scores, board, actions, hint)
  }

  fn build(title: Rect, scores: Rect, board: Rect, actions: Rect, hint: Option<Rect>) -> Self {
    let gap = board.w * 0.025;
    let (x, y) = board.centre();
    let choices = (board.w - 2.0 * SPACE).min(364.0);
    Self {
      title,
      scores: scores.halves(PAIR_GAP),
      board,
      actions: actions.halves(PAIR_GAP),
      choices: Rect::new(x - choices / 2.0, y + SPACE, choices, BUTTON_HEIGHT).halves(SPACE),
      hint,
      gap,
      tile: (board.w - (SIDE + 1) as f64 * gap) / SIDE as f64,
    }
  }

  /// The square of a tile at `column` and `row`, which may be fractional while it slides.
  pub fn cell(&self, column: f64, row: f64) -> Rect {
    let offset = |index: f64| self.gap + index * (self.tile + self.gap);
    Rect::new(
      self.board.x + offset(column),
      self.board.y + offset(row),
      self.tile,
      self.tile,
    )
  }
}
