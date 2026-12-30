//! `cargo run --release --example solve -- [SIDE] [SEED] [MOVES]`: lets the solver play one run.
//! The same run in another implementation has to end with the same fingerprint.

use std::error::Error;
use std::time::Instant;

use rust_2048::playout::{fingerprint, solve};

fn main() -> Result<(), Box<dyn Error>> {
  let numbers = std::env::args().skip(1).map(|text| text.parse());
  let numbers = numbers.collect::<Result<Vec<u32>, _>>()?;
  let pick = |at: usize, default| numbers.get(at).copied().unwrap_or(default);
  let (side, seed, moves) = (pick(0, 4), pick(1, 42), pick(2, 2000));
  let start = Instant::now();
  let game = solve(side as usize, seed, moves);
  let ms = start.elapsed().as_secs_f64() * 1000.0;
  println!(
    "side {side} seed {seed} moves {} score {} largest {} fingerprint {} ms/move {:.4}",
    game.moves,
    game.score,
    game.largest(),
    fingerprint(&game),
    ms / f64::from(game.moves.max(1)),
  );
  Ok(())
}
