mod common;

use common::{STUCK, board, session, values};
use rust_2048::game::{CELLS, Dir, Game, MAX_VALUE, Status};
use rust_2048::session::Session;

const PAIR: [u32; CELLS] = [2, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

#[test]
fn new_game_has_two_tiles_and_follows_its_seed() {
  let game = Game::new(7, 1);
  assert_eq!(game.count_empty(), CELLS - 2);
  assert_eq!(game, Game::new(7, 1));
  assert_ne!(values(&game), values(&Game::new(8, 1)));
}

#[test]
fn spawns_fill_the_board_with_about_ten_percent_fours() {
  let mut fours = 0;
  for seed in 0..200 {
    let mut game = Game::new(seed, 1);
    (0..CELLS).for_each(|_| game.spawn());
    assert_eq!(game.count_empty(), 0);
    assert!(values(&game).iter().all(|value| [2, 4].contains(value)));
    fours += values(&game).iter().filter(|&&value| value == 4).count();
  }
  assert!((240..400).contains(&fours), "{fours} of 3200");
}

#[test]
fn slides_in_every_direction() {
  let start = [0, 2, 0, 0, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 8, 0];
  let expected = [
    (Dir::Left, [2, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 8, 0, 0, 0]),
    (Dir::Right, [0, 0, 0, 2, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 8]),
    (Dir::Up, [0, 2, 8, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
    (Dir::Down, [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 8, 4]),
  ];
  for (dir, end) in expected {
    let mut game = board(start);
    assert_eq!(game.slide(dir), Some(vec![]));
    assert_eq!(values(&game), end, "{dir:?}");
  }
}

#[test]
fn each_tile_merges_once_starting_at_the_edge() {
  let mut game = board([2, 2, 2, 2, 4, 4, 8, 0, 2, 2, 2, 0, 0, 0, 0, 0]);
  let ghosts = game.slide(Dir::Left).unwrap();
  assert_eq!(
    values(&game),
    [4, 4, 0, 0, 8, 8, 0, 0, 4, 2, 0, 0, 0, 0, 0, 0]
  );
  assert_eq!(game.score, 4 + 4 + 8 + 4);
  let targets: Vec<_> = ghosts.iter().map(|ghost| ghost.to).collect();
  assert_eq!(targets, [0, 0, 1, 1, 4, 4, 8, 8]);
  let mut game = board([2, 2, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
  game.slide(Dir::Right);
  assert_eq!(values(&game)[..4], [0, 0, 2, 4]);
}

#[test]
fn the_largest_tiles_never_merge() {
  let mut cells = STUCK;
  cells[0] = MAX_VALUE;
  cells[1] = MAX_VALUE;
  let mut game = board(cells);
  assert!(!game.can_move());
  assert_eq!(game.slide(Dir::Left), None);
}

#[test]
fn status_follows_the_board() {
  assert_eq!(board(STUCK).status(), Status::Over);
  let mut down = STUCK;
  down[12] = down[8];
  assert_eq!(board(down).status(), Status::Playing);
  let mut won = board([1024, 1024, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
  won.slide(Dir::Left);
  assert_eq!(won.status(), Status::Won);
  won.keep_going = true;
  assert_eq!(won.status(), Status::Playing);
}

#[test]
fn a_move_spawns_and_can_be_undone_once() {
  let mut session = session(PAIR);
  let before = session.game;
  assert_eq!(session.play(Dir::Left).unwrap().len(), 2);
  assert_eq!(session.game.count_empty(), CELLS - 2);
  assert_eq!(session.best, 4);
  let after = session.game;
  assert!(session.undo());
  assert_eq!(session.game.cells, before.cells);
  assert_eq!(session.game.score, 0);
  assert_eq!(session.game.next_id, after.next_id, "ids stay unique");
  assert_eq!(session.game.rng, after.rng, "chance moves on");
  assert_eq!(session.best, 4);
  assert!(!session.undo());
}

#[test]
fn useless_moves_and_ended_games_change_nothing() {
  let mut idle = session([2, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
  let before = idle;
  assert_eq!(idle.play(Dir::Left), None);
  assert_eq!(idle, before);
  assert_eq!(session(STUCK).play(Dir::Left), None);
}

#[test]
fn restart_keeps_the_game_worth_keeping() {
  let mut session = session(PAIR);
  session.play(Dir::Left);
  let played = session.game;
  session.restart();
  assert_eq!(session.previous, Some(played));
  let first = session.game;
  session.restart();
  assert_eq!(session.previous, Some(played));
  assert_ne!(session.game, first);
  assert_eq!(Session::new(3).previous, None);
}
