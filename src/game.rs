//! Pure 2048 rules: deterministic from the seed held in [`Game::rng`].

pub const SIDE: usize = 4;
pub const CELLS: usize = SIDE * SIDE;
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

pub type Cells = [Option<Tile>; CELLS];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Game {
  pub cells: Cells,
  pub score: u64,
  pub rng: u64,
  pub next_id: u32,
  pub won: bool,
  pub keep_going: bool,
}

/// A tile consumed by a merge: it slides into cell `to` and then disappears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ghost {
  pub tile: Tile,
  pub to: usize,
}

/// `SplitMix64` step.
pub const fn mix(seed: u64) -> u64 {
  let z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
  let z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
  let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
  z ^ (z >> 31)
}

/// Cell index of position `pos` in line `line`, counted from the edge the move pushes towards.
const fn cell_at(dir: Dir, line: usize, pos: usize) -> usize {
  match dir {
    Dir::Left => line * SIDE + pos,
    Dir::Right => line * SIDE + (SIDE - 1 - pos),
    Dir::Up => pos * SIDE + line,
    Dir::Down => (SIDE - 1 - pos) * SIDE + line,
  }
}

impl Game {
  pub fn new(seed: u64, first_id: u32) -> Self {
    let mut game = Self {
      cells: [None; CELLS],
      score: 0,
      rng: seed,
      next_id: first_id,
      won: false,
      keep_going: false,
    };
    game.spawn();
    game.spawn();
    game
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
    self.next_id += 1;
    Tile { id, value }
  }

  /// Puts a 2 (90 %) or a 4 (10 %) on a random empty cell. Does nothing on a full board.
  pub fn spawn(&mut self) {
    let free: Vec<usize> = (0..CELLS).filter(|&i| self.cells[i].is_none()).collect();
    if free.is_empty() {
      return;
    }
    let at = free[self.random(free.len() as u64) as usize];
    let value = if self.random(10) == 0 { 4 } else { 2 };
    self.cells[at] = Some(self.tile(value));
  }

  /// Slides and merges without spawning; `None` if nothing moved. Each tile merges at most once.
  pub fn slide(&mut self, dir: Dir) -> Option<Vec<Ghost>> {
    let before = self.cells;
    let mut ghosts = Vec::new();
    self.cells = [None; CELLS];
    for line in 0..SIDE {
      let mut tiles = (0..SIDE)
        .filter_map(|pos| before[cell_at(dir, line, pos)])
        .peekable();
      let mut place = 0;
      while let Some(tile) = tiles.next() {
        let to = cell_at(dir, line, place);
        place += 1;
        let partner = tiles.next_if(|next| next.value == tile.value && tile.value < MAX_VALUE);
        let Some(partner) = partner else {
          self.cells[to] = Some(tile);
          continue;
        };
        let merged = self.tile(tile.value * 2);
        self.cells[to] = Some(merged);
        self.score += u64::from(merged.value);
        self.won |= merged.value == WIN_VALUE;
        ghosts.extend([Ghost { tile, to }, Ghost { tile: partner, to }]);
      }
    }
    (self.cells != before).then_some(ghosts)
  }

  pub fn can_move(&self) -> bool {
    let value = |i: usize| self.cells[i].map(|tile| tile.value);
    (0..CELLS).any(|i| {
      let here = value(i);
      here.is_none()
        || (here < Some(MAX_VALUE)
          && ((i % SIDE + 1 < SIDE && value(i + 1) == here)
            || (i + SIDE < CELLS && value(i + SIDE) == here)))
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
