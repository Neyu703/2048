//! Tile motion as a pure function of time. Input is never blocked: a new move picks every tile up
//! from where it is on screen.

use std::collections::{HashMap, HashSet};

use crate::game::{Cells, Game, Ghost, Tile, Trip};

const SLIDE_MS: f64 = 120.0;
/// Tiles too small for a number cross up to a thousand cells, so they get a little longer.
const CROWD_MS: f64 = 180.0;
const APPEAR_MS: f64 = 140.0;
/// A new tile starts to grow while the others are still landing.
const SPAWN_DELAY_MS: f64 = 60.0;
/// The end screen waits, so the last merge stays visible for a moment.
const VEIL_DELAY_MS: f64 = 400.0;
const VEIL_MS: f64 = 200.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sprite {
  tile: Tile,
  from: (f64, f64),
  to: (f64, f64),
  /// When it becomes visible, and its scale at that moment.
  born: f64,
  scale: f64,
  /// Merged away once it has landed.
  ghost: bool,
}

/// How to paint one tile right now; `column` and `row` are in grid units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
  pub value: u32,
  pub column: f64,
  pub row: f64,
  pub scale: f64,
  pub alpha: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Motion {
  sprites: Vec<Sprite>,
  /// Plain squares on their way, instead of sprites.
  crowd: Vec<Trip>,
  started: f64,
  until: f64,
  veil: f64,
}

/// Progress from 0 to 1, quick at first and gentle at the end.
fn ease(now: f64, start: f64, duration: f64) -> f64 {
  let left = 1.0 - ((now - start) / duration).clamp(0.0, 1.0);
  1.0 - left * left * left
}

fn lerp(from: f64, to: f64, t: f64) -> f64 {
  from + (to - from) * t
}

const fn place(at: usize, side: usize) -> (f64, f64) {
  ((at % side) as f64, (at / side) as f64)
}

impl Sprite {
  fn position(&self, now: f64, started: f64) -> (f64, f64) {
    let t = ease(now, started, SLIDE_MS);
    (
      lerp(self.from.0, self.to.0, t),
      lerp(self.from.1, self.to.1, t),
    )
  }
}

impl Motion {
  /// Nothing moves and no tile is kept, for boards painted as plain squares.
  pub fn none() -> Self {
    Self {
      until: f64::NEG_INFINITY,
      veil: f64::NEG_INFINITY,
      ..Self::default()
    }
  }

  /// Slides many small tiles at once.
  pub fn crowd(trips: Vec<Trip>, now: f64) -> Self {
    let veil = now + CROWD_MS;
    Self {
      crowd: trips,
      started: now,
      until: veil + VEIL_MS,
      veil,
      ..Self::default()
    }
  }

  /// Small tiles on their way, and how far they have come from 0 to 1.
  pub fn crossing(&self, now: f64) -> Option<(&[Trip], f64)> {
    let under_way = !self.crowd.is_empty() && now < self.started + CROWD_MS;
    under_way.then(|| (self.crowd.as_slice(), ease(now, self.started, CROWD_MS)))
  }

  /// Starts everything `ms` later.
  pub fn delay(&mut self, ms: f64) {
    self.started += ms;
    self.veil += ms;
    self.until += ms;
  }

  /// Shows a board at once.
  pub fn still(game: &Game) -> Self {
    let mut motion = Self::default();
    motion.go(game, &[], f64::NEG_INFINITY);
    motion.until = f64::NEG_INFINITY;
    motion.veil = f64::NEG_INFINITY;
    motion
  }

  /// Animates from what is on screen at `now` to `game`, matching tiles by id.
  pub fn go(&mut self, game: &Game, ghosts: &[Ghost], now: f64) {
    let cells: &Cells = &game.cells;
    let on_screen: HashMap<_, _> = self
      .sprites
      .iter()
      .map(|sprite| (sprite.tile.id, sprite.position(now, self.started)))
      .collect();
    let merges: HashSet<usize> = ghosts.iter().map(|ghost| ghost.to).collect();
    let moving = |tile: Tile, at: usize, ghost: bool| {
      let to = place(at, game.side);
      let known = on_screen.get(&tile.id).copied();
      let merged = merges.contains(&at);
      let (born, scale) = match known {
        Some(_) => (f64::NEG_INFINITY, 1.0),
        // A merged tile starts oversized and settles; a fresh one grows from small.
        None if merged => (now + SLIDE_MS, 1.16),
        None => (now + SPAWN_DELAY_MS, 0.4),
      };
      Sprite {
        tile,
        from: known.unwrap_or(to),
        to,
        born,
        scale,
        ghost,
      }
    };
    self.sprites = ghosts
      .iter()
      .map(|ghost| moving(ghost.tile, ghost.to, true))
      .chain(
        cells
          .iter()
          .enumerate()
          .filter_map(|(at, cell)| cell.map(|tile| moving(tile, at, false))),
      )
      .collect();
    self.started = now;
    self.veil = now + VEIL_DELAY_MS;
    self.until = self.veil + VEIL_MS;
  }

  pub fn poses(&self, now: f64) -> Vec<Pose> {
    self
      .sprites
      .iter()
      .filter(|sprite| now >= sprite.born && !(sprite.ghost && now >= self.started + SLIDE_MS))
      .map(|sprite| {
        let (column, row) = sprite.position(now, self.started);
        let shown = ease(now, sprite.born, APPEAR_MS);
        Pose {
          value: sprite.tile.value,
          column,
          row,
          scale: lerp(sprite.scale, 1.0, shown),
          alpha: if sprite.scale < 1.0 { shown } else { 1.0 },
        }
      })
      .collect()
  }

  /// Opacity of the win or game over screen.
  pub fn veil(&self, now: f64) -> f64 {
    ease(now, self.veil, VEIL_MS)
  }

  pub fn active(&self, now: f64) -> bool {
    now < self.until
  }
}
