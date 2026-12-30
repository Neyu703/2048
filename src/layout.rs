//! Where everything goes for a viewport, so the page never scrolls.

const SPACE: f64 = 12.0;
/// Between the board and the sides of an upright page.
const EDGE: f64 = 8.0;
/// Rows of an upright page drift apart up to here, so that they fill it.
const MAX_SPACE: f64 = 28.0;
const PAIR_GAP: f64 = 8.0;
/// Buttons and scores grow with the page, between these two.
const BAR: f64 = 56.0;
const MAX_BAR: f64 = 80.0;
/// The title on a row of its own, for tall phones.
const TALL_TITLE: f64 = 68.0;
/// Below the buttons: the first-move hint or the performance figures.
const NOTE_HEIGHT: f64 = 36.0;
const SIDEBAR_WIDTH: f64 = 208.0;
const MAX_SIDEBAR_WIDTH: f64 = 300.0;
const SIDEBAR_TITLE: f64 = 48.0;
const MAX_SIDEBAR_TITLE: f64 = 88.0;
const SIDEBAR_GAP: f64 = 16.0;
const MIN_BOARD: f64 = 260.0;
const MAX_BOARD: f64 = 1200.0;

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

  /// At least `height` high, around the same centre.
  pub const fn at_least(self, height: f64) -> Self {
    let h = self.h.max(height);
    Self::new(self.x, self.y - (h - self.h) / 2.0, self.w, h)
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

/// The dialog for a new game, which covers the board.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setup {
  pub size: Rect,
  pub smaller: Rect,
  pub slider: Rect,
  pub larger: Rect,
  pub seed_label: Rect,
  pub seed: Rect,
  pub same_seed: Rect,
  pub choices: [Rect; 2],
  pub build: Rect,
}

/// Smallest tile with a number on it.
const READABLE: f64 = 18.0;
/// Smallest tile with a gap around it; below, a cell is a pixel of an image.
const SEPARATE: f64 = 2.0;
/// Smallest comfortable target for a finger.
pub const TOUCH: f64 = 44.0;

impl Setup {
  fn new(board: Rect) -> Self {
    let (x, y) = board.centre();
    let width = (board.w - 2.0 * SPACE).min(364.0);
    let left = x - width / 2.0;
    let row = |top: f64, height: f64| Rect::new(left, y + top, width, height);
    let slider = row(-84.0, TOUCH);
    let [seed, same_seed] = row(-8.0, 48.0).halves(PAIR_GAP);
    Self {
      size: row(-124.0, 36.0),
      smaller: Rect { w: TOUCH, ..slider },
      slider: Rect {
        x: left + TOUCH + SPACE,
        w: width - 2.0 * (TOUCH + SPACE),
        ..slider
      },
      larger: Rect::new(left + width - TOUCH, slider.y, TOUCH, TOUCH),
      seed_label: Rect {
        h: 20.0,
        y: y - 30.0,
        ..seed
      },
      seed,
      same_seed,
      choices: row(56.0, 52.0).halves(PAIR_GAP),
      build: row(111.0, 16.0),
    }
  }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
  pub title: Rect,
  pub scores: [Rect; 2],
  pub board: Rect,
  /// The buttons beside or below the board.
  pub actions: [Rect; 4],
  pub setup: Setup,
  /// The buttons on the win and game over screens.
  pub choices: [Rect; 2],
  /// Always reserved, so nothing jumps when the figures appear.
  pub note: Rect,
  /// Figures side by side in `note`.
  pub columns: usize,
  /// Cells per side of the board.
  pub count: usize,
  pub gap: f64,
  pub tile: f64,
}

impl Layout {
  /// For a page of `width` by `height` and a board with `count` cells per side.
  pub fn new(width: f64, height: f64, count: usize) -> Self {
    if width > height && width >= 440.0 {
      Self::landscape(width, height, count)
    } else {
      Self::portrait(width, height, count)
    }
  }

  fn landscape(width: f64, height: f64, count: usize) -> Self {
    let sidebar = (height * 0.3).clamp(SIDEBAR_WIDTH, MAX_SIDEBAR_WIDTH);
    let side = (height - 2.0 * SPACE)
      .min(width - sidebar - 3.0 * SPACE)
      .clamp(MIN_BOARD, MAX_BOARD);
    let column_gap = (width - sidebar - side - 2.0 * SPACE).clamp(SPACE, 3.0 * SPACE);
    let x = (width - sidebar - column_gap - side) / 2.0;
    let title = (height * 0.085).clamp(SIDEBAR_TITLE, MAX_SIDEBAR_TITLE);
    let bar = (height * 0.075).clamp(BAR, MAX_BAR);
    // A phone on its side has just enough height for smaller buttons.
    let (gap, button) = if height < 392.0 {
      (PAIR_GAP, TOUCH)
    } else {
      (SIDEBAR_GAP, bar)
    };
    let buttons = 2.0 * button + PAIR_GAP;
    let used = title + bar + buttons + 2.0 * NOTE_HEIGHT + 3.0 * gap;
    let y = (height - used) / 2.0;
    let scores = y + title + gap;
    let actions = scores + bar + gap;
    let row = |top: f64| Rect::new(x, top, sidebar, button).halves(PAIR_GAP);
    let ([a, b], [c, d]) = (row(actions), row(actions + button + PAIR_GAP));
    let board = Rect::new(x + sidebar + column_gap, (height - side) / 2.0, side, side);
    Self::build(
      Rect::new(x, y, sidebar, title),
      Rect::new(x, scores, sidebar, bar),
      board,
      [a, b, c, d],
      Rect::new(x, actions + buttons + gap, sidebar, 2.0 * NOTE_HEIGHT),
      3,
      count,
    )
  }

  fn portrait(width: f64, height: f64, count: usize) -> Self {
    let least = 2.0 * BAR + NOTE_HEIGHT + 5.0 * SPACE;
    let side = (width - 2.0 * EDGE)
      .min(height - least)
      .clamp(MIN_BOARD, MAX_BOARD);
    let tall = height - side >= least + TALL_TITLE + 2.0 * SPACE;
    let bar = ((height - side) * 0.18).clamp(BAR, MAX_BAR);
    // The same space between all rows and, as far as it goes, around them.
    let (header, spaces) = if tall { (TALL_TITLE, 6.0) } else { (0.0, 5.0) };
    let rows = header + side + 2.0 * bar + NOTE_HEIGHT;
    let space = ((height - rows) / spaces).clamp(SPACE, MAX_SPACE);
    // Slightly more above than below, so the buttons sit near the thumb.
    let y = ((height - rows - (spaces - 2.0) * space) * 0.55).max(SPACE);
    let x = (width - side) / 2.0;
    let (title, scores) = if tall {
      (
        Rect::new(x, y, side, TALL_TITLE),
        Rect::new(x, y + TALL_TITLE + space, side, bar),
      )
    } else {
      let scores = (side * 0.54).clamp(152.0, 224.0).min(side);
      (
        Rect::new(x, y, side - scores - SPACE, bar),
        Rect::new(x + side - scores, y, scores, bar),
      )
    };
    let board = Rect::new(x, scores.y + bar + space, side, side);
    let actions = Rect::new(x, board.y + side + space, side, bar);
    let note = Rect::new(x, actions.y + bar + space, side, NOTE_HEIGHT);
    let [left, right] = actions.halves(PAIR_GAP);
    let ([a, b], [c, d]) = (left.halves(PAIR_GAP), right.halves(PAIR_GAP));
    Self::build(title, scores, board, [a, b, c, d], note, 6, count)
  }

  fn build(
    title: Rect,
    scores: Rect,
    board: Rect,
    actions: [Rect; 4],
    note: Rect,
    columns: usize,
    count: usize,
  ) -> Self {
    // Tiles are 8.75 times as wide as the gaps between them, whatever the size.
    let gap = board.w / (count as f64 * 9.75 + 1.0);
    let (x, y) = board.centre();
    let choices = (board.w - 2.0 * SPACE).min(364.0);
    Self {
      title,
      scores: scores.halves(PAIR_GAP),
      board,
      actions,
      setup: Setup::new(board),
      choices: Rect::new(x - choices / 2.0, y + SPACE, choices, BAR).halves(SPACE),
      note,
      columns,
      count,
      gap,
      tile: gap * 8.75,
    }
  }

  /// Whether numbers fit on the tiles; otherwise they are plain squares.
  pub fn readable(&self) -> bool {
    self.tile >= READABLE
  }

  /// Whether tiles are at least large enough to keep the gaps between them.
  pub fn separate(&self) -> bool {
    self.tile >= SEPARATE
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
