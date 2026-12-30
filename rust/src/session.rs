//! Everything around one game: best score per board size and one-step undo.

use std::collections::BTreeMap;

use crate::game::{Dir, Game, Ghost, SIDE, Status, short_seed};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
  pub game: Game,
  pub previous: Option<Game>,
  /// Best score by side length.
  pub best: BTreeMap<usize, u64>,
  /// The performance figures are shown.
  pub figures: bool,
}

impl Session {
  pub fn new(seed: u32) -> Self {
    Self {
      game: Game::new(SIDE, seed, 1),
      previous: None,
      best: BTreeMap::new(),
      figures: false,
    }
  }

  /// The best score on boards of the current size.
  pub fn best(&self) -> u64 {
    self.best.get(&self.game.side).copied().unwrap_or(0)
  }

  pub fn note_best(&mut self) {
    if !self.game.assisted && self.game.score > self.best() {
      self.best.insert(self.game.side, self.game.score);
    }
  }

  /// Plays a whole turn. `None` if the game has ended or nothing would move.
  pub fn play(&mut self, dir: Dir) -> Option<Vec<Ghost>> {
    if self.game.status() != Status::Playing {
      return None;
    }
    let before = self.game.clone();
    let ghosts = self.game.turn(dir)?;
    self.previous = Some(before);
    self.note_best();
    Some(ghosts)
  }

  /// Hands the game to the solver. Undo then returns to this point, not to the solver's last move.
  pub fn assist(&mut self) {
    self.previous = Some(self.game.clone());
    self.game.assisted = true;
    self.game.keep_going = true;
  }

  /// Takes back the last move, solver run or new game; false if there is nothing to take back.
  pub fn undo(&mut self) -> bool {
    let Some(previous) = self.previous.take() else {
      return false;
    };
    // Ids stay unique; chance goes back too, so the same move gives the same tile again.
    self.game = Game {
      next_id: self.game.next_id,
      ..previous
    };
    true
  }

  /// Starts a game from `seed`, or from a fresh one.
  pub fn restart(&mut self, side: usize, seed: Option<u32>) {
    let seed = seed.unwrap_or_else(|| short_seed(self.game.rng ^ u64::from(self.game.moves)));
    let next = Game::new(side, seed, self.game.next_id);
    let old = std::mem::replace(&mut self.game, next);
    // A second tap must not replace the game worth keeping with an untouched board.
    if old.score > 0 || old.count_empty() + 2 * old.spawns() != old.cells.len() {
      self.previous = Some(old);
    }
  }
}
