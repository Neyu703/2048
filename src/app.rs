//! The whole game without a browser: input in, shapes and texts out.

use crate::anim::Motion;
use crate::game::{Dir, Game, SIDE};
use crate::layout::Layout;
use crate::meter::Meter;
use crate::save;
use crate::scene::{self, Action, Control, Painted, Pointer};
use crate::session::Session;

/// Travel before a gesture counts as a swipe.
const SWIPE_DISTANCE: f64 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
  Move(Dir),
  Press(Action),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Gesture {
  #[default]
  Idle,
  /// A finger is down here and has not moved the board yet.
  Down(f64, f64),
  /// This gesture has already moved; one swipe, one move.
  Swiped,
}

pub struct App {
  session: Session,
  motion: Motion,
  layout: Layout,
  pointer: Pointer,
  gesture: Gesture,
  reduced_motion: bool,
  /// Present while the performance figures are shown.
  meter: Option<Meter>,
}

/// The command bound to a `KeyboardEvent.key`.
pub fn key_command(key: &str) -> Option<Command> {
  Some(match key {
    "ArrowUp" | "w" | "W" => Command::Move(Dir::Up),
    "ArrowLeft" | "a" | "A" => Command::Move(Dir::Left),
    "ArrowDown" | "s" | "S" => Command::Move(Dir::Down),
    "ArrowRight" | "d" | "D" => Command::Move(Dir::Right),
    "r" | "R" => Command::Press(Action::NewGame),
    "f" | "F" => Command::Press(Action::Meter),
    "u" | "U" => Command::Press(Action::Undo),
    _ => return None,
  })
}

/// Direction of a swipe, or `None` for a tap or a short wobble.
fn swipe(dx: f64, dy: f64) -> Option<Dir> {
  if dx.abs().max(dy.abs()) < SWIPE_DISTANCE {
    return None;
  }
  Some(match (dx.abs() > dy.abs(), dx < 0.0, dy < 0.0) {
    (true, true, _) => Dir::Left,
    (true, false, _) => Dir::Right,
    (false, _, true) => Dir::Up,
    (false, _, false) => Dir::Down,
  })
}

impl App {
  /// Resumes `saved` if it is a valid save, otherwise deals a new game from `seed`.
  pub fn new(saved: Option<&str>, seed: u64) -> Self {
    let session = saved
      .and_then(save::decode)
      .unwrap_or_else(|| Session::new(seed));
    Self {
      motion: Motion::still(&session.game.cells),
      session,
      layout: Layout::new(0.0, 0.0),
      pointer: Pointer::default(),
      gesture: Gesture::Idle,
      reduced_motion: false,
      meter: None,
    }
  }

  pub fn resize(&mut self, width: f64, height: f64) {
    self.layout = Layout::new(width, height);
  }

  pub const fn set_reduced_motion(&mut self, reduced: bool) {
    self.reduced_motion = reduced;
  }

  /// Carries out a command; true if the game changed and should be saved.
  pub fn run(&mut self, command: Command, now: f64) -> bool {
    let ghosts = match command {
      Command::Move(dir) => match self.session.play(dir) {
        Some(ghosts) => ghosts,
        None => return false,
      },
      Command::Press(Action::Undo) if !self.session.undo() => return false,
      Command::Press(Action::Undo) => Vec::new(),
      Command::Press(Action::NewGame) => {
        self.session.restart();
        Vec::new()
      }
      Command::Press(Action::Meter) => {
        self.meter = match self.meter {
          Some(_) => None,
          None => Some(Meter::new(None)),
        };
        return false;
      }
      Command::Press(Action::KeepGoing) => {
        self.session.game.keep_going = true;
        Vec::new()
      }
    };
    let cells = &self.session.game.cells;
    if self.reduced_motion {
      self.motion = Motion::still(cells);
    } else {
      self.motion.go(cells, &ghosts, now);
    }
    true
  }

  /// `on` is the button under the pointer.
  pub const fn pointer_down(&mut self, x: f64, y: f64, on: Option<Action>) {
    self.gesture = Gesture::Down(x, y);
    self.pointer.pressed = on;
  }

  /// Moves as soon as the gesture is long enough, without waiting for the finger to lift.
  pub fn pointer_move(&mut self, x: f64, y: f64) -> Option<Command> {
    let Gesture::Down(start_x, start_y) = self.gesture else {
      return None;
    };
    let dir = swipe(x - start_x, y - start_y)?;
    self.gesture = Gesture::Swiped;
    self.pointer.pressed = None;
    Some(Command::Move(dir))
  }

  /// The swipe stays remembered until the next press, because the browser's click comes after this.
  pub const fn pointer_up(&mut self) {
    if !matches!(self.gesture, Gesture::Swiped) {
      self.gesture = Gesture::Idle;
    }
    self.pointer.pressed = None;
  }

  pub const fn hover(&mut self, on: Option<Action>) {
    self.pointer.hover = on;
  }

  /// A click on a button, `by_pointer` or by keyboard. The pointer click that ends a swipe is not one.
  pub fn click(&mut self, action: Action, by_pointer: bool) -> Option<Command> {
    let swiped = std::mem::take(&mut self.gesture) == Gesture::Swiped;
    (!(swiped && by_pointer)).then_some(Command::Press(action))
  }

  pub fn scene(&self, now: f64) -> Vec<Painted> {
    scene::scene(
      &self.session,
      &self.layout,
      &self.motion,
      self.pointer,
      self.meter.as_ref().map(Meter::readout),
      now,
    )
  }

  pub fn controls(&self) -> [Control; 3] {
    scene::controls(&self.session, &self.layout)
  }

  /// Whether another frame is wanted. The figures need a steady stream of them.
  pub fn animating(&self, now: f64) -> bool {
    self.meter.is_some() || self.motion.active(now)
  }

  pub const fn meter_shown(&self) -> bool {
    self.meter.is_some()
  }

  pub const fn meter(&mut self) -> Option<&mut Meter> {
    self.meter.as_mut()
  }

  pub fn save(&self) -> String {
    save::encode(&self.session)
  }

  /// What a screen reader announces after a move.
  pub fn announcement(&self) -> String {
    let Game { score, .. } = self.session.game;
    scene::headline(self.session.game.status()).map_or_else(
      || format!("Score {score}"),
      |headline| format!("{headline}. Score {score}"),
    )
  }

  /// The board in words, row by row.
  pub fn description(&self) -> String {
    let rows = self.session.game.cells.chunks(SIDE).map(|row| {
      let cells = row
        .iter()
        .map(|cell| cell.map_or_else(|| "empty".to_owned(), |tile| tile.value.to_string()));
      cells.collect::<Vec<_>>().join(", ")
    });
    format!("Board. {}.", rows.collect::<Vec<_>>().join("; "))
  }
}
