//! The saved-game text: `2;bests;game;previous`, plus `;p` while the figures are shown. `bests` lists `side:score`, separated by commas.
//! A game is `side,seed,moves,score,flags,rng,cells` with one base 36 digit per cell for the exponent, so
//! that even a million cells fit into the storage. `previous` may be empty.
//! Storage is untrusted, so reading validates it all.

use std::collections::BTreeMap;

use crate::game::{Game, MAX_SEED, MAX_SIDE, MIN_SIDE, SIDE, Tile};
use crate::session::Session;

const MAX_EXPONENT: u32 = 30;
/// Storage is limited and shared with other games, so larger boards are saved without undo.
const UNDO_SIDE: usize = 300;
const RADIX: u32 = 36;

fn encode_game(game: &Game) -> String {
  let flags = u8::from(game.won) + 2 * u8::from(game.keep_going) + 4 * u8::from(game.assisted);
  let cells: String = game
    .cells
    .iter()
    .map(|cell| cell.map_or(0, |tile| tile.value.trailing_zeros()))
    .filter_map(|exponent| char::from_digit(exponent, RADIX))
    .collect();
  let Game {
    side,
    seed,
    moves,
    score,
    rng,
    ..
  } = game;
  format!("{side},{seed},{moves},{score},{flags},{rng},{cells}")
}

pub fn encode(session: &Session) -> String {
  let bests: Vec<String> = session
    .best
    .iter()
    .map(|(side, best)| format!("{side}:{best}"))
    .collect();
  let previous = session
    .previous
    .as_ref()
    .filter(|previous| previous.side.max(session.game.side) <= UNDO_SIDE)
    .map(encode_game)
    .unwrap_or_default();
  let game = encode_game(&session.game);
  let figures = if session.figures { ";p" } else { "" };
  format!("2;{};{game};{previous}{figures}", bests.join(","))
}

/// Builds a game from its parts, numbering its tiles from `first_id`.
fn assemble(
  side: usize,
  [seed, moves, score, flags, rng]: [&str; 5],
  exponents: impl Iterator<Item = Option<u32>>,
  first_id: u32,
) -> Option<Game> {
  let flags = flags.parse::<u8>().ok().filter(|&flags| flags < 8)?;
  let mut game = Game {
    side,
    cells: Vec::with_capacity(side * side),
    seed: seed.parse().ok().filter(|&seed| seed <= MAX_SEED)?,
    moves: moves.parse().ok()?,
    score: score.parse().ok()?,
    rng: rng.parse().ok()?,
    next_id: first_id,
    won: flags & 1 != 0,
    keep_going: flags & 2 != 0,
    assisted: flags & 4 != 0,
  };
  for exponent in exponents {
    let exponent = exponent.filter(|&exponent| exponent <= MAX_EXPONENT)?;
    game.cells.push((exponent > 0).then_some(Tile {
      id: game.next_id,
      value: 1 << exponent,
    }));
    game.next_id += u32::from(exponent > 0);
  }
  (game.cells.len() == side * side && game.next_id > first_id).then_some(game)
}

fn parse_side(text: &str) -> Option<usize> {
  let side = text.parse().ok()?;
  (MIN_SIDE..=MAX_SIDE).contains(&side).then_some(side)
}

fn decode_game(text: &str, first_id: u32) -> Option<Game> {
  let parts: Vec<&str> = text.split(',').collect();
  let &[side, seed, moves, score, flags, rng, cells] = parts.as_slice() else {
    return None;
  };
  let exponents = cells.chars().map(|digit| digit.to_digit(RADIX));
  let numbers = [seed, moves, score, flags, rng];
  assemble(parse_side(side)?, numbers, exponents, first_id)
}

/// Version 1 knew only the classic board, no seeds, and listed the exponents as numbers.
fn decode_old_game(text: &str, first_id: u32) -> Option<Game> {
  let parts: Vec<&str> = text.split(',').collect();
  let &[score, flags, rng, ref exponents @ ..] = parts.as_slice() else {
    return None;
  };
  let exponents = exponents.iter().map(|exponent| exponent.parse().ok());
  assemble(SIDE, ["0", "0", score, flags, rng], exponents, first_id)
}

fn decode_bests(text: &str) -> Option<BTreeMap<usize, u64>> {
  text
    .split(',')
    .filter(|entry| !entry.is_empty())
    .map(|entry| {
      let (side, best) = entry.split_once(':')?;
      Some((parse_side(side)?, best.parse().ok()?))
    })
    .collect()
}

/// `None` for anything that is not a well-formed save.
pub fn decode(text: &str) -> Option<Session> {
  let (text, figures) = text
    .strip_suffix(";p")
    .map_or((text, false), |text| (text, true));
  let parts: Vec<&str> = text.split(';').collect();
  let &[version, best, game, previous] = parts.as_slice() else {
    return None;
  };
  let (best, read): (_, fn(&str, u32) -> Option<Game>) = match version {
    "1" => (
      BTreeMap::from([(SIDE, best.parse().ok()?)]),
      decode_old_game,
    ),
    "2" => (decode_bests(best)?, decode_game),
    _ => return None,
  };
  let mut game = read(game, 1)?;
  let previous = if previous.is_empty() {
    None
  } else {
    // Undo restores this game's tiles, so they need ids of their own.
    let previous = read(previous, game.next_id)?;
    game.next_id = previous.next_id;
    Some(previous)
  };
  let mut session = Session {
    game,
    previous,
    best,
    figures,
  };
  session.note_best();
  Some(session)
}
