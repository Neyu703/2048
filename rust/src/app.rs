//! The whole game without a browser: input in, shapes and texts out.

use crate::anim::Motion;
use crate::game::{Dir, Game, Ghost, MAX_SEED, MAX_SIDE, MIN_SIDE, SIDE, Status};
use crate::layout::Layout;
use crate::meter::Meter;
use crate::save;
use crate::scene::{self, Action, Control, Painted, Pointer, View};
use crate::session::Session;
use crate::solver::Solver;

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

/// The open dialog for size and seed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setup {
  pub side: usize,
  /// Up to nine digits; empty for a random seed.
  pub seed: String,
}

/// A solver at play, with the time it has needed so far.
#[derive(Clone, Copy, Debug, Default)]
struct Auto {
  moves: u32,
  ms: f64,
  /// The last move made small tiles set off.
  set_off: bool,
  turbo: Option<Turbo>,
}

/// When turbo mode was switched on, and the moves made since.
#[derive(Clone, Copy, Debug)]
struct Turbo {
  since: f64,
  moves: u32,
}

/// Boards larger than this are described in one sentence instead of cell by cell.
const SPOKEN_SIDE: usize = 6;

pub struct App {
  session: Session,
  motion: Motion,
  layout: Layout,
  pointer: Pointer,
  gesture: Gesture,
  reduced_motion: bool,
  /// Id of the deployed build, empty when unknown.
  build: String,
  /// Present while the performance figures are shown.
  meter: Option<Meter>,
  setup: Option<Setup>,
  auto: Option<Auto>,
  /// Built when first needed: its tables take a moment.
  solver: Option<Solver>,
  size: (f64, f64),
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
    "p" | "P" => Command::Press(Action::Auto),
    "t" | "T" => Command::Press(Action::Turbo),
    "b" | "B" => Command::Press(Action::Setup),
    "Escape" => Command::Press(Action::Cancel),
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
  pub fn new(saved: Option<&str>, seed: u32) -> Self {
    let session = saved
      .and_then(save::decode)
      .unwrap_or_else(|| Session::new(seed));
    Self {
      motion: Motion::none(),
      meter: session.figures.then(Meter::default),
      session,
      layout: Layout::new(0.0, 0.0, SIDE),
      pointer: Pointer::default(),
      gesture: Gesture::Idle,
      reduced_motion: false,
      build: String::new(),
      setup: None,
      auto: None,
      solver: None,
      size: (0.0, 0.0),
    }
  }

  pub fn resize(&mut self, width: f64, height: f64) {
    self.size = (width, height);
    self.layout = Layout::new(width, height, self.session.game.side);
    self.rest();
  }

  pub fn set_build(&mut self, build: String) {
    self.build = build;
  }

  pub const fn set_reduced_motion(&mut self, reduced: bool) {
    self.reduced_motion = reduced;
  }

  pub const fn reduced_motion(&self) -> bool {
    self.reduced_motion
  }

  /// Carries out a command; true if the game changed and should be saved.
  pub fn run(&mut self, command: Command, now: f64) -> bool {
    if command == Command::Press(Action::Meter) {
      self.meter = match self.meter {
        Some(_) => None,
        None => Some(Meter::new(None, None)),
      };
      self.session.figures = self.meter.is_some();
      return true;
    }
    if command == Command::Press(Action::Turbo) {
      return self.toggle_turbo(now);
    }
    // Whatever the player does takes over from the solver.
    let stopped = self.auto.take().is_some();
    let changed = match command {
      Command::Move(_) if self.setup.is_some() => false,
      Command::Move(dir) => {
        let ghosts = self.session.play(dir);
        if let Some(ghosts) = &ghosts {
          self.show(ghosts, now);
          if self.crowded()
            && let Some(before) = &self.session.previous
          {
            self.motion = Motion::crowd(before.trips(dir), now);
          }
        }
        ghosts.is_some()
      }
      Command::Press(action) => self.press(action, stopped, now),
    };
    changed || stopped
  }

  /// Switches turbo mode, starting the solver if it does not play yet; true if it did that.
  fn toggle_turbo(&mut self, now: f64) -> bool {
    let started = self.auto.is_none() && self.press(Action::Auto, false, now);
    if let Some(auto) = &mut self.auto {
      auto.turbo = match auto.turbo {
        Some(_) => None,
        None => Some(Turbo {
          since: now,
          moves: 0,
        }),
      };
      if let Some(meter) = &mut self.meter {
        meter.set_pace(None);
      }
      self.rest();
    }
    started
  }

  fn press(&mut self, action: Action, stopped: bool, now: f64) -> bool {
    match action {
      Action::Undo if self.setup.is_some() || !self.session.undo() => return false,
      Action::NewGame => self.session.restart(self.session.game.side, None),
      Action::KeepGoing => self.session.game.keep_going = true,
      Action::Auto => {
        if stopped || self.setup.is_some() || self.session.game.status() == Status::Over {
          return false;
        }
        self.session.assist();
        self.auto = Some(Auto::default());
        if let Some(meter) = &mut self.meter {
          meter.set_pace(None);
        }
      }
      Action::Start => {
        let Some(setup) = self.setup.take() else {
          return false;
        };
        let seed = setup.seed.parse().ok().filter(|&seed| seed > 0);
        self.session.restart(setup.side, seed);
      }
      Action::Setup => {
        self.setup = match self.setup {
          Some(_) => None,
          None => Some(Setup {
            side: self.session.game.side,
            seed: String::new(),
          }),
        };
        return false;
      }
      Action::Cancel => {
        self.setup = None;
        return false;
      }
      Action::SameSeed => {
        let seed = self.session.game.seed;
        if seed > 0 {
          self.set_seed(&seed.to_string());
        }
        return false;
      }
      Action::Smaller | Action::Larger => {
        let side = self.setup.as_ref().map_or(SIDE, |setup| setup.side);
        self.set_side(if action == Action::Larger {
          side + 1
        } else {
          side - 1
        });
        return false;
      }
      Action::Undo | Action::Meter | Action::Turbo => {}
    }
    // A new game started by key closes the dialog as well.
    self.setup = None;
    self.show(&[], now);
    true
  }

  /// Animates to the current game, or jumps there where motion would not help.
  fn show(&mut self, ghosts: &[Ghost], now: f64) {
    let game = &self.session.game;
    let resized = self.layout.count != game.side;
    if resized {
      self.layout = Layout::new(self.size.0, self.size.1, game.side);
    }
    if self.reduced_motion || self.auto.is_some() || resized || !self.layout.readable() {
      self.rest();
    } else {
      self.motion.go(game, ghosts, now);
    }
  }

  /// Whether tiles slide as plain squares, because there are too many to follow each.
  fn crowded(&self) -> bool {
    !self.reduced_motion && !self.layout.readable()
  }

  /// Shows the current game without motion.
  fn rest(&mut self) {
    self.motion = if self.layout.readable() {
      Motion::still(&self.session.game)
    } else {
      Motion::none()
    };
  }

  pub const fn setup(&self) -> Option<&Setup> {
    self.setup.as_ref()
  }

  pub fn set_side(&mut self, side: usize) {
    if let Some(setup) = &mut self.setup {
      setup.side = side.clamp(MIN_SIDE, MAX_SIDE);
    }
  }

  /// Keeps the digits of whatever was typed or pasted.
  pub fn set_seed(&mut self, text: &str) {
    if let Some(setup) = &mut self.setup {
      let length = MAX_SEED.to_string().len();
      setup.seed = text
        .chars()
        .filter(char::is_ascii_digit)
        .take(length)
        .collect();
    }
  }

  pub const fn auto(&self) -> bool {
    self.auto.is_some()
  }

  pub fn turbo(&self) -> bool {
    self.auto.is_some_and(|auto| auto.turbo.is_some())
  }

  /// One move of the solver. It never waits for small tiles: they finish their slide while the game
  /// goes on, and the next slide shows the move that is then the latest. False once there is none left, which also ends its run.
  pub fn auto_step(&mut self, now: f64) -> bool {
    if self.auto.is_none() {
      return false;
    }
    let solver = self.solver.get_or_insert_default();
    let Some(dir) = solver.best(&self.session.game) else {
      if self.turbo() {
        self.rest();
      }
      self.auto = None;
      return false;
    };
    if self.turbo() {
      // Nobody could see every move, so only `note_thinking` shows the board.
      self.session.game.advance(dir);
      return true;
    }
    let crowded = self.crowded();
    let sets_off = crowded && !self.crossing(now);
    if sets_off {
      self.motion = Motion::crowd(self.session.game.trips(dir), now);
    }
    self.session.game.advance(dir);
    if !crowded {
      self.show(&[], now);
    }
    if let Some(auto) = &mut self.auto {
      auto.set_off = sets_off;
    }
    true
  }

  /// Small tiles are still sliding.
  pub fn crossing(&self, now: f64) -> bool {
    self.motion.crossing(now).is_some()
  }

  /// Adds the time `moves` moves of the solver took, which ended at `now`.
  pub fn note_thinking(&mut self, moves: u32, ms: f64, now: f64) {
    if self.turbo() {
      self.rest();
    }
    if let Some(auto) = &mut self.auto {
      // The tiles set off once the solver has made up its mind.
      if auto.set_off {
        self.motion.delay(ms);
      }
      auto.moves += moves;
      auto.ms += ms;
      let average = auto.ms / f64::from(auto.moves.max(1));
      if let Some(meter) = &mut self.meter {
        meter.set_solver(Some(average));
        if let Some(turbo) = &mut auto.turbo {
          turbo.moves += moves;
          meter.set_pace(Some(
            f64::from(turbo.moves) * 1000.0 / (now - turbo.since).max(1.0),
          ));
        }
      }
    }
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

  fn view(&self) -> View<'_> {
    View {
      session: &self.session,
      layout: &self.layout,
      pointer: self.pointer,
      readout: self.meter.as_ref().map(Meter::readout),
      auto: self.auto(),
      turbo: self.turbo(),
      setup: self.setup.as_ref().map(|setup| setup.side),
      build: &self.build,
    }
  }

  pub fn scene(&self, now: f64) -> Vec<Painted> {
    scene::scene(&self.view(), &self.motion, now)
  }

  pub fn controls(&self) -> Vec<Control> {
    scene::controls(&self.view())
  }

  pub const fn layout(&self) -> &Layout {
    &self.layout
  }

  /// Whether another frame is wanted. The figures need a steady stream of them.
  pub fn animating(&self, now: f64) -> bool {
    self.auto() || self.meter.is_some() || self.motion.active(now)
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
    let Game { score, .. } = &self.session.game;
    scene::headline(self.session.game.status()).map_or_else(
      || format!("Score {score}"),
      |headline| format!("{headline}. Score {score}"),
    )
  }

  /// The board in words, row by row, or its key facts when that would take minutes to read.
  pub fn description(&self) -> String {
    let game = &self.session.game;
    let side = game.side;
    if side > SPOKEN_SIDE {
      return format!(
        "Board, {side} by {side}. Largest tile {}, {} cells empty.",
        game.largest(),
        game.count_empty()
      );
    }
    let rows = game.cells.chunks(side).map(|row| {
      let cells = row
        .iter()
        .map(|cell| cell.map_or_else(|| "empty".to_owned(), |tile| tile.value.to_string()));
      cells.collect::<Vec<_>>().join(", ")
    });
    format!("Board. {}.", rows.collect::<Vec<_>>().join("; "))
  }
}
