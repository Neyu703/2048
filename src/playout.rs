//! Random games for measuring how fast the rules run. `bench/playout.py` is the same in Python;
//! equal checksums prove that both did the same work.

use crate::game::{Dir, Game, mix};

const DIRS: [Dir; 4] = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];

/// Plays `moves` moves, starting a new game whenever one ends, and returns a checksum.
pub fn playout(seed: u64, moves: u32) -> u64 {
  let mut choice = seed;
  let mut game = Game::new(seed, 1);
  let mut checksum = 0;
  let mut played = 0;
  while played < moves {
    choice = mix(choice);
    let first = (choice % 4) as usize;
    if (0..4).any(|turn| game.slide(DIRS[(first + turn) % 4]).is_some()) {
      game.spawn();
      played += 1;
    } else {
      checksum = mix(checksum ^ game.score);
      game = Game::new(choice, 1);
    }
  }
  mix(checksum ^ game.score ^ game.rng)
}
