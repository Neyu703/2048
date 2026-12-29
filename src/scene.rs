//! Turns the state into a flat list of shapes; the browser side only has to paint them.

use crate::anim::{Motion, Pose};
use crate::game::{CELLS, SIDE, Status};
use crate::glyphs::{Lettering, Point};
use crate::layout::{Layout, Rect};
use crate::meter::Readout;
use crate::session::Session;
use crate::theme::{self, Rgb};

const RADIUS: f64 = 8.0;
/// Smallest comfortable height for a finger.
const TOUCH: f64 = 44.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
  NewGame,
  Undo,
  KeepGoing,
  /// Shows or hides the performance figures.
  Meter,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
  Rect {
    rect: Rect,
    radius: f64,
    fill: Rgb,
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
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Control {
  pub action: Action,
  pub label: &'static str,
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

pub fn controls(session: &Session, layout: &Layout) -> [Control; 3] {
  let control = |action, rect, face| {
    let (label, enabled) = match action {
      Action::NewGame => ("New game", true),
      Action::Undo => ("Undo", session.previous.is_some()),
      Action::KeepGoing => ("Keep going", true),
      Action::Meter => ("2048. Performance figures", true),
    };
    Control {
      action,
      label,
      rect,
      enabled,
      face,
    }
  };
  let ([left, right], [first, second]) = (layout.actions, layout.choices);
  let [one, two] = match session.game.status() {
    Status::Playing => [
      control(Action::NewGame, left, QUIET),
      control(Action::Undo, right, QUIET),
    ],
    Status::Won => [
      control(Action::KeepGoing, first, LOUD),
      control(Action::NewGame, second, SOLID),
    ],
    Status::Over => [
      control(Action::NewGame, first, LOUD),
      control(Action::Undo, second, SOLID),
    ],
  };
  let title = control(Action::Meter, layout.title.at_least(TOUCH), QUIET);
  [one, two, title]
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
  let x = at.centre().0;
  [
    rect(at, RADIUS, theme::PANEL),
    text(label, (x, at.y + 16.0), 13.0, 500, theme::TEXT_MUTED),
    number(value, (x, at.y + 38.0), at.w - 24.0, 15.0, theme::TEXT),
  ]
}

fn button(control: &Control, pointer: Pointer) -> Vec<Shape> {
  let active = Some(control.action);
  let label = |ink| text(control.label, control.rect.centre(), 16.0, 600, ink);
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

fn end_screen(layout: &Layout, session: &Session, title: &str) -> [Shape; 3] {
  let (x, y) = layout.board.centre();
  let size = (layout.board.w * 0.09).min(30.0);
  [
    rect(layout.board, layout.gap * 2.0, theme::STAGE),
    text(title, (x, y - 52.0), size, 700, theme::TEXT),
    text(
      format!("Score {}", session.game.score),
      (x, y - 18.0),
      16.0,
      500,
      theme::TEXT_MUTED,
    ),
  ]
}

pub fn scene(
  session: &Session,
  layout: &Layout,
  motion: &Motion,
  pointer: Pointer,
  readout: Option<&Readout>,
  now: f64,
) -> Vec<Painted> {
  let mut out = Vec::new();
  let mut paint = |alpha: f64, shapes: &[Shape]| {
    out.extend(shapes.iter().cloned().map(|shape| Painted { shape, alpha }));
  };
  let title = layout.title;
  let height = title.h.min(title.w * 0.4) * 0.86;
  let ink = if [pointer.hover, pointer.pressed].contains(&Some(Action::Meter)) {
    theme::WORDMARK_ACTIVE
  } else {
    theme::WORDMARK
  };
  paint(
    1.0,
    &[number(
      2048,
      title.centre(),
      title.w - height / 6.0,
      height,
      ink,
    )],
  );
  paint(1.0, &score("Score", session.game.score, layout.scores[0]));
  paint(1.0, &score("Best", session.best, layout.scores[1]));

  paint(1.0, &[rect(layout.board, layout.gap * 2.0, theme::PANEL)]);
  for i in 0..CELLS {
    let cell = layout.cell((i % SIDE) as f64, (i / SIDE) as f64);
    paint(1.0, &[rect(cell, layout.gap, theme::EMPTY_CELL)]);
  }
  for pose in motion.poses(now) {
    paint(pose.alpha, &tile(layout, &pose));
  }

  let mut shown = 1.0;
  if let Some(title) = headline(session.game.status()) {
    shown = motion.veil(now);
    let [shade, words @ ..] = end_screen(layout, session, title);
    paint(shown * 0.95, &[shade]);
    paint(shown, &words);
  }
  if let Some(readout) = readout {
    paint(1.0, &figures(layout, readout));
  } else if layout.columns == 6
    && session.game.status() == Status::Playing
    && session.game.score == 0
    && session.previous.is_none()
  {
    let ink = theme::TEXT_MUTED;
    paint(
      1.0,
      &[text("Swipe to move", layout.note.centre(), 15.0, 500, ink)],
    );
  }
  for control in &controls(session, layout)[..2] {
    paint(shown, &button(control, pointer));
  }
  out
}
