mod common;

use common::{session, values};
use rust_2048::game::{Dir, MAX_VALUE};
use rust_2048::save::{decode, encode};
use rust_2048::session::Session;

const GAME: &str = "100,0,7,1,2,0,0,0,0,0,0,0,0,0,0,0,0,0,0";

#[test]
fn survives_a_round_trip() {
  let mut before = session([2, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, MAX_VALUE]);
  before.play(Dir::Left);
  before.game.won = true;
  before.game.keep_going = true;
  before.game.assisted = true;
  let after = decode(&encode(&before)).unwrap();
  assert_eq!(encode(&after), encode(&before));
  let previous = after.previous.as_ref().unwrap();
  assert_eq!(values(previous), values(&before.previous.unwrap()));
  let mut ids: Vec<_> = [&after.game.cells, &previous.cells]
    .iter()
    .copied()
    .flatten()
    .flatten()
    .map(|tile| tile.id)
    .collect();
  let count = ids.len();
  ids.sort_unstable();
  ids.dedup();
  assert_eq!(ids.len(), count, "ids are unique");
  assert!(ids.iter().all(|&id| id < after.game.next_id));
}

#[test]
fn best_is_never_below_the_score() {
  assert_eq!(decode(&format!("1;5;{GAME};")).unwrap().best(), 100);
  assert_eq!(decode(&format!("1;500;{GAME};")).unwrap().best(), 500);
}

#[test]
fn rejects_malformed_old_saves() {
  let empty = format!("1;0;0,0,7{};", ",0".repeat(16));
  let broken = [
    String::new(),
    "1;0".to_owned(),
    format!("3;0;{GAME};"),
    format!("1;x;{GAME};"),
    format!("1;0;{GAME};broken"),
    "1;0;1,2;".to_owned(),
    format!("1;0;{};", GAME.replacen("100", "-1", 1)),
    format!("1;0;{};", GAME.replacen(",0,7", ",8,7", 1)),
    format!("1;0;{};", GAME.replacen(",7,", ",x,", 1)),
    format!("1;0;{};", GAME.replacen(",7,1,", ",7,31,", 1)),
    format!("1;0;{};", GAME.replacen(",7,1,", ",7,x,", 1)),
    format!("1;0;{GAME},0;"),
    empty,
  ];
  for text in broken {
    assert_eq!(decode(&text), None, "{text}");
  }
  assert_eq!(
    values(&decode(&format!("1;0;{GAME};")).unwrap().game)[..2],
    [2, 4]
  );
}

#[test]
fn a_large_board_with_all_sizes_of_tile_survives() {
  let mut session = Session::new(1);
  session.restart(100, Some(7));
  for (at, cell) in session.game.cells.iter_mut().enumerate() {
    if let Some(tile) = cell {
      tile.value = 2 << (at % 30);
    }
  }
  session.best = [(3, 9), (100, 12)].into();
  let text = encode(&session);
  assert!(text.len() < 20_500, "{}", text.len());
  assert_eq!(encode(&decode(&text).unwrap()), text);
}

#[test]
fn rejects_malformed_saves() {
  let cells = "1200000000000000";
  let good = format!("2;4:9,5:20;4,42,3,100,0,7,{cells};");
  assert!(decode(&good).is_some());
  for (part, replacement) in [
    ("4:9", "4"),
    ("4:9", "2:9"),
    ("4:9", "4:x"),
    (";4,42", ";1001,42"),
    (";4,42", ";x,42"),
    (",42,", ",1000000000,"),
    (",3,", ",x,"),
    (",0,7", ",8,7"),
    ("12", "v2"),
    ("12", "-2"),
    ("12", "1"),
    (",7,", ","),
  ] {
    let broken = good.replacen(part, replacement, 1);
    assert_ne!(broken, good);
    assert_eq!(decode(&broken), None, "{broken}");
  }
}
