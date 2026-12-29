//! The saved-game text: `1;best;game;previous`, where a game is `score,flags,rng` followed by
//! 16 tile exponents and `previous` may be empty. Storage is untrusted, so reading validates it all.

use crate::game::{CELLS, Game, Tile};
use crate::session::Session;

const VERSION: &str = "1";
const MAX_EXPONENT: u32 = 30;

fn encode_game(game: &Game) -> String {
  let flags = u8::from(game.won) + 2 * u8::from(game.keep_going);
  let head = format!("{},{flags},{}", game.score, game.rng);
  game.cells.iter().fold(head, |text, cell| {
    let exponent = cell.map_or(0, |tile| tile.value.trailing_zeros());
    format!("{text},{exponent}")
  })
}

pub fn encode(session: &Session) -> String {
  let previous = session
    .previous
    .as_ref()
    .map(encode_game)
    .unwrap_or_default();
  let game = encode_game(&session.game);
  format!("{VERSION};{};{game};{previous}", session.best)
}

/// Reads one game, numbering its tiles from `first_id`.
fn decode_game(text: &str, first_id: u32) -> Option<Game> {
  let parts: Vec<&str> = text.split(',').collect();
  let [score, flags, rng, exponents @ ..] = parts.as_slice() else {
    return None;
  };
  let flags = flags.parse::<u8>().ok().filter(|&flags| flags <= 3)?;
  let mut game = Game {
    cells: [None; CELLS],
    score: score.parse().ok()?,
    rng: rng.parse().ok()?,
    next_id: first_id,
    won: flags & 1 != 0,
    keep_going: flags & 2 != 0,
  };
  if exponents.len() != CELLS {
    return None;
  }
  for (cell, exponent) in game.cells.iter_mut().zip(exponents) {
    let exponent = exponent.parse().ok().filter(|&e: &u32| e <= MAX_EXPONENT)?;
    if exponent > 0 {
      *cell = Some(Tile {
        id: game.next_id,
        value: 1 << exponent,
      });
      game.next_id += 1;
    }
  }
  (game.count_empty() < CELLS).then_some(game)
}

/// `None` for anything that is not a well-formed save.
pub fn decode(text: &str) -> Option<Session> {
  let parts: Vec<&str> = text.split(';').collect();
  let &[VERSION, best, game, previous] = parts.as_slice() else {
    return None;
  };
  let best: u64 = best.parse().ok()?;
  let mut game = decode_game(game, 1)?;
  let previous = if previous.is_empty() {
    None
  } else {
    // Undo restores this game's tiles, so they need ids of their own.
    let previous = decode_game(previous, game.next_id)?;
    game.next_id = previous.next_id;
    Some(previous)
  };
  Some(Session {
    best: best.max(game.score),
    game,
    previous,
  })
}
