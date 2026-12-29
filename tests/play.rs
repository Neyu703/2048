mod common;

use common::{STUCK, app, session};
use rust_2048::app::{App, Command, key_command};
use rust_2048::game::{CELLS, Dir};
use rust_2048::save;
use rust_2048::scene::{Action, Painted, Shape};
use rust_2048::theme;

const PAIR: [u32; CELLS] = [2, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
const NEARLY: [u32; CELLS] = [1024, 1024, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
const LEFT: Command = Command::Move(Dir::Left);
const UNDO: Command = Command::Press(Action::Undo);
const METER: Command = Command::Press(Action::Meter);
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
  assert!(app.controls()[1].enabled);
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
  assert!(says(&scene, "You made 2048") && says(&scene, "Score 2048"));
  assert_eq!(app.announcement(), "You made 2048. Score 2048");
  assert_eq!(app.controls()[0].label, "Keep going");
  assert!(app.run(Command::Press(Action::KeepGoing), 1000.0));
  assert_eq!(app.controls()[0].label, "New game");
  assert!(!says(&app.scene(2000.0), "You made 2048"));
}

#[test]
fn a_full_board_ends_the_game() {
  let app = app(&session(STUCK));
  assert!(says(&app.scene(0.0), "No moves left"));
  let [new, undo, _] = app.controls();
  assert_eq!((new.label, new.enabled), ("New game", true));
  assert_eq!((undo.label, undo.enabled), ("Undo", false));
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
    let title = app.controls()[2];
    assert_eq!(title.action, Action::Meter);
    assert!(title.rect.h >= 44.0);
    assert!(app.meter().is_none() && !app.animating(0.0));
    assert!(!app.run(METER, 0.0), "nothing to save");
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
