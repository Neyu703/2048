//! Frame rate and drawing time over the last frames. Only gaps between consecutive frames count,
//! so a pause is never a dip.

use std::collections::VecDeque;

const WINDOW: usize = 600;
/// Fewer frames than this say nothing yet.
const ENOUGH: usize = 10;
/// "Now" is the last half second.
const RECENT_MS: f64 = 500.0;
/// A gap this long means the page was suspended, not that a frame was slow.
const SUSPENDED_MS: f64 = 1000.0;
const REFRESH_MS: f64 = 250.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
  gap: f64,
  draw: f64,
}

/// Label and value of each figure, in display order.
pub type Readout = [(&'static str, String); 6];

#[derive(Clone, Debug, Default)]
pub struct Meter {
  frames: VecDeque<Frame>,
  previous: Option<f64>,
  refreshed: Option<f64>,
  readout: Readout,
  /// Moves per second the rules manage on this device.
  engine: Option<f64>,
  /// Milliseconds the solver needs for one move, while it plays or once it has.
  solver: Option<f64>,
  /// Moves per second in turbo mode, everything included.
  pace: Option<f64>,
}

fn rate(frames: usize, ms: f64) -> String {
  format!("{:.0}", frames as f64 * 1000.0 / ms)
}

/// 950, 12k or 3.4M.
fn compact(value: f64) -> String {
  if value >= 1e6 {
    format!("{:.1}M", value / 1e6)
  } else if value >= 1e3 {
    format!("{:.0}k", value / 1e3)
  } else {
    format!("{value:.0}")
  }
}

impl Meter {
  pub fn new(engine: Option<f64>, solver: Option<f64>) -> Self {
    let mut meter = Self {
      engine,
      solver,
      ..Self::default()
    };
    meter.readout = meter.read();
    meter
  }

  pub const fn set_solver(&mut self, solver: Option<f64>) {
    self.solver = solver;
  }

  pub const fn set_pace(&mut self, pace: Option<f64>) {
    self.pace = pace;
  }

  /// Forgets every frame, for a page that was out of sight.
  pub fn reset(&mut self) {
    let pace = self.pace;
    *self = Self::new(self.engine, self.solver);
    self.pace = pace;
  }

  /// Takes one frame, shown at `vsync`, that took `draw` milliseconds to draw.
  pub fn frame(&mut self, vsync: f64, draw: f64) {
    let gap = self.previous.map(|previous| vsync - previous);
    self.previous = Some(vsync);
    if let Some(gap) = gap.filter(|gap| (f64::EPSILON..SUSPENDED_MS).contains(gap)) {
      self.frames.truncate(WINDOW - 1);
      self.frames.push_front(Frame { gap, draw });
    }
    // Digits that change with every frame cannot be read.
    if self.refreshed.is_none_or(|at| vsync - at >= REFRESH_MS) {
      self.refreshed = Some(vsync);
      self.readout = self.read();
    }
  }

  pub const fn readout(&self) -> &Readout {
    &self.readout
  }

  fn read(&self) -> Readout {
    let count = self.frames.len();
    let mut figures = [const { None }; 5];
    if count >= ENOUGH {
      let (mut recent, mut ms) = (0, 0.0);
      for frame in &self.frames {
        if ms >= RECENT_MS {
          break;
        }
        recent += 1;
        ms += frame.gap;
      }
      let mut gaps: Vec<f64> = self.frames.iter().map(|frame| frame.gap).collect();
      gaps.sort_by(f64::total_cmp);
      let total: f64 = gaps.iter().sum();
      // Browsers round their clock, so only the average of many frames is meaningful.
      let draw = self.frames.iter().map(|frame| frame.draw).sum::<f64>() / count as f64;
      figures = [
        rate(recent, ms),
        rate(count, total),
        rate(1, gaps[(count * 99).div_ceil(100) - 1]),
        format!("{:.0} ms", gaps[count - 1]),
        format!("{draw:.1} ms"),
      ]
      .map(Some);
    }
    let [now, average, low, worst, draw] =
      figures.map(|figure| figure.unwrap_or_else(|| "–".to_owned()));
    let solver = self.solver.map_or_else(
      || {
        let engine = self.engine.map_or_else(|| "–".to_owned(), compact);
        ("Moves/s", engine)
      },
      |ms| ("Solver", format!("{ms:.2} ms")),
    );
    let last = self.pace.map_or(solver, |pace| {
      let digits = if pace < 10_000.0 {
        format!("{pace:.0}")
      } else {
        compact(pace)
      };
      ("Turbo", format!("{digits}/s"))
    });
    [
      ("FPS", now),
      ("Average", average),
      ("1% low", low),
      ("Worst", worst),
      ("Draw", draw),
      last,
    ]
  }
}
