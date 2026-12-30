//! Finds the best move. The classic board gets an expectimax search over packed 64-bit boards;
//! other sizes use the same judgement of a line with a shallower search over plain cells.
//!
//! The weights come from Robert Xiao's 2048 AI (MIT, github.com/nneonneo/2048-ai).

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use crate::game::{Dir, Game, SIDE, cell_at};

const ALIVE: f64 = 200_000.0;
const EMPTY: f64 = 270.0;
const MERGES: f64 = 700.0;
const MONOTONY: f64 = 47.0;
const SUM: f64 = 11.0;

/// Positions one search may look at before it settles for the depth it has reached.
const NODES: u32 = 200_000;
const MAX_DEPTH: u32 = 8;
/// Lines of play less likely than this are not followed further.
const UNLIKELY: f64 = 0.0001;
/// Tiles of this exponent no longer merge.
const MAX_EXPONENT: u8 = 30;
/// Largest exponent a packed cell can hold.
const PACKED_MAX: u32 = 15;
const ROWS: usize = 1 << 16;
/// Boards up to this side also look at where the next tile may appear.
const SEARCHED_SIDE: usize = 20;
/// Cells tried for the next tile on those boards.
const SAMPLES: usize = 6;

/// Powers of every exponent. Only exactly rounded operations, so that the same board gets the same
/// move on every device and in every language.
struct Powers {
  sum: [f64; 32],
  monotony: [f64; 32],
}

fn cube(exponent: usize) -> f64 {
  (exponent * exponent * exponent) as f64
}

impl Powers {
  fn new() -> Self {
    Self {
      sum: std::array::from_fn(|exponent| cube(exponent) * (exponent as f64).sqrt()),
      monotony: std::array::from_fn(|exponent| cube(exponent) * exponent as f64),
    }
  }

  /// How promising one row or column is: room, possible merges, and values in order.
  fn judge(&self, line: &[u8]) -> f64 {
    let mut judge = Judge::default();
    for &exponent in line {
      judge.see(self, exponent);
    }
    judge.verdict()
  }
}

/// Looks at one row or column cell by cell, so that columns can be judged in reading order too.
#[derive(Clone, Copy, Default)]
struct Judge {
  sum: f64,
  empty: f64,
  merges: f64,
  rising: f64,
  falling: f64,
  /// Further tiles equal to the last one seen.
  run: f64,
  last_tile: u8,
  before: Option<u8>,
}

impl Judge {
  fn see(&mut self, powers: &Powers, exponent: u8) {
    let at = usize::from(exponent);
    self.sum += powers.sum[at];
    if exponent == 0 {
      self.empty += 1.0;
    } else if exponent == self.last_tile {
      self.run += 1.0;
    } else {
      self.close_run();
      self.last_tile = exponent;
    }
    if let Some(before) = self.before {
      let step = powers.monotony[usize::from(before)] - powers.monotony[at];
      if step > 0.0 {
        self.falling += step;
      } else {
        self.rising -= step;
      }
    }
    self.before = Some(exponent);
  }

  fn close_run(&mut self) {
    if self.run > 0.0 {
      self.merges += 1.0 + self.run;
      self.run = 0.0;
    }
  }

  fn verdict(mut self) -> f64 {
    self.close_run();
    ALIVE + EMPTY * self.empty + MERGES * self.merges
      - MONOTONY * self.rising.min(self.falling)
      - SUM * self.sum
  }
}

/// Good enough for keys that are already well mixed boards.
#[derive(Default)]
struct BoardHasher(u64);

impl Hasher for BoardHasher {
  fn finish(&self) -> u64 {
    self.0
  }

  fn write(&mut self, bytes: &[u8]) {
    for chunk in bytes.chunks(8) {
      let mut word = [0; 8];
      word[..chunk.len()].copy_from_slice(chunk);
      let mixed = (self.0 ^ u64::from_le_bytes(word)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
      self.0 = mixed ^ (mixed >> 32);
    }
  }
}

type Seen = HashMap<u64, (u32, f64), BuildHasherDefault<BoardHasher>>;

pub struct Solver {
  powers: Powers,
  /// Every possible row after a slide to the left, and to the right.
  left: Vec<u16>,
  right: Vec<u16>,
  scores: Vec<f64>,
  seen: Seen,
  nodes: u32,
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
  let mut place = 0;
  let mut open = false;
  for cell in unpack(row).into_iter().filter(|&cell| cell > 0) {
    if open && out[place - 1] == cell && u32::from(cell) < PACKED_MAX {
      out[place - 1] += 1;
      open = false;
    } else {
      out[place] = cell;
      place += 1;
      open = true;
    }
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

fn exponents(game: &Game) -> Vec<u8> {
  let exponent =
    |cell: &Option<crate::game::Tile>| cell.map_or(0, |tile| tile.value.trailing_zeros() as u8);
  game.cells.iter().map(exponent).collect()
}

/// The first of the best-rated moves.
fn best(rated: impl Iterator<Item = (Dir, f64)>) -> Option<Dir> {
  rated
    .reduce(|best, next| if next.1 > best.1 { next } else { best })
    .map(|(dir, _)| dir)
}

impl Default for Solver {
  fn default() -> Self {
    let powers = Powers::new();
    let mirror = |row: u16| {
      let [a, b, c, d] = unpack(row);
      pack([d, c, b, a])
    };
    let rows = || 0..=u16::MAX;
    let mut left = Vec::with_capacity(ROWS);
    left.extend(rows().map(slide_row));
    let mut right = Vec::with_capacity(ROWS);
    right.extend(rows().map(|row| mirror(left[usize::from(mirror(row))])));
    let mut scores = Vec::with_capacity(ROWS);
    scores.extend(rows().map(|row| powers.judge(&unpack(row))));
    Self {
      powers,
      left,
      right,
      scores,
      seen: Seen::default(),
      nodes: 0,
    }
  }
}

impl Solver {
  /// The best move, or `None` if there is none left.
  pub fn best(&mut self, game: &Game) -> Option<Dir> {
    let cells = exponents(game);
    let fits = cells.iter().all(|&cell| u32::from(cell) <= PACKED_MAX);
    if game.side != SIDE || !fits {
      return self.best_on_any(game.side, &cells);
    }
    let board = cells
      .iter()
      .rev()
      .fold(0, |board, &cell| board << 4 | u64::from(cell));
    self.nodes = 0;
    let mut choice = None;
    for depth in 1..=MAX_DEPTH {
      let before = self.nodes;
      self.seen.clear();
      choice = best(Dir::ALL.into_iter().filter_map(|dir| {
        let next = self.slide(board, dir);
        (next != board).then(|| (dir, self.after_move(next, depth, 1.0)))
      }));
      // One level deeper costs about as much again, several times over.
      if (self.nodes - before) * 6 > NODES {
        break;
      }
    }
    choice
  }

  fn slide(&self, board: u64, dir: Dir) -> u64 {
    let table = match dir {
      Dir::Left | Dir::Up => &self.left,
      Dir::Right | Dir::Down => &self.right,
    };
    let along = |board: u64| {
      (0..4).fold(0, |out, i| {
        out | u64::from(table[row(board, i)]) << (16 * i)
      })
    };
    match dir {
      Dir::Left | Dir::Right => along(board),
      Dir::Up | Dir::Down => transpose(along(transpose(board))),
    }
  }

  fn judge(&self, board: u64) -> f64 {
    let rows = |board: u64| (0..4).map(move |i| self.scores[row(board, i)]);
    rows(board).chain(rows(transpose(board))).sum()
  }

  /// Average outcome over every tile that may appear on `board`.
  fn after_move(&mut self, board: u64, depth: u32, chance: f64) -> f64 {
    self.nodes += 1;
    if depth == 0 || chance < UNLIKELY {
      return self.judge(board);
    }
    if let Some(&(seen, value)) = self.seen.get(&board)
      && seen >= depth
    {
      return value;
    }
    let empty = count_empty(board) as f64;
    let chance = chance / empty;
    let mut total = 0.0;
    for shift in (0..64).step_by(4) {
      if board >> shift & 15 == 0 {
        total += 0.9 * self.best_reply(board | 1 << shift, depth - 1, chance * 0.9);
        total += 0.1 * self.best_reply(board | 2 << shift, depth - 1, chance * 0.1);
      }
    }
    let value = total / empty;
    self.seen.insert(board, (depth, value));
    value
  }

  /// 0 when the game is lost, which is worse than any living board.
  fn best_reply(&mut self, board: u64, depth: u32, chance: f64) -> f64 {
    Dir::ALL.into_iter().fold(0.0, |best: f64, dir| {
      let next = self.slide(board, dir);
      if next == board {
        best
      } else {
        best.max(self.after_move(next, depth, chance))
      }
    })
  }

  fn best_on_any(&self, side: usize, cells: &[u8]) -> Option<Dir> {
    let depth = match side {
      0..=3 => 3,
      4..=8 => 2,
      9..=SEARCHED_SIDE => 1,
      _ => 0,
    };
    best(Dir::ALL.into_iter().filter_map(|dir| {
      let next = slide_cells(side, cells, dir)?;
      Some((dir, self.sampled(side, next, depth)))
    }))
  }

  /// Like `after_move`, but only a few evenly spread cells stand for all empty ones.
  fn sampled(&self, side: usize, mut cells: Vec<u8>, depth: u32) -> f64 {
    if depth == 0 {
      return self.judge_cells(side, &cells);
    }
    let empty: Vec<usize> = (0..cells.len()).filter(|&at| cells[at] == 0).collect();
    let step = empty.len().div_ceil(SAMPLES);
    let mut total = 0.0;
    let mut tried = 0.0;
    for &at in empty.iter().step_by(step) {
      cells[at] = 1;
      let replies = Dir::ALL.into_iter().filter_map(|dir| {
        let next = slide_cells(side, &cells, dir)?;
        Some(self.sampled(side, next, depth - 1))
      });
      total += replies.fold(0.0, f64::max);
      tried += 1.0;
      cells[at] = 0;
    }
    total / tried
  }

  fn judge_cells(&self, side: usize, cells: &[u8]) -> f64 {
    let rows = cells.chunks_exact(side);
    let mut total: f64 = rows.clone().map(|row| self.powers.judge(row)).sum();
    // All columns at once, because jumping from row to row is slow on large boards.
    let mut columns = vec![Judge::default(); side];
    for row in rows {
      for (column, &exponent) in columns.iter_mut().zip(row) {
        column.see(&self.powers, exponent);
      }
    }
    for column in columns {
      total += column.verdict();
    }
    total
  }
}

/// Where the next tile of a line goes, and the tile it could merge with.
#[derive(Clone, Copy, Default)]
struct Slot {
  place: usize,
  last: u8,
}

impl Slot {
  /// Puts `cell` into the line and returns its position there.
  fn take(&mut self, cell: u8) -> (usize, u8) {
    if cell == self.last && cell < MAX_EXPONENT {
      self.last = 0;
      return (self.place - 1, cell + 1);
    }
    self.place += 1;
    self.last = cell;
    (self.place - 1, cell)
  }
}

/// `None` if nothing moves.
fn slide_cells(side: usize, cells: &[u8], dir: Dir) -> Option<Vec<u8>> {
  let mut out = vec![0; cells.len()];
  let mut slots = vec![Slot::default(); side];
  let vertical = matches!(dir, Dir::Up | Dir::Down);
  // Row by row in both cases: a move up or down then fills all columns at once.
  for outer in 0..side {
    for inner in 0..side {
      let (line, pos) = if vertical {
        (inner, outer)
      } else {
        (outer, inner)
      };
      let cell = cells[cell_at(side, dir, line, pos)];
      if cell > 0 {
        let (place, value) = slots[line].take(cell);
        out[cell_at(side, dir, line, place)] = value;
      }
    }
  }
  (out != cells).then_some(out)
}
