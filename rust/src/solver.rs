//! Finds the best move. The classic board gets an expectimax search over packed 64-bit boards;
//! other sizes use the same judgement of a line with a shallower search over plain cells. All
//! judgements are whole numbers, so that every device and every language finds the same moves.
//!
//! The weights come from Robert Xiao's 2048 AI (MIT, github.com/nneonneo/2048-ai).

use crate::game::{Dir, Game, MAX_VALUE, SIDE, Tile};

const ALIVE: i64 = 200_000;
const EMPTY: i64 = 270;
const MERGES: i64 = 700;
const MONOTONY: i64 = 47;
const SUM: i64 = 11;

/// Positions one search may look at before it settles for the depth it has reached.
const NODES: u32 = 200_000;
const MAX_DEPTH: u32 = 8;
/// Lines of play less likely than this are not followed further.
const UNLIKELY: f64 = 0.0001;
/// Tiles of this exponent no longer merge.
const MAX_EXPONENT: u8 = MAX_VALUE.trailing_zeros() as u8;
/// Largest exponent a packed cell can hold.
const PACKED_MAX: u8 = 15;
const ROWS: usize = 1 << 16;
/// Slots of an empty `Seen`; always a power of two.
const SLOTS: usize = 1 << 14;
/// Cells tried for the next tile on boards that are not packed.
const SAMPLES: usize = 6;
/// Boards up to this side are judged as a whole, larger ones by a few bands of their lines.
const WHOLE_SIDE: usize = BANDS * BAND;
const BANDS: usize = 8;
/// Lines in each band.
const BAND: usize = 25;

/// What a cell adds to the judgement, and the height whose ups and downs count as disorder.
struct Weights {
  worth: [i64; 32],
  height: [i32; 32],
}

impl Weights {
  fn new() -> Self {
    let cube = |exponent: usize| exponent * exponent * exponent;
    Self {
      worth: std::array::from_fn(|exponent| {
        if exponent == 0 {
          return EMPTY;
        }
        // Rounded, because the last bits of a root may differ between devices.
        let power = cube(exponent) as f64 * (exponent as f64).sqrt();
        -SUM * (power + 0.5).floor() as i64
      }),
      height: std::array::from_fn(|exponent| (cube(exponent) * exponent) as i32),
    }
  }
}

/// Looks at one row or column cell by cell, so that columns can be judged in reading order too.
#[derive(Clone, Copy)]
struct Line {
  first: i32,
  before: i32,
  /// All ups and downs between neighbours together.
  steps: i32,
  /// Tiles that have an equal one next to them.
  merges: i32,
  last_tile: u8,
  /// The last tile has already counted as one of an equal pair.
  paired: bool,
}

impl Line {
  const fn new(height: i32) -> Self {
    Self {
      first: height,
      before: height,
      steps: 0,
      merges: 0,
      last_tile: 0,
      paired: false,
    }
  }

  #[inline]
  fn see(&mut self, exponent: u8, height: i32) {
    self.steps += (height - self.before).abs();
    self.before = height;
    if exponent == 0 {
      return;
    }
    let equal = exponent == self.last_tile;
    self.merges += i32::from(equal) * (2 - i32::from(self.paired));
    self.paired = equal;
    self.last_tile = exponent;
  }

  /// How promising the line is, apart from the worth of its cells.
  fn verdict(self) -> i64 {
    // All ups less all downs is last less first, which leaves the smaller of the two.
    let disorder = (self.steps - (self.before - self.first).abs()) / 2;
    ALIVE + MERGES * i64::from(self.merges) - MONOTONY * i64::from(disorder)
  }
}

/// What the search already knows about a board.
#[derive(Clone, Copy, Default)]
struct Slot {
  board: u64,
  value: f64,
  /// Search round times 16 plus depth; slots of an earlier round count as free.
  stamp: u64,
}

/// A hash table with open addressing, which can be emptied without touching its memory.
struct Seen {
  slots: Vec<Slot>,
  used: usize,
  round: u64,
}

impl Seen {
  fn new() -> Self {
    Self {
      slots: vec![Slot::default(); SLOTS],
      used: 0,
      round: 0,
    }
  }

  const fn clear(&mut self) {
    self.used = 0;
    self.round += 16;
  }

  /// The slot that holds `board`, or the free one it belongs in.
  fn find(&self, board: u64) -> usize {
    let mask = self.slots.len() - 1;
    let mixed = board.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut at = (mixed ^ (mixed >> 32)) as usize & mask;
    while self.slots[at].stamp >= self.round && self.slots[at].board != board {
      at = (at + 1) & mask;
    }
    at
  }

  fn put(&mut self, board: u64, depth: u32, value: f64) {
    if self.used * 2 >= self.slots.len() {
      let size = self.slots.len() * 2;
      let old = std::mem::replace(&mut self.slots, vec![Slot::default(); size]);
      for slot in old.into_iter().filter(|slot| slot.stamp >= self.round) {
        let at = self.find(slot.board);
        self.slots[at] = slot;
      }
    }
    let at = self.find(board);
    self.used += usize::from(self.slots[at].stamp < self.round);
    let stamp = self.round + u64::from(depth);
    self.slots[at] = Slot {
      board,
      value,
      stamp,
    };
  }
}

/// A packed board and its transpose: moves up and down slide the rows of the transpose.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Packed {
  rows: u64,
  columns: u64,
}

type Table<T> = Box<[T; ROWS]>;

/// Everything about packed rows, by row.
struct Tables {
  /// The row after a slide to the left, and to the right.
  left: Table<u16>,
  right: Table<u16>,
  scores: Table<i32>,
}

fn table<T: std::fmt::Debug>(of: impl FnMut(u16) -> T) -> Table<T> {
  let rows: Vec<T> = (0..=u16::MAX).map(of).collect();
  rows.try_into().expect("one entry for each row")
}

/// Cells of a part of a board, row by row, and what the search needs to work on them.
#[derive(Default)]
struct Part {
  width: usize,
  cells: Vec<u8>,
  lines: Vec<Line>,
  slides: Vec<Slide>,
}

pub struct Solver {
  weights: Weights,
  tables: Tables,
  seen: Seen,
  nodes: u32,
  /// The board to move on, then one for every slide that is tried after the other.
  parts: Vec<Part>,
}

const fn unpack(row: u16) -> [u8; 4] {
  [
    (row & 15) as u8,
    (row >> 4 & 15) as u8,
    (row >> 8 & 15) as u8,
    (row >> 12) as u8,
  ]
}

fn pack(cells: [u8; 4]) -> u16 {
  cells
    .iter()
    .rev()
    .fold(0, |row, &cell| row << 4 | u16::from(cell))
}

/// Slides one packed row towards its first cell.
fn slide_row(row: u16) -> u16 {
  let mut out = [0; 4];
  let mut slide = Slide::default();
  for cell in unpack(row).into_iter().filter(|&cell| cell > 0) {
    let value = slide.take(cell, PACKED_MAX);
    out[slide.place - 1] = value;
  }
  pack(out)
}

const fn row(board: u64, index: u32) -> usize {
  (board >> (16 * index) & 0xffff) as usize
}

/// Swaps rows and columns.
const fn transpose(board: u64) -> u64 {
  let a = board & 0xF0F0_0F0F_F0F0_0F0F
    | (board & 0x0000_F0F0_0000_F0F0) << 12
    | (board & 0x0F0F_0000_0F0F_0000) >> 12;
  a & 0xFF00_FF00_00FF_00FF | (a & 0x00FF_00FF_0000_0000) >> 24 | (a & 0x0000_0000_FF00_FF00) << 24
}

const fn count_empty(board: u64) -> u32 {
  let any = board | board >> 1 | board >> 2 | board >> 3;
  16 - (any & 0x1111_1111_1111_1111).count_ones()
}

/// Spreads a row over the four rows that cross it.
const fn spread(row: u16) -> u64 {
  let row = row as u64;
  (row | row << 12 | row << 24 | row << 36) & 0x000F_000F_000F_000F
}

/// The first of the best-rated moves.
fn best(rated: impl Iterator<Item = (Dir, f64)>) -> Option<Dir> {
  rated
    .reduce(|best, next| if next.1 > best.1 { next } else { best })
    .map(|(dir, _)| dir)
}

impl Tables {
  fn new(weights: &Weights) -> Self {
    let mirror = |row: u16| {
      let [a, b, c, d] = unpack(row);
      pack([d, c, b, a])
    };
    let score = |row: u16| {
      let cells = unpack(row);
      let height = |cell: u8| weights.height[usize::from(cell)];
      let mut line = Line::new(height(cells[0]));
      let mut worth = 0;
      for cell in cells {
        line.see(cell, height(cell));
        worth += weights.worth[usize::from(cell)];
      }
      (line.verdict() + worth) as i32
    };
    Self {
      left: table(slide_row),
      right: table(|row| mirror(slide_row(mirror(row)))),
      scores: table(score),
    }
  }

  #[inline]
  fn slide(&self, board: Packed, dir: Dir) -> Packed {
    let along = |table: &[u16; ROWS], board: u64| {
      (0..4).fold(0, |out, i| {
        out | u64::from(table[row(board, i)]) << (16 * i)
      })
    };
    let table = match dir {
      Dir::Left | Dir::Up => &self.left,
      Dir::Right | Dir::Down => &self.right,
    };
    match dir {
      Dir::Left | Dir::Right => {
        let rows = along(table, board.rows);
        let columns = transpose(rows);
        Packed { rows, columns }
      }
      Dir::Up | Dir::Down => {
        let columns = along(table, board.columns);
        let rows = transpose(columns);
        Packed { rows, columns }
      }
    }
  }

  /// Judgement of all rows of `board`.
  #[inline]
  fn rate(&self, board: u64) -> i32 {
    (0..4).map(|i| self.scores[row(board, i)]).sum()
  }
}

/// A board after sliding its rows one way, prepared for one more tile in any of them.
struct Reply<'a> {
  slide: &'a [u16; ROWS],
  slid: [u16; 4],
  /// The columns after the slide.
  across: u64,
  /// Judgement of the rows after the slide, without row `y`.
  others: [i32; 4],
  /// Whether a row other than `y` moves.
  moves: [bool; 4],
}

impl<'a> Reply<'a> {
  fn new(tables: &Tables, slide: &'a [u16; ROWS], board: u64) -> Self {
    let rows: [usize; 4] = std::array::from_fn(|y| row(board, y as u32));
    let slid = rows.map(|row| slide[row]);
    let scores = slid.map(|row| tables.scores[usize::from(row)]);
    let total: i32 = scores.iter().sum();
    let moving = rows
      .iter()
      .zip(slid)
      .map(|(&row, slid)| row != usize::from(slid));
    let moving: u32 = moving
      .enumerate()
      .map(|(y, moves)| u32::from(moves) << y)
      .sum();
    Self {
      slide,
      slid,
      across: (0..4).fold(0, |all, y| all | spread(slid[y]) << (4 * y)),
      others: scores.map(|score| total - score),
      moves: std::array::from_fn(|y| moving & !(1 << y) != 0),
    }
  }

  /// Judgement of the slide when row `y` holds `row` instead; 0 if nothing moves.
  #[inline]
  fn rate(&self, tables: &Tables, y: usize, row: u16) -> i32 {
    let slid = self.slide[usize::from(row)];
    if slid == row && !self.moves[y] {
      return 0;
    }
    let across = self.across ^ spread(slid ^ self.slid[y]) << (4 * y);
    self.others[y] + tables.scores[usize::from(slid)] + tables.rate(across)
  }
}

impl Default for Solver {
  fn default() -> Self {
    let weights = Weights::new();
    Self {
      tables: Tables::new(&weights),
      weights,
      seen: Seen::new(),
      nodes: 0,
      parts: Vec::new(),
    }
  }
}

impl Solver {
  /// The best move, or `None` if there is none left.
  pub fn best(&mut self, game: &Game) -> Option<Dir> {
    if game.side > WHOLE_SIDE
      && let Some(dir) = self.best_by_bands(game)
    {
      return Some(dir);
    }
    let whole = Area {
      first: 0,
      width: game.side,
      height: game.side,
    };
    if self.parts.is_empty() {
      self.parts.resize_with(5, Part::default);
    }
    self.parts[0].load(game, &whole);
    let cells = &self.parts[0].cells;
    if game.side == SIDE && cells.iter().all(|&cell| cell <= PACKED_MAX) {
      let pack = |board, &cell| board << 4 | u64::from(cell);
      let rows = cells.iter().rev().fold(0, pack);
      return self.best_packed(rows);
    }
    self.best_on_any()
  }

  fn best_packed(&mut self, rows: u64) -> Option<Dir> {
    let board = Packed {
      rows,
      columns: transpose(rows),
    };
    self.nodes = 0;
    let mut choice = None;
    for depth in 1..=MAX_DEPTH {
      let before = self.nodes;
      self.seen.clear();
      choice = best(Dir::ALL.into_iter().filter_map(|dir| {
        let next = self.tables.slide(board, dir);
        (next != board).then(|| (dir, self.after_move(next, depth, 1.0)))
      }));
      // One level deeper costs about as much again, several times over.
      if (self.nodes - before) * 6 > NODES {
        break;
      }
    }
    choice
  }

  /// Average outcome over every tile that may appear on `board`.
  fn after_move(&mut self, board: Packed, depth: u32, chance: f64) -> f64 {
    self.nodes += 1;
    if chance < UNLIKELY {
      return f64::from(self.tables.rate(board.rows) + self.tables.rate(board.columns));
    }
    let known = self.seen.slots[self.seen.find(board.rows)];
    if known.stamp >= self.seen.round + u64::from(depth) {
      return known.value;
    }
    let empty = count_empty(board.rows);
    let value = if depth == 1 {
      // About as many positions as the four replies to either tile lead to.
      self.nodes += 6 * empty;
      self.last_level(board)
    } else {
      let chance = chance / f64::from(empty);
      let mut total = 0.0;
      for at in 0..16 {
        if board.rows >> (4 * at) & 15 == 0 {
          let with = |exponent: u64| Packed {
            rows: board.rows | exponent << (4 * at),
            columns: board.columns | exponent << (16 * (at % 4) + at / 4 * 4),
          };
          total += 0.9 * self.best_reply(with(1), depth - 1, chance * 0.9);
          total += 0.1 * self.best_reply(with(2), depth - 1, chance * 0.1);
        }
      }
      total / f64::from(empty)
    };
    self.seen.put(board.rows, depth, value);
    value
  }

  /// The same for the last tile of the search, where nearly all the time goes. A tile changes only
  /// one row and one column, so the other lines are worked out once for all of them.
  fn last_level(&self, board: Packed) -> f64 {
    let tables = &self.tables;
    let replies = |board| [&*tables.left, &*tables.right].map(|to| Reply::new(tables, to, board));
    let along = replies(board.rows);
    let down = replies(board.columns);
    let (mut twos, mut fours, mut empty) = (0, 0, 0);
    for y in 0..4 {
      let cells = row(board.rows, y as u32) as u16;
      for x in 0..4 {
        if cells >> (4 * x) & 15 != 0 {
          continue;
        }
        let crossing = row(board.columns, x as u32) as u16;
        let best = |exponent: u16| {
          let (cells, crossing) = (cells | exponent << (4 * x), crossing | exponent << (4 * y));
          let [left, right] = &along;
          let [up, down] = &down;
          let sideways = left
            .rate(tables, y, cells)
            .max(right.rate(tables, y, cells));
          let upright = up
            .rate(tables, x, crossing)
            .max(down.rate(tables, x, crossing));
          i64::from(sideways.max(upright).max(0))
        };
        twos += best(1);
        fours += best(2);
        empty += 1;
      }
    }
    // Whole numbers until here, so the order of the cells cannot matter.
    (9 * twos + fours) as f64 / f64::from(10 * empty)
  }

  /// 0 when the game is lost, which is worse than any living board.
  fn best_reply(&mut self, board: Packed, depth: u32, chance: f64) -> f64 {
    Dir::ALL.into_iter().fold(0.0, |best: f64, dir| {
      let next = self.tables.slide(board, dir);
      if next == board {
        best
      } else {
        best.max(self.after_move(next, depth, chance))
      }
    })
  }

  fn best_on_any(&mut self) -> Option<Dir> {
    let depth = match self.parts[0].width {
      0..=3 => 3,
      4..=8 => 2,
      9..=20 => 1,
      _ => 0,
    };
    let weights = &self.weights;
    let (board, next) = self.parts.split_first_mut()?;
    best(Dir::ALL.into_iter().filter_map(|dir| {
      let rate = |next: &mut [Part]| sampled(weights, next, depth);
      board
        .slide_into(&mut next[0], dir)
        .then(|| (dir, rate(next)))
    }))
  }

  /// The move that improves a few bands of lines most: on a large board they stand for all others.
  /// `None` if nothing moves in any of them.
  fn best_by_bands(&mut self, game: &Game) -> Option<Dir> {
    let side = game.side;
    let (mut band, mut next) = (Part::default(), Part::default());
    let gains = Dir::ALL.chunks(2).flat_map(|dirs| {
      let mut gains = [None; 2];
      for index in 0..BANDS {
        let start = index * (side - BAND) / (BANDS - 1);
        band.load(game, &Area::band(side, dirs[0], start));
        let before = band.judge(&self.weights);
        for (gain, &dir) in gains.iter_mut().zip(dirs) {
          if band.slide_into(&mut next, dir) {
            *gain = Some(gain.unwrap_or(0) + next.judge(&self.weights) - before);
          }
        }
      }
      dirs.iter().zip(gains)
    });
    best(gains.filter_map(|(&dir, gain)| Some((dir, gain? as f64))))
  }
}

/// Average outcome over a few evenly spread cells that stand for all empty ones. The first part is
/// the board, the others have room for what follows.
fn sampled(weights: &Weights, parts: &mut [Part], depth: u32) -> f64 {
  let Some((board, next)) = parts.split_first_mut() else {
    return 0.0;
  };
  if depth == 0 {
    return board.judge(weights) as f64;
  }
  let empty = board.cells.iter().filter(|&&cell| cell == 0).count();
  let step = empty.div_ceil(SAMPLES);
  let mut total = 0.0;
  let mut hole = 0;
  for at in 0..board.cells.len() {
    if board.cells[at] != 0 {
      continue;
    }
    if hole % step == 0 {
      board.cells[at] = 1;
      total += Dir::ALL.into_iter().fold(0.0, |best: f64, dir| {
        if board.slide_into(&mut next[0], dir) {
          best.max(sampled(weights, next, depth - 1))
        } else {
          best
        }
      });
      board.cells[at] = 0;
    }
    hole += 1;
  }
  total / empty.div_ceil(step) as f64
}

/// Some neighbouring lines of a board.
struct Area {
  first: usize,
  width: usize,
  height: usize,
}

impl Area {
  /// The band of lines that slide along `dir`, from line `start` on.
  const fn band(side: usize, dir: Dir, start: usize) -> Self {
    match dir {
      Dir::Up | Dir::Down => Self {
        first: start,
        width: BAND,
        height: side,
      },
      Dir::Left | Dir::Right => Self {
        first: start * side,
        width: side,
        height: BAND,
      },
    }
  }
}

impl Part {
  fn load(&mut self, game: &Game, area: &Area) {
    let exponent = |cell: &Option<Tile>| cell.map_or(0, |tile| tile.value.trailing_zeros() as u8);
    self.width = area.width;
    self.cells.clear();
    let rows = game.cells[area.first..].chunks(game.side).take(area.height);
    for row in rows {
      self.cells.extend(row[..area.width].iter().map(exponent));
    }
  }

  fn judge(&mut self, weights: &Weights) -> i64 {
    let height = |cell: u8| weights.height[usize::from(cell)];
    self.lines.clear();
    let top = &self.cells[..self.width];
    self
      .lines
      .extend(top.iter().map(|&cell| Line::new(height(cell))));
    let mut total = 0;
    // All columns at once, because jumping from row to row is slow on large boards.
    for row in self.cells.chunks_exact(self.width) {
      let mut line = Line::new(height(row[0]));
      let mut worth = 0;
      for (&cell, column) in row.iter().zip(&mut self.lines) {
        let height = height(cell);
        line.see(cell, height);
        column.see(cell, height);
        worth += weights.worth[usize::from(cell)];
      }
      total += line.verdict() + 2 * worth;
    }
    total
      + self
        .lines
        .iter()
        .map(|column| column.verdict())
        .sum::<i64>()
  }

  /// Fills `out` with the cells after a move; false if nothing moves.
  fn slide_into(&mut self, out: &mut Self, dir: Dir) -> bool {
    let width = self.width;
    out.width = width;
    out.cells.clear();
    out.cells.resize(self.cells.len(), 0);
    let mut moved = false;
    match dir {
      Dir::Left | Dir::Right => {
        let rows = self.cells.chunks_exact(width);
        for (row, out) in rows.zip(out.cells.chunks_exact_mut(width)) {
          let mut slide = Slide::default();
          let mut put = |pos: usize, cell: u8, out: &mut [u8], at: fn(usize, usize) -> usize| {
            if cell > 0 {
              let value = slide.take(cell, MAX_EXPONENT);
              out[at(width, slide.place)] = value;
              moved |= slide.place != pos + 1 || value != cell;
            }
          };
          if dir == Dir::Left {
            for (pos, &cell) in row.iter().enumerate() {
              put(pos, cell, out, |_, place| place - 1);
            }
          } else {
            for (pos, &cell) in row.iter().rev().enumerate() {
              put(pos, cell, out, |width, place| width - place);
            }
          }
        }
      }
      // Row by row as well, which fills all columns at once.
      Dir::Up | Dir::Down => {
        let height = self.cells.len() / width;
        self.slides.clear();
        self.slides.resize(width, Slide::default());
        for pos in 0..height {
          let from = |pos: usize| if dir == Dir::Up { pos } else { height - 1 - pos } * width;
          let row = &self.cells[from(pos)..][..width];
          for (x, (&cell, slide)) in row.iter().zip(&mut self.slides).enumerate() {
            if cell > 0 {
              let value = slide.take(cell, MAX_EXPONENT);
              out.cells[from(slide.place - 1) + x] = value;
              moved |= slide.place != pos + 1 || value != cell;
            }
          }
        }
      }
    }
    moved
  }
}

/// A line of cells while it slides.
#[derive(Clone, Copy, Default)]
struct Slide {
  /// Cells that are filled so far.
  place: usize,
  /// The tile the next one could merge with.
  open: u8,
}

impl Slide {
  /// Takes `cell` into the line and returns what the last filled cell holds now.
  #[inline]
  const fn take(&mut self, cell: u8, most: u8) -> u8 {
    if cell == self.open && cell < most {
      self.open = 0;
      return cell + 1;
    }
    self.place += 1;
    self.open = cell;
    cell
  }
}
