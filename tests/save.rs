mod common;

use common::{board, session, values};
use rust_2048::game::{Dir, MAX_VALUE};
use rust_2048::save::{decode, encode};

const GAME: &str = "100,0,7,1,2,0,0,0,0,0,0,0,0,0,0,0,0,0,0";

#[test]
fn survives_a_round_trip() {
  let mut before = session([2, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, MAX_VALUE]);
  before.play(Dir::Left);
  before.game.won = true;
  before.game.keep_going = true;
  let after = decode(&encode(&before)).unwrap();
  assert_eq!(encode(&after), encode(&before));
  let previous = after.previous.unwrap();
  assert_eq!(values(&previous), values(&before.previous.unwrap()));
  let mut ids: Vec<_> = [after.game.cells, previous.cells]
    .iter()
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
  assert_eq!(decode(&format!("1;5;{GAME};")).unwrap().best, 100);
  assert_eq!(decode(&format!("1;500;{GAME};")).unwrap().best, 500);
}

#[test]
fn rejects_anything_malformed() {
  let empty = format!("1;0;0,0,7{};", ",0".repeat(16));
  let broken = [
    String::new(),
    "1;0".to_owned(),
    format!("2;0;{GAME};"),
    format!("1;x;{GAME};"),
    format!("1;0;{GAME};broken"),
    "1;0;1,2;".to_owned(),
    format!("1;0;{};", GAME.replacen("100", "-1", 1)),
    format!("1;0;{};", GAME.replacen(",0,7", ",4,7", 1)),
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
  assert_eq!(board([0; 16]).count_empty(), 16);
}
