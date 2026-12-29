//! Everything around one game: best score and one-step undo.

use crate::game::{CELLS, Dir, Game, Ghost, Status, mix};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Session {
  pub game: Game,
  pub previous: Option<Game>,
  pub best: u64,
}

impl Session {
  pub fn new(seed: u64) -> Self {
    Self {
      game: Game::new(seed, 1),
      previous: None,
      best: 0,
    }
  }

  /// Plays a whole turn. `None` if the game has ended or nothing would move.
  pub fn play(&mut self, dir: Dir) -> Option<Vec<Ghost>> {
    if self.game.status() != Status::Playing {
      return None;
    }
    let before = self.game;
    let ghosts = self.game.slide(dir)?;
    self.game.spawn();
    self.previous = Some(before);
    self.best = self.best.max(self.game.score);
    Some(ghosts)
  }

  /// Takes back the last move or the last new game; false if there is nothing to take back.
  pub fn undo(&mut self) -> bool {
    let Some(previous) = self.previous.take() else {
      return false;
    };
    // Ids stay unique, and replaying the same move may spawn elsewhere.
    self.game = Game {
      next_id: self.game.next_id,
      rng: self.game.rng,
      ..previous
    };
    true
  }

  pub fn restart(&mut self) {
    // A second tap must not replace the game worth keeping with an untouched board.
    if self.game.score > 0 || self.game.count_empty() != CELLS - 2 {
      self.previous = Some(self.game);
    }
    self.game = Game::new(mix(self.game.rng), self.game.next_id);
  }
}
