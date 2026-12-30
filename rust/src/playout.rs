//! Runs without a screen, for measuring how fast rules and solver are. `bench/playout.py` plays the same
//! random games in Python;
//! equal checksums prove that both did the same work.

use crate::game::{Dir, Game, MAX_SEED, SIDE, mix};
use crate::solver::Solver;

/// Plays `moves` moves, starting a new game whenever one ends, and returns a checksum.
pub fn playout(seed: u32, moves: u32) -> u64 {
  let mut choice = u64::from(seed);
  let mut game = Game::new(SIDE, seed, 1);
  let mut checksum = 0;
  let mut played = 0;
  while played < moves {
    choice = mix(choice);
    let first = (choice % 4) as usize;
    if (0..4).any(|turn| game.turn(Dir::ALL[(first + turn) % 4]).is_some()) {
      played += 1;
    } else {
      checksum = mix(checksum ^ game.score);
      game = Game::new(SIDE, (choice % u64::from(MAX_SEED)) as u32, 1);
    }
  }
  mix(checksum ^ game.score ^ game.rng)
}

/// Lets the solver play a game from `seed` for at most `moves` moves.
pub fn solve(side: usize, seed: u32, moves: u32) -> Game {
  let mut solver = Solver::default();
  let mut game = Game::new(side, seed, 1);
  while game.moves < moves {
    let Some(dir) = solver.best(&game) else { break };
    game.turn(dir);
  }
  game
}

/// One number for the whole position, to compare runs between implementations.
pub fn fingerprint(game: &Game) -> u64 {
  let cells = game.cells.iter().fold(0, |hash, cell| {
    let exponent = cell.map_or(0, |tile| tile.value.trailing_zeros());
    mix(hash ^ u64::from(exponent))
  });
  mix(cells ^ game.score ^ game.rng)
}
