//! Turns the state into a flat list of shapes; the browser side only has to paint them.

use std::collections::BTreeMap;

use crate::anim::{Motion, Pose};
use crate::game::{Game, MAX_SIDE, MIN_SIDE, Status, Tile, Trip};
use crate::glyphs::{Lettering, Point};
use crate::layout::{Layout, Rect, TOUCH};
use crate::meter::Readout;
use crate::session::Session;
use crate::theme::{self, Rgb};

const RADIUS: f64 = 8.0;
/// Width of the slider's handle; the page gives the real one the same size.
pub const HANDLE: f64 = 28.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
  NewGame,
  Undo,
  KeepGoing,
  /// Shows or hides the performance figures.
  Meter,
  /// Starts or stops the solver.
  Auto,
  /// Lets the solver make as many moves as it can between two frames.
  Turbo,
  /// Opens the dialog for size and seed.
  Setup,
  Smaller,
  Larger,
  SameSeed,
  Start,
  Cancel,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
  Rect {
    rect: Rect,
    radius: f64,
    fill: Rgb,
  },
  /// Many sharp-cornered squares of one colour.
  Squares {
    squares: Vec<Rect>,
    fill: Rgb,
  },
  /// An image of `side` by `side` pixels in RGBA, stretched over `rect`.
  Pixels {
    rect: Rect,
    side: usize,
    rgba: Vec<u8>,
  },
  Border {
    rect: Rect,
    radius: f64,
    width: f64,
    ink: Rgb,
  },
  Strokes {
    lines: Vec<Vec<Point>>,
    width: f64,
    ink: Rgb,
  },
  /// One line centred on `at`.
  Text {
    text: String,
    at: Point,
    size: f64,
    weight: u16,
    ink: Rgb,
  },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Painted {
  pub shape: Shape,
  pub alpha: f64,
}

/// A button: painted here, and mirrored by a real one in the page for keyboard and VoiceOver.
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
  pub action: Action,
  pub label: String,
  pub rect: Rect,
  pub enabled: bool,
  face: Face,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Face {
  rest: Rgb,
  hover: Rgb,
  pressed: Rgb,
}

const QUIET: Face = Face {
  rest: theme::PANEL,
  hover: theme::PANEL_HOVER,
  pressed: theme::PANEL_PRESSED,
};
/// The dark end screen needs a lighter fill for the quiet button to stand out.
const SOLID: Face = Face {
  rest: theme::PANEL_HOVER,
  hover: theme::PANEL_PRESSED,
  pressed: theme::PANEL,
};
const LOUD: Face = Face {
  rest: theme::ACCENT,
  hover: theme::ACCENT_HOVER,
  pressed: theme::ACCENT_PRESSED,
};

/// What the pointer is doing to the buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pointer {
  pub hover: Option<Action>,
  pub pressed: Option<Action>,
}

/// Everything the page can show, and nothing about time.
#[derive(Clone, Copy)]
pub struct View<'a> {
  pub session: &'a Session,
  pub layout: &'a Layout,
  pub pointer: Pointer,
  pub readout: Option<&'a Readout>,
  /// The solver is playing.
  pub auto: bool,
  pub turbo: bool,
  /// Side length chosen in the open dialog.
  pub setup: Option<usize>,
  pub build: &'a str,
}

/// The name of an action for a screen reader.
pub const fn spoken(action: Action) -> &'static str {
  match action {
    Action::Meter => "2048. Performance figures",
    Action::NewGame => "New game",
    Action::Undo => "Undo",
    Action::KeepGoing => "Keep going",
    Action::Auto => "Let the solver play",
    Action::Turbo => "Turbo",
    Action::Setup => "Board size and seed",
    Action::Smaller => "Smaller board",
    Action::Larger => "Larger board",
    Action::SameSeed => "Use the seed of this game",
    Action::Start => "Start new game",
    Action::Cancel => "Cancel",
  }
}

fn size_label(side: usize) -> String {
  format!("{side} × {side}")
}

/// The buttons on screen, in tab order. The title comes first and has no face of its own.
pub fn controls(view: &View) -> Vec<Control> {
  let View {
    session, layout, ..
  } = view;
  let control = |action, rect, face| {
    let game = &session.game;
    let (label, enabled) = match action {
      Action::NewGame => ("New".to_owned(), true),
      Action::Undo => ("Undo".to_owned(), session.previous.is_some()),
      Action::Auto => (if view.auto { "Stop" } else { "Auto" }.to_owned(), true),
      Action::Setup => (size_label(game.side), true),
      Action::Smaller => ("−".to_owned(), view.setup > Some(MIN_SIDE)),
      Action::Larger => ("+".to_owned(), view.setup < Some(MAX_SIDE)),
      Action::SameSeed => ("Same seed".to_owned(), game.seed > 0),
      Action::Start => ("Start".to_owned(), true),
      Action::KeepGoing | Action::Cancel | Action::Meter | Action::Turbo => {
        (spoken(action).to_owned(), true)
      }
    };
    Control {
      action,
      label,
      rect,
      enabled,
      face,
    }
  };
  let mut out = vec![control(Action::Meter, layout.title.at_least(TOUCH), QUIET)];
  if view.setup.is_some() {
    let setup = &layout.setup;
    out.extend([
      control(Action::Smaller, setup.smaller, SOLID),
      control(Action::Larger, setup.larger, SOLID),
      control(Action::SameSeed, setup.same_seed, SOLID),
      control(Action::Start, setup.choices[0], LOUD),
      control(Action::Cancel, setup.choices[1], SOLID),
    ]);
    return out;
  }
  let ([new, undo, auto, size], [first, second]) = (layout.actions, layout.choices);
  let status = session.game.status();
  out.extend(match status {
    // The solver has nothing to undo while it plays.
    Status::Playing if view.auto => [
      control(Action::NewGame, new, QUIET),
      control(Action::Turbo, undo, if view.turbo { LOUD } else { QUIET }),
    ],
    Status::Playing => [
      control(Action::NewGame, new, QUIET),
      control(Action::Undo, undo, QUIET),
    ],
    Status::Won => [
      control(Action::KeepGoing, first, LOUD),
      control(Action::NewGame, second, SOLID),
    ],
    Status::Over => [
      control(Action::NewGame, first, LOUD),
      control(Action::Undo, second, SOLID),
    ],
  });
  if status != Status::Over {
    out.push(control(
      Action::Auto,
      auto,
      if view.auto { LOUD } else { QUIET },
    ));
  }
  out.push(control(Action::Setup, size, QUIET));
  out
}

pub const fn headline(status: Status) -> Option<&'static str> {
  match status {
    Status::Playing => None,
    Status::Won => Some("You made 2048"),
    Status::Over => Some("No moves left"),
  }
}

const fn rect(rect: Rect, radius: f64, fill: Rgb) -> Shape {
  Shape::Rect { rect, radius, fill }
}

fn text(text: impl Into<String>, at: Point, size: f64, weight: u16, ink: Rgb) -> Shape {
  Shape::Text {
    text: text.into(),
    at,
    size,
    weight,
    ink,
  }
}

fn number(value: u64, at: Point, width: f64, height: f64, ink: Rgb) -> Shape {
  let lettering = Lettering::fit(value, width, height);
  Shape::Strokes {
    lines: lettering.lines(value, at),
    width: lettering.stroke,
    ink,
  }
}

fn score(label: &str, value: u64, at: Rect) -> [Shape; 3] {
  let (x, h) = (at.centre().0, at.h);
  let size = (h * 0.2).clamp(13.0, 15.0);
  [
    rect(at, RADIUS, theme::PANEL),
    text(label, (x, at.y + h * 0.29), size, 500, theme::TEXT_MUTED),
    number(
      value,
      (x, at.y + h * 0.68),
      at.w - 24.0,
      h * 0.27,
      theme::TEXT,
    ),
  ]
}

fn button(control: &Control, pointer: Pointer) -> Vec<Shape> {
  let active = Some(control.action);
  // Four buttons share a row, so long labels have to shrink on narrow phones.
  let widest = (control.rect.w - 8.0) / (0.62 * control.label.chars().count() as f64);
  let size = widest.min((control.rect.h * 0.25).clamp(16.0, 18.0));
  let label = |ink| {
    text(
      control.label.as_str(),
      control.rect.centre(),
      size,
      600,
      ink,
    )
  };
  if !control.enabled {
    // Hollow but opaque: nothing behind may shine through.
    return vec![
      rect(control.rect, RADIUS, theme::STAGE),
      Shape::Border {
        rect: control.rect,
        radius: RADIUS,
        width: 2.0,
        ink: control.face.rest,
      },
      label(theme::DISABLED_INK),
    ];
  }
  let fill = if pointer.pressed == active {
    control.face.pressed
  } else if pointer.hover == active {
    control.face.hover
  } else {
    control.face.rest
  };
  vec![rect(control.rect, RADIUS, fill), label(theme::LIGHT_INK)]
}

fn figures(layout: &Layout, readout: &Readout) -> Vec<Shape> {
  let note = layout.note;
  let rows = readout.len().div_ceil(layout.columns);
  let (w, h) = (note.w / layout.columns as f64, note.h / rows as f64);
  let cell = |(i, (label, value)): (usize, &(&str, String))| {
    let x = note.x + ((i % layout.columns) as f64 + 0.5) * w;
    let y = note.y + ((i / layout.columns) as f64 + 0.5) * h;
    [
      text(*label, (x, y - 9.0), 12.0, 500, theme::TEXT_MUTED),
      text(value, (x, y + 8.0), 14.0, 600, theme::TEXT),
    ]
  };
  readout.iter().enumerate().flat_map(cell).collect()
}

fn tile(layout: &Layout, pose: &Pose) -> [Shape; 3] {
  let cell = layout.cell(pose.column, pose.row);
  let (x, y) = cell.centre();
  let side = cell.w * pose.scale;
  let square = Rect::new(x - side / 2.0, y - side / 2.0, side, side);
  let radius = layout.gap * pose.scale;
  let colours = theme::tile_colours(pose.value);
  // One and two digits have width to spare, so they stand taller.
  let tall = if pose.value < 100 { 0.42 } else { 0.34 };
  [
    rect(square, radius, colours.fill),
    Shape::Border {
      rect: square,
      radius,
      width: 2.0,
      ink: colours.rim,
    },
    number(
      u64::from(pose.value),
      (x, y),
      side * 0.66,
      side * tall,
      colours.ink,
    ),
  ]
}

/// Calls `see` with value, column and row of every small tile, wherever it is right now.
fn each_tile(game: &Game, motion: &Motion, now: f64, mut see: impl FnMut(u32, f64, f64)) {
  let place = |at: usize| ((at % game.side) as f64, (at / game.side) as f64);
  if let Some((trips, share)) = motion.crossing(now) {
    for trip in trips {
      let ((x, y), (to_x, to_y)) = (place(trip.from), place(trip.to));
      see(trip.value, x + (to_x - x) * share, y + (to_y - y) * share);
    }
    return;
  }
  for (at, cell) in game.cells.iter().enumerate() {
    if let Some(tile) = cell {
      let (x, y) = place(at);
      see(tile.value, x, y);
    }
  }
}

/// A board whose tiles are too small for numbers.
fn squares(layout: &Layout, game: &Game, motion: &Motion, now: f64) -> Vec<Shape> {
  let side = game.side;
  let holes = (0..side * side).map(|at| layout.cell((at % side) as f64, (at / side) as f64));
  let mut shapes = vec![Shape::Squares {
    squares: holes.collect(),
    fill: theme::EMPTY_CELL,
  }];
  let mut by_colour: BTreeMap<Rgb, Vec<Rect>> = BTreeMap::new();
  each_tile(game, motion, now, |value, column, row| {
    let fill = theme::tile_colours(value).fill;
    by_colour
      .entry(fill)
      .or_default()
      .push(layout.cell(column, row));
  });
  let shape = |(fill, squares)| Shape::Squares { squares, fill };
  shapes.extend(by_colour.into_iter().map(shape));
  shapes
}

/// A board whose cells are about as small as the pixels of the screen.
fn pixels(layout: &Layout, game: &Game, motion: &Motion, now: f64) -> Shape {
  let mut palette = vec![theme::EMPTY_CELL];
  palette.extend((1..32).map(|exponent| theme::tile_colours(1 << exponent).fill));
  let opaque = |colour: Rgb| {
    let [_, r, g, b] = colour.to_be_bytes();
    [r, g, b, 255]
  };
  let palette: Vec<[u8; 4]> = palette.into_iter().map(opaque).collect();
  let colour = |value: u32| palette[value.trailing_zeros() as usize];
  let side = game.side;
  let rgba = if let Some((trips, share)) = motion.crossing(now) {
    let mut rgba = palette[0].repeat(side * side);
    for &Trip { value, from, to } in trips {
      // Tiles move along rows or columns only, so their way is a number of equal steps.
      let way = to as f64 - from as f64;
      let step = if way.abs() < side as f64 {
        1.0
      } else {
        side as f64
      };
      let at = (from as f64 + (way / step * share + 0.5).floor() * step) as usize * 4;
      rgba[at..at + 4].copy_from_slice(&colour(value));
    }
    rgba
  } else {
    let pixel = |cell: &Option<Tile>| cell.map_or(palette[0], |tile| colour(tile.value));
    let mut rgba = Vec::with_capacity(side * side * 4);
    for cell in &game.cells {
      rgba.extend_from_slice(&pixel(cell));
    }
    rgba
  };
  Shape::Pixels {
    rect: layout.board,
    side,
    rgba,
  }
}

/// How far along the slider a size is, from 0 to 1. Equal steps multiply the size, because small
/// boards differ more from each other than large ones.
pub fn share_of(side: usize) -> f64 {
  (side as f64 / MIN_SIDE as f64).ln() / (MAX_SIDE as f64 / MIN_SIDE as f64).ln()
}

/// The size at `share` of the slider.
pub fn side_at(share: f64) -> usize {
  let side = MIN_SIDE as f64 * (MAX_SIDE as f64 / MIN_SIDE as f64).powf(share);
  (side.round() as usize).clamp(MIN_SIDE, MAX_SIDE)
}

fn end_screen(layout: &Layout, session: &Session, title: &str) -> [Shape; 3] {
  let (x, y) = layout.board.centre();
  let size = (layout.board.w * 0.09).min(30.0);
  let game = &session.game;
  let ink = theme::TEXT_MUTED;
  [
    text(title, (x, y - 72.0), size, 700, theme::TEXT),
    text(run_label(session), (x, y - 38.0), 16.0, 500, ink),
    text(
      if game.seed > 0 {
        format!("Seed {}", game.seed)
      } else {
        String::new()
      },
      (x, y - 14.0),
      16.0,
      500,
      ink,
    ),
  ]
}

fn run_label(session: &Session) -> String {
  let game = &session.game;
  format!("Score {} in {} moves", game.score, game.moves)
}

fn dialog(layout: &Layout, side: usize, build: &str) -> Vec<Shape> {
  let setup = &layout.setup;
  let slider = setup.slider;
  let handle = slider.x + share_of(side) * (slider.w - HANDLE);
  let middle = slider.centre().1;
  let bar = |x: f64, w: f64| Rect::new(x, middle - 3.0, w, 6.0);
  let label = setup.seed_label;
  let version = if build.is_empty() {
    String::new()
  } else {
    format!("Build {build}")
  };
  vec![
    text(version, setup.build.centre(), 12.0, 500, theme::TEXT_MUTED),
    text(
      size_label(side),
      setup.size.centre(),
      28.0,
      700,
      theme::TEXT,
    ),
    rect(bar(slider.x, slider.w), 3.0, theme::PANEL_PRESSED),
    rect(
      bar(slider.x, handle - slider.x + HANDLE / 2.0),
      3.0,
      theme::WORDMARK,
    ),
    rect(
      Rect::new(handle, middle - HANDLE / 2.0, HANDLE, HANDLE),
      HANDLE / 2.0,
      theme::TEXT,
    ),
    text(
      "Seed",
      (label.x + 17.0, label.y + 10.0),
      13.0,
      500,
      theme::TEXT_MUTED,
    ),
    rect(setup.seed, RADIUS, theme::STAGE),
    Shape::Border {
      rect: setup.seed,
      radius: RADIUS,
      width: 1.5,
      ink: theme::DISABLED_INK,
    },
  ]
}

pub fn scene(view: &View, motion: &Motion, now: f64) -> Vec<Painted> {
  let View {
    session,
    layout,
    pointer,
    readout,
    ..
  } = *view;
  let game = &session.game;
  let mut out = Vec::new();
  let mut paint = |alpha: f64, shapes: Vec<Shape>| {
    out.extend(shapes.into_iter().map(|shape| Painted { shape, alpha }));
  };
  let title = layout.title;
  let height = title.h.min(title.w * 0.4) * 0.86;
  let ink = if [pointer.hover, pointer.pressed].contains(&Some(Action::Meter)) {
    theme::WORDMARK_ACTIVE
  } else {
    theme::WORDMARK
  };
  let width = title.w - height / 6.0;
  paint(1.0, vec![number(2048, title.centre(), width, height, ink)]);
  paint(1.0, score("Score", game.score, layout.scores[0]).into());
  paint(1.0, score("Best", session.best(), layout.scores[1]).into());

  let corner = (layout.gap * 2.0).max(4.0);
  paint(1.0, vec![rect(layout.board, corner, theme::PANEL)]);
  if !layout.separate() {
    paint(1.0, vec![pixels(layout, game, motion, now)]);
  } else if !layout.readable() {
    paint(1.0, squares(layout, game, motion, now));
  } else {
    for at in 0..game.cells.len() {
      let cell = layout.cell((at % game.side) as f64, (at / game.side) as f64);
      paint(1.0, vec![rect(cell, layout.gap, theme::EMPTY_CELL)]);
    }
    for pose in motion.poses(now) {
      paint(pose.alpha, tile(layout, &pose).into());
    }
  }

  let status = game.status();
  let mut shown = 1.0;
  if let Some(side) = view.setup {
    paint(1.0, vec![rect(layout.board, corner, theme::PANEL)]);
    paint(1.0, dialog(layout, side, view.build));
  } else if let Some(title) = headline(status) {
    shown = motion.veil(now);
    paint(shown * 0.95, vec![rect(layout.board, corner, theme::STAGE)]);
    paint(shown, end_screen(layout, session, title).into());
  }
  if let Some(readout) = readout {
    paint(1.0, figures(layout, readout));
  } else if layout.columns == 6
    && view.setup.is_none()
    && status == Status::Playing
    && game.score == 0
    && session.previous.is_none()
  {
    let ink = theme::TEXT_MUTED;
    let at = layout.note.centre();
    paint(1.0, vec![text("Swipe to move", at, 15.0, 500, ink)]);
  }
  for control in &controls(view)[1..] {
    paint(shown, button(control, pointer));
  }
  out
}
