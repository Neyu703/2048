mod common;

use common::{CELLS, STUCK, app, session};
use rust_2048::app::{App, Command, key_command};
use rust_2048::game::{Dir, Game};
use rust_2048::save;
use rust_2048::scene::{Action, Painted, Shape, share_of, side_at, spoken};
use rust_2048::theme;

const PAIR: [u32; CELLS] = [2, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
const NEARLY: [u32; CELLS] = [1024, 1024, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
const LEFT: Command = Command::Move(Dir::Left);
const UNDO: Command = Command::Press(Action::Undo);
const METER: Command = Command::Press(Action::Meter);
const AUTO: Command = Command::Press(Action::Auto);
const SETUP: Command = Command::Press(Action::Setup);
const START: Command = Command::Press(Action::Start);
const CANCEL: Command = Command::Press(Action::Cancel);
const NEW: Command = Command::Press(Action::NewGame);

fn says(scene: &[Painted], wanted: &str) -> bool {
  scene.iter().any(
    |painted| matches!(&painted.shape, Shape::Text { text, .. } if text == wanted && painted.alpha > 0.0),
  )
}

/// Left edges and widths of all tiles that look like `value`.
fn tiles(scene: &[Painted], value: u32) -> Vec<(f64, f64)> {
  let wanted = theme::tile_colours(value).fill;
  scene
    .iter()
    .filter_map(|painted| match &painted.shape {
      Shape::Rect { rect, fill, .. } if *fill == wanted => Some((rect.x, rect.w)),
      _ => None,
    })
    .collect()
}

fn fill_at(app: &App, action: Action) -> u32 {
  let controls = app.controls();
  let target = controls.iter().find(|control| control.action == action);
  let scene = app.scene(0.0);
  let fill = scene.iter().rev().find_map(|painted| match &painted.shape {
    Shape::Rect { rect, fill, .. } if *rect == target.unwrap().rect => Some(*fill),
    _ => None,
  });
  fill.unwrap()
}

#[test]
fn keys_have_commands() {
  for (key, dir) in [
    ("ArrowUp", Dir::Up),
    ("a", Dir::Left),
    ("S", Dir::Down),
    ("d", Dir::Right),
  ] {
    assert_eq!(key_command(key), Some(Command::Move(dir)));
  }
  assert_eq!(key_command("r"), Some(NEW));
  assert_eq!(key_command("U"), Some(UNDO));
  assert_eq!(key_command("f"), Some(METER));
  assert_eq!(key_command("p"), Some(AUTO));
  assert_eq!(key_command("B"), Some(SETUP));
  assert_eq!(key_command("Escape"), Some(CANCEL));
  assert_eq!(key_command("Enter"), None);
}

#[test]
fn starts_from_a_save_or_deals() {
  let saved = save::encode(&session(PAIR));
  assert_eq!(App::new(Some(&saved), 9).save(), saved);
  assert_eq!(App::new(Some("junk"), 9).save(), App::new(None, 9).save());
}

#[test]
fn one_gesture_makes_one_move() {
  for (dx, dy, dir) in [
    (-30.0, 5.0, Dir::Left),
    (30.0, 5.0, Dir::Right),
    (5.0, -30.0, Dir::Up),
    (5.0, 30.0, Dir::Down),
  ] {
    let mut app = app(&session(PAIR));
    assert_eq!(app.pointer_move(dx, dy), None, "no finger is down");
    app.pointer_down(100.0, 100.0, None);
    assert_eq!(app.pointer_move(100.0 + dx / 3.0, 100.0 + dy / 3.0), None);
    let command = app.pointer_move(100.0 + dx, 100.0 + dy);
    assert_eq!(command, Some(Command::Move(dir)));
    assert_eq!(app.pointer_move(400.0, 400.0), None);
    app.pointer_up();
    assert_eq!(app.pointer_move(0.0, 0.0), None);
  }
}

#[test]
fn a_tap_presses_and_a_swipe_does_not() {
  let mut app = app(&session(PAIR));
  app.pointer_down(0.0, 0.0, Some(Action::NewGame));
  assert_eq!(fill_at(&app, Action::NewGame), theme::PANEL_PRESSED);
  app.pointer_up();
  assert_eq!(fill_at(&app, Action::NewGame), theme::PANEL);
  assert_eq!(app.click(Action::NewGame, true), Some(NEW));

  app.pointer_down(0.0, 0.0, Some(Action::NewGame));
  app.pointer_move(50.0, 0.0);
  assert_eq!(fill_at(&app, Action::NewGame), theme::PANEL);
  app.pointer_up();
  assert_eq!(app.click(Action::NewGame, true), None);
  assert_eq!(app.click(Action::NewGame, true), Some(NEW));

  app.pointer_down(0.0, 0.0, None);
  app.pointer_move(50.0, 0.0);
  app.pointer_up();
  assert_eq!(app.click(Action::NewGame, false), Some(NEW), "keyboard");

  app.hover(Some(Action::NewGame));
  assert_eq!(fill_at(&app, Action::NewGame), theme::PANEL_HOVER);
}

#[test]
fn tiles_slide_merge_and_pop() {
  let mut app = app(&session(PAIR));
  let [(start, size), (far, _)] = tiles(&app.scene(0.0), 2)[..] else {
    panic!("two tiles");
  };
  assert!(!app.animating(1000.0));
  assert!(app.run(LEFT, 1000.0));
  assert!(app.animating(1000.0));
  let halfway = tiles(&app.scene(1020.0), 2);
  assert_eq!(halfway.len(), 2);
  assert!(halfway[1].0 > start && halfway[1].0 < far);
  let landed = app.scene(1121.0);
  assert!(
    tiles(&landed, 4)
      .iter()
      .any(|&(x, w)| x < start && w > size)
  );
  assert_eq!(app.announcement(), "Score 4");
  let rest = app.scene(2000.0);
  assert!(tiles(&rest, 4).contains(&(start, size)));
  assert!(!app.animating(2000.0));
}

#[test]
fn a_new_move_starts_where_the_tiles_are() {
  let mut app = app(&session([0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
  app.run(LEFT, 0.0);
  let before = tiles(&app.scene(30.0), 8);
  app.run(Command::Move(Dir::Right), 30.0);
  assert_eq!(tiles(&app.scene(30.0), 8), before);
}

#[test]
fn undo_new_game_and_useless_moves() {
  let mut app = app(&session(PAIR));
  assert!(says(&app.scene(0.0), "Swipe to move"));
  assert!(!app.run(UNDO, 0.0));
  let start = app.description();
  assert_eq!(
    start,
    "Board. 2, empty, empty, 2; empty, empty, empty, empty; \
     empty, empty, empty, empty; empty, empty, empty, empty."
  );
  assert!(app.run(LEFT, 0.0));
  assert!(!says(&app.scene(0.0), "Swipe to move"));
  assert!(app.controls()[2].enabled);
  assert!(app.run(UNDO, 10.0));
  assert_eq!(app.description(), start);
  assert!(app.run(NEW, 20.0));
  assert_ne!(app.description(), start);
  let mut stuck = common::app(&session(STUCK));
  assert!(!stuck.run(LEFT, 0.0));
}

#[test]
fn reduced_motion_shows_the_result_at_once() {
  let mut app = app(&session(NEARLY));
  app.set_reduced_motion(true);
  assert!(app.run(LEFT, 0.0));
  assert!(!app.animating(0.0));
  assert!(says(&app.scene(0.0), "You made 2048"));
}

#[test]
fn the_win_screen_waits_for_the_merge_and_lets_you_go_on() {
  let mut app = app(&session(NEARLY));
  assert!(app.run(LEFT, 0.0));
  assert!(!says(&app.scene(200.0), "You made 2048"));
  let scene = app.scene(1000.0);
  assert!(says(&scene, "You made 2048") && says(&scene, "Score 2048 in 1 moves"));
  assert_eq!(app.announcement(), "You made 2048. Score 2048");
  assert_eq!(app.controls()[1].label, "Keep going");
  assert!(app.run(Command::Press(Action::KeepGoing), 1000.0));
  assert_eq!(app.controls()[1].label, "New");
  assert!(!says(&app.scene(2000.0), "You made 2048"));
}

#[test]
fn a_full_board_ends_the_game() {
  let app = app(&session(STUCK));
  assert!(says(&app.scene(0.0), "No moves left"));
  let labels: Vec<_> = app
    .controls()
    .into_iter()
    .map(|control| (control.label, control.enabled))
    .collect();
  let expected = [("New", true), ("Undo", false), ("4 × 4", true)];
  assert_eq!(
    labels[1..],
    expected.map(|(label, on)| (label.to_owned(), on))
  );
}

#[test]
fn a_sideways_phone_has_no_hint() {
  let mut app = app(&session(PAIR));
  app.resize(832.0, 407.0);
  assert!(!says(&app.scene(0.0), "Swipe to move"));
}

#[test]
fn the_title_shows_and_hides_the_figures() {
  for (width, height) in [(428.0, 845.0), (832.0, 407.0)] {
    let mut app = app(&session(PAIR));
    app.resize(width, height);
    let title = app.controls().remove(0);
    assert_eq!(title.action, Action::Meter);
    assert!(title.rect.h >= 44.0);
    assert!(app.meter().is_none() && !app.animating(0.0));
    assert!(app.run(METER, 0.0), "saved");
    assert!(app.save().ends_with(";p"));
    assert!(App::new(Some(&app.save()), 1).meter_shown());
    assert!(app.meter_shown() && app.animating(0.0));
    let scene = app.scene(0.0);
    for label in ["FPS", "Average", "1% low", "Worst", "Draw", "Moves/s"] {
      assert!(says(&scene, label), "{label}");
    }
    assert!(!says(&scene, "Swipe to move"));
    app.run(METER, 0.0);
    assert!(!says(&app.scene(0.0), "FPS"));
  }
}

#[test]
fn the_title_lights_up_under_the_pointer() {
  let mut app = app(&session(PAIR));
  let ink = |app: &App| match &app.scene(0.0)[0].shape {
    Shape::Strokes { ink, .. } => *ink,
    other => panic!("{other:?}"),
  };
  assert_eq!(ink(&app), theme::WORDMARK);
  app.hover(Some(Action::Meter));
  assert_eq!(ink(&app), theme::WORDMARK_ACTIVE);
}

fn press(app: &mut App, action: Action) -> bool {
  app.run(Command::Press(action), 0.0)
}

#[test]
fn the_dialog_starts_a_game_of_any_size_and_seed() {
  let mut app = app(&session(PAIR));
  app.run(LEFT, 0.0);
  app.set_side(9);
  app.set_seed("9");
  assert!(app.setup().is_none(), "closed");
  assert!(!app.run(START, 0.0));
  assert!(!app.run(SETUP, 0.0));
  assert!(says(&app.scene(0.0), "4 × 4") && says(&app.scene(0.0), "Seed"));
  assert!(!app.run(LEFT, 0.0), "the board waits");
  assert!(!press(&mut app, Action::Undo));
  assert!(!app.run(AUTO, 0.0) && !app.auto());
  press(&mut app, Action::Larger);
  press(&mut app, Action::Larger);
  press(&mut app, Action::Smaller);
  assert_eq!(app.setup().unwrap().side, 5);
  app.set_seed("a12 34567890123");
  assert_eq!(app.setup().unwrap().seed, "123456789");
  app.set_seed("42");
  app.set_side(5000);
  assert_eq!(app.setup().unwrap().side, 1000);
  let larger = |app: &App| app.controls().into_iter().find(|c| c.label == "+").unwrap();
  assert!(!larger(&app).enabled);
  app.set_side(20);
  assert!(app.run(START, 0.0));
  assert!(app.setup().is_none());
  assert!(app.save().contains(";20,42,0,0,"), "{}", app.save());
  assert_eq!(app.layout().count, 20);
  assert!(
    app
      .description()
      .starts_with("Board, 20 by 20. Largest tile")
  );

  app.run(SETUP, 0.0);
  press(&mut app, Action::SameSeed);
  assert_eq!(app.setup().unwrap().seed, "42");
  app.run(SETUP, 0.0);
  assert!(app.setup().is_none(), "the same button closes it");
  app.run(SETUP, 0.0);
  app.run(CANCEL, 0.0);
  assert!(app.setup().is_none());
  assert!(app.run(UNDO, 0.0));
  assert_eq!(app.layout().count, 4, "undo brings back the old board");
}

#[test]
fn games_from_before_seeds_have_none_to_repeat() {
  let old = "1;0;100,0,7,1,2,0,0,0,0,0,0,0,0,0,0,0,0,0,0;";
  let mut app = App::new(Some(old), 1);
  app.resize(428.0, 845.0);
  app.run(SETUP, 0.0);
  let same = app
    .controls()
    .into_iter()
    .find(|c| c.action == Action::SameSeed);
  assert!(!same.unwrap().enabled);
  press(&mut app, Action::SameSeed);
  assert_eq!(app.setup().unwrap().seed, "");
  let ended = "1;0;100,0,7,1,2,1,2,2,1,2,1,1,2,1,2,2,1,2,1;";
  let app = App::new(Some(ended), 1);
  assert!(says(&app.scene(0.0), "Score 100 in 0 moves"));
  assert!(!says(&app.scene(0.0), "Seed 0"));
}

#[test]
fn the_solver_plays_until_stopped_and_can_be_undone() {
  let mut app = app(&session(PAIR));
  let start = app.description();
  assert!(!app.auto_step(0.0));
  app.note_thinking(1, 1.0, 0.0);
  app.run(METER, 0.0);
  assert!(app.run(AUTO, 0.0) && app.auto() && app.animating(1e9));
  assert!((0..20).all(|_| app.auto_step(0.0)));
  app.note_thinking(20, 30.0, 0.0);
  app.meter().unwrap().reset();
  assert!(says(&app.scene(0.0), "1.50 ms") && says(&app.scene(0.0), "Stop"));
  assert!(
    app.run(AUTO, 0.0) && !app.auto(),
    "the same button stops it"
  );
  assert!(app.run(UNDO, 0.0));
  assert_eq!(app.description(), start);
  app.run(AUTO, 0.0);
  assert!(app.run(CANCEL, 0.0) && !app.auto(), "Escape stops it");
}

#[test]
fn the_solver_ends_with_the_game() {
  let mut app = app(&session(STUCK));
  assert!(!app.run(AUTO, 0.0));
  app.run(SETUP, 0.0);
  app.set_side(3);
  app.set_seed("1");
  app.run(START, 0.0);
  app.run(AUTO, 0.0);
  while app.auto_step(0.0) {}
  assert!(!app.auto());
  let scene = app.scene(0.0);
  assert!(says(&scene, "No moves left") && says(&scene, "Seed 1"));
}

#[test]
fn tiny_tiles_are_plain_squares() {
  let mut app = app(&session(PAIR));
  app.run(SETUP, 0.0);
  app.set_side(100);
  app.run(START, 0.0);
  let squares: usize = app
    .scene(0.0)
    .iter()
    .map(|painted| match &painted.shape {
      Shape::Squares { squares, .. } => squares.len(),
      _ => 0,
    })
    .sum();
  assert_eq!(squares, 10_000 + 2 * 625, "holes and tiles");
  app.set_reduced_motion(true);
  assert!(app.reduced_motion());
}

#[test]
fn every_button_has_its_own_name_for_screen_readers() {
  use Action::*;
  let actions = [
    Meter, NewGame, Undo, KeepGoing, Auto, Setup, Smaller, Larger, SameSeed, Start, Cancel,
  ];
  let names: std::collections::HashSet<_> = actions.map(spoken).into();
  assert_eq!(names.len(), actions.len());
}

#[test]
fn a_million_cells_are_one_image() {
  let mut app = app(&session(PAIR));
  app.run(LEFT, 0.0);
  app.run(SETUP, 0.0);
  app.set_side(1000);
  app.run(START, 0.0);
  let images: Vec<_> = app
    .scene(0.0)
    .into_iter()
    .filter_map(|painted| match painted.shape {
      Shape::Pixels { side, rgba, .. } => Some((side, rgba.len())),
      _ => None,
    })
    .collect();
  assert_eq!(images, [(1000, 4_000_000)]);
  assert!(!app.animating(0.0));
  let save = app.save();
  assert!(
    save.ends_with(';') && save.len() < 1_100_000,
    "saved without undo"
  );
}

#[test]
fn the_slider_reaches_every_end_and_common_sizes() {
  assert_eq!((side_at(0.0), side_at(1.0)), (3, 1000));
  for side in [3, 4, 5, 8, 10, 20, 100, 500, 1000] {
    assert_eq!(side_at(share_of(side)), side);
  }
}

/// The first plain squares painted above the empty cells.
fn small_tiles(app: &App, now: f64) -> Vec<(f64, f64)> {
  let scene = app.scene(now);
  let squares = scene.iter().filter_map(|painted| match &painted.shape {
    Shape::Squares { squares, .. } => Some(squares),
    _ => None,
  });
  squares
    .skip(1)
    .flatten()
    .map(|tile| (tile.x, tile.y))
    .collect()
}

#[test]
fn small_tiles_slide_for_players_and_for_the_solver() {
  let mut app = app(&session(PAIR));
  app.run(SETUP, 0.0);
  app.set_side(100);
  app.run(START, 0.0);
  assert!(!app.crossing(1000.0));
  let still = small_tiles(&app, 1000.0);
  assert!(app.run(LEFT, 1000.0));
  assert!(app.crossing(1000.0) && app.animating(1000.0));
  assert_eq!(small_tiles(&app, 1000.0), still, "starts where it was");
  let edge = app.layout().board.x + 0.2 * app.layout().board.w;
  let near = |now| {
    let tiles = small_tiles(&app, now);
    tiles.iter().filter(|(x, _)| *x < edge).count()
  };
  assert!(near(1000.0) < near(1060.0) && near(1060.0) < near(1170.0));
  assert!(!app.crossing(1180.0));

  app.run(AUTO, 2000.0);
  assert!(app.auto_step(2000.0));
  app.note_thinking(1, 50.0, 0.0);
  assert!(app.crossing(2200.0), "thinking does not shorten the slide");
  assert!(!app.crossing(2230.0));
  let moves = |app: &App| save::decode(&app.save()).unwrap().game.moves;
  let before = moves(&app);
  let sliding = small_tiles(&app, 2100.0);
  assert!(app.auto_step(2100.0));
  app.note_thinking(1, 50.0, 0.0);
  assert_eq!(moves(&app), before + 1, "the solver does not wait");
  assert_eq!(
    small_tiles(&app, 2100.0),
    sliding,
    "the slide goes on undisturbed"
  );
  assert!(!app.crossing(2230.0));
  app.set_reduced_motion(true);
  assert!(app.auto_step(3000.0) && !app.crossing(3000.0));
}

#[test]
fn trips_end_where_the_slide_puts_the_tiles() {
  for dir in Dir::ALL {
    let mut game = Game::new(30, 5, 1);
    for _ in 0..3 {
      game.advance(dir);
      game.advance(Dir::Left);
    }
    let mut sums = vec![0; 900];
    for trip in game.trips(dir) {
      sums[trip.to] += trip.value;
    }
    assert!(game.slide(dir, |_| ()));
    let values: Vec<u32> = game
      .cells
      .iter()
      .map(|cell| cell.map_or(0, |tile| tile.value))
      .collect();
    assert_eq!(sums, values, "{dir:?}");
  }
}

#[test]
fn the_dialog_names_the_build() {
  let mut app = app(&session(PAIR));
  app.run(SETUP, 0.0);
  assert!(!says(&app.scene(0.0), "Build "));
  app.set_build("1a2b3c4d".to_owned());
  assert!(says(&app.scene(0.0), "Build 1a2b3c4d"));
}

#[test]
fn turbo_starts_the_solver_and_shows_only_the_latest_board() {
  const TURBO: Command = Command::Press(Action::Turbo);
  let mut app = app(&session(PAIR));
  assert_eq!(key_command("t"), Some(TURBO));
  app.run(Command::Press(Action::Meter), 0.0);
  assert!(!app.turbo() && app.run(TURBO, 0.0) && app.auto() && app.turbo());
  let named = |app: &App, action| {
    app
      .controls()
      .iter()
      .any(|control| control.action == action)
  };
  assert!(named(&app, Action::Turbo) && !named(&app, Action::Undo));
  for _ in 0..50 {
    assert!(app.auto_step(0.0));
  }
  app.note_thinking(50, 30.0, 100.0);
  assert_eq!(save::decode(&app.save()).unwrap().game.moves, 50);
  let meter = app.meter().unwrap();
  meter.frame(1000.0, 1.0);
  assert_eq!(meter.readout()[5], ("Turbo", "500/s".to_owned()));
  meter.set_pace(Some(12_345.0));
  meter.reset();
  meter.frame(2000.0, 1.0);
  assert_eq!(meter.readout()[5].1, "12k/s");

  // Off again, without stopping the solver.
  assert!(!app.run(TURBO, 200.0) && app.auto() && !app.turbo());
  app.run(TURBO, 300.0);
  app.run(LEFT, 300.0);
  assert!(!app.auto() && !app.turbo());
  assert!(named(&app, Action::Undo));
}

#[test]
fn turbo_plays_to_the_end_and_never_slides_small_tiles() {
  const TURBO: Command = Command::Press(Action::Turbo);
  let mut app = app(&session(PAIR));
  app.run(SETUP, 0.0);
  assert!(!app.run(TURBO, 0.0) && !app.auto(), "not behind the dialog");
  app.set_side(100);
  app.run(START, 0.0);
  app.run(TURBO, 0.0);
  assert!(app.auto_step(0.0) && !app.crossing(0.0));
  app.run(SETUP, 0.0);
  app.set_side(3);
  app.run(START, 0.0);
  app.run(TURBO, 0.0);
  while app.auto_step(0.0) {}
  assert!(!app.auto() && says(&app.scene(0.0), "No moves left"));
}
