//! Pure 2048 rules: deterministic from the seed held in [`Game::rng`].

/// Side length of the classic board.
pub const SIDE: usize = 4;
pub const MIN_SIDE: usize = 3;
pub const MAX_SIDE: usize = 1000;
/// Nine digits, easy to type on another device.
pub const MAX_SEED: u32 = 999_999_999;
pub const WIN_VALUE: u32 = 2048;
/// Tiles of this value no longer merge, so a value can never overflow.
pub const MAX_VALUE: u32 = 1 << 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
  Up,
  Down,
  Left,
  Right,
}

impl Dir {
  pub const ALL: [Self; 4] = [Self::Up, Self::Down, Self::Left, Self::Right];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
  Playing,
  Won,
  Over,
}

/// A tile with a stable identity, so the view can animate it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
  pub id: u32,
  pub value: u32,
}

/// The cells row by row.
pub type Cells = Vec<Option<Tile>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
  pub side: usize,
  pub cells: Cells,
  /// The same seed, size and moves always give the same game. 0 when unknown.
  pub seed: u32,
  pub moves: u32,
  pub score: u64,
  pub rng: u64,
  pub next_id: u32,
  pub won: bool,
  pub keep_going: bool,
  /// The solver has played in this game, so it does not count towards the best score.
  pub assisted: bool,
}

/// A tile consumed by a merge: it slides into cell `to` and then disappears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ghost {
  pub tile: Tile,
  pub to: usize,
}

/// The way of one tile during a move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trip {
  pub value: u32,
  pub from: usize,
  pub to: usize,
}

/// `SplitMix64` step.
pub const fn mix(seed: u64) -> u64 {
  let z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
  let z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
  let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
  z ^ (z >> 31)
}

/// A short seed drawn from `chance`.
pub const fn short_seed(chance: u64) -> u32 {
  (mix(chance) % 999_999) as u32 + 1
}

/// Cell index of position `pos` in line `line`, counted from the edge the move pushes towards.
pub const fn cell_at(side: usize, dir: Dir, line: usize, pos: usize) -> usize {
  match dir {
    Dir::Left => line * side + pos,
    Dir::Right => line * side + (side - 1 - pos),
    Dir::Up => pos * side + line,
    Dir::Down => (side - 1 - pos) * side + line,
  }
}

impl Game {
  pub fn new(side: usize, seed: u32, first_id: u32) -> Self {
    let mut game = Self {
      side,
      cells: vec![None; side * side],
      seed,
      moves: 0,
      score: 0,
      rng: seed.into(),
      next_id: first_id,
      won: false,
      keep_going: false,
      assisted: false,
    };
    game.spawn();
    game.spawn();
    game
  }

  pub fn largest(&self) -> u32 {
    let values = self.cells.iter().flatten().map(|tile| tile.value);
    values.max().unwrap_or(0)
  }

  pub fn count_empty(&self) -> usize {
    self.cells.iter().filter(|cell| cell.is_none()).count()
  }

  fn random(&mut self, below: u64) -> u64 {
    self.rng = mix(self.rng);
    self.rng % below
  }

  fn tile(&mut self, value: u32) -> Tile {
    let id = self.next_id;
    // A huge board uses up all numbers within the hour; by then the old ones are free again.
    self.next_id = id.wrapping_add(1).max(1);
    Tile { id, value }
  }

  /// New tiles per move: one for every 16 cells, so that large boards fill up like the classic one.
  pub const fn spawns(&self) -> usize {
    let spawns = self.side * self.side / (SIDE * SIDE);
    if spawns == 0 { 1 } else { spawns }
  }

  /// Puts 2s (90 %) and 4s (10 %) on random empty cells, as many as there is room for.
  pub fn spawn(&mut self) {
    // Every cell is written and only empty ones are kept: which cells are empty is unpredictable,
    // so skipping the others would be slower.
    let mut free = vec![0; self.cells.len() + 1];
    let mut count = 0;
    for (at, cell) in (0..).zip(&self.cells) {
      free[count] = at;
      count += usize::from(cell.is_none());
    }
    free.truncate(count);
    for _ in 0..self.spawns().min(free.len()) {
      let at: u32 = free.swap_remove(self.random(free.len() as u64) as usize);
      let value = if self.random(10) == 0 { 4 } else { 2 };
      self.cells[at as usize] = Some(self.tile(value));
    }
  }

  /// A whole turn: slides, then spawns. `None` if nothing moved.
  pub fn turn(&mut self, dir: Dir) -> Option<Vec<Ghost>> {
    let mut ghosts = Vec::new();
    self.play(dir, |pair| ghosts.extend(pair)).then_some(ghosts)
  }

  /// A whole turn without a record of the merged tiles, for boards nobody watches tile by tile.
  pub fn advance(&mut self, dir: Dir) -> bool {
    self.play(dir, |_| ())
  }

  fn play(&mut self, dir: Dir, see: impl FnMut([Ghost; 2])) -> bool {
    let moved = self.slide(dir, see);
    if moved {
      self.spawn();
      self.moves += 1;
    }
    moved
  }

  /// Slides and merges without spawning; false if nothing moved. Each tile merges at most once.
  /// `see` gets the two tiles that each merge consumes.
  pub fn slide(&mut self, dir: Dir, mut see: impl FnMut([Ghost; 2])) -> bool {
    let side = self.side;
    let mut changed = false;
    for line in 0..side {
      // Tiles only move towards the edge, so one pass within the board is enough.
      let (mut place, mut open) = (0, false);
      for pos in 0..side {
        let from = cell_at(side, dir, line, pos);
        let Some(tile) = self.cells[from] else {
          continue;
        };
        if open && tile.value < MAX_VALUE {
          let to = cell_at(side, dir, line, place - 1);
          let partner = self.cells[to].filter(|partner| partner.value == tile.value);
          if let Some(partner) = partner {
            let merged = self.tile(tile.value * 2);
            self.cells[from] = None;
            self.cells[to] = Some(merged);
            self.score += u64::from(merged.value);
            self.won |= merged.value == WIN_VALUE;
            see([Ghost { tile: partner, to }, Ghost { tile, to }]);
            (open, changed) = (false, true);
            continue;
          }
        }
        if place != pos {
          self.cells[from] = None;
          self.cells[cell_at(side, dir, line, place)] = Some(tile);
          changed = true;
        }
        place += 1;
        open = true;
      }
    }
    changed
  }

  /// Where every tile goes when the board slides, for boards too large to follow single tiles.
  pub fn trips(&self, dir: Dir) -> Vec<Trip> {
    let mut trips = Vec::new();
    for line in 0..self.side {
      let (mut place, mut open) = (0, 0);
      for pos in 0..self.side {
        let from = cell_at(self.side, dir, line, pos);
        let Some(Tile { value, .. }) = self.cells[from] else {
          continue;
        };
        let merges = value == open && value < MAX_VALUE;
        open = if merges { 0 } else { value };
        place += usize::from(!merges);
        let to = cell_at(self.side, dir, line, place - 1);
        trips.push(Trip { value, from, to });
      }
    }
    trips
  }

  pub fn can_move(&self) -> bool {
    let side = self.side;
    let value = |i: usize| self.cells[i].map(|tile| tile.value);
    (0..self.cells.len()).any(|i| {
      let here = value(i);
      here.is_none()
        || (here < Some(MAX_VALUE)
          && ((i % side + 1 < side && value(i + 1) == here)
            || (i + side < self.cells.len() && value(i + side) == here)))
    })
  }

  pub fn status(&self) -> Status {
    if self.won && !self.keep_going {
      Status::Won
    } else if self.can_move() {
      Status::Playing
    } else {
      Status::Over
    }
  }
}
