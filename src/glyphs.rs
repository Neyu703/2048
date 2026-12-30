//! A stroke typeface for the digits, so numbers look the same on every device and in the icons.

/// The strokes of each digit as polylines on a grid 4 wide and 6 high.
const OUTLINES: [&[&[(u8, u8)]]; 10] = [
  &[&[
    (1, 0),
    (3, 0),
    (4, 1),
    (4, 5),
    (3, 6),
    (1, 6),
    (0, 5),
    (0, 1),
    (1, 0),
  ]],
  &[&[(1, 1), (2, 0), (2, 6)], &[(1, 6), (3, 6)]],
  &[&[(0, 1), (1, 0), (3, 0), (4, 1), (4, 2), (0, 6), (4, 6)]],
  &[
    &[(0, 1), (1, 0), (3, 0), (4, 1), (4, 2), (3, 3), (1, 3)],
    &[(3, 3), (4, 4), (4, 5), (3, 6), (1, 6), (0, 5)],
  ],
  &[&[(3, 0), (0, 4), (4, 4)], &[(3, 0), (3, 6)]],
  &[&[
    (4, 0),
    (0, 0),
    (0, 3),
    (3, 3),
    (4, 4),
    (4, 5),
    (3, 6),
    (1, 6),
    (0, 5),
  ]],
  &[&[
    (4, 1),
    (3, 0),
    (1, 0),
    (0, 1),
    (0, 5),
    (1, 6),
    (3, 6),
    (4, 5),
    (4, 4),
    (3, 3),
    (0, 3),
  ]],
  &[&[(0, 0), (4, 0), (1, 6)]],
  &[
    &[
      (1, 3),
      (0, 2),
      (0, 1),
      (1, 0),
      (3, 0),
      (4, 1),
      (4, 2),
      (3, 3),
      (1, 3),
    ],
    &[
      (1, 3),
      (0, 4),
      (0, 5),
      (1, 6),
      (3, 6),
      (4, 5),
      (4, 4),
      (3, 3),
    ],
  ],
  &[&[
    (0, 5),
    (1, 6),
    (3, 6),
    (4, 5),
    (4, 1),
    (3, 0),
    (1, 0),
    (0, 1),
    (0, 2),
    (1, 3),
    (4, 3),
  ]],
];

/// Space between two digits, in grid units.
const GAP: f64 = 2.0;
const ROWS: f64 = 6.0;

pub type Point = (f64, f64);

/// Size of one grid unit across and down, and the stroke width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lettering {
  pub ux: f64,
  pub uy: f64,
  pub stroke: f64,
}

/// Empty grid columns left of a digit, and the columns it covers. Only the 1 is narrow;
/// trimming it keeps numbers such as 16 optically centred.
const fn metrics(digit: usize) -> (f64, f64) {
  if digit == 1 { (1.0, 2.0) } else { (0.0, 4.0) }
}

fn digits(mut number: u64) -> Vec<usize> {
  let mut out = vec![(number % 10) as usize];
  while number >= 10 {
    number /= 10;
    out.insert(0, (number % 10) as usize);
  }
  out
}

/// Width of `number` in grid units.
fn units(number: u64) -> f64 {
  digits(number)
    .iter()
    .map(|&digit| metrics(digit).1 + GAP)
    .sum::<f64>()
    - GAP
}

impl Lettering {
  /// The largest lettering for `number` inside `width` by `height`.
  pub fn fit(number: u64, width: f64, height: f64) -> Self {
    let ux = (height / ROWS).min(width / units(number));
    Self {
      ux,
      // Long numbers get narrow, tall digits rather than tiny ones.
      uy: (height / ROWS).min(ux * 1.5),
      // Not too thin to see, not so thick that small digits clot.
      stroke: (ux * 1.05).max(f64::min(1.6, ux * 1.6)),
    }
  }

  pub fn width(self, number: u64) -> f64 {
    units(number) * self.ux + self.stroke
  }

  pub fn height(self) -> f64 {
    ROWS * self.uy + self.stroke
  }

  /// The polylines of `number`, centred on `centre`.
  pub fn lines(self, number: u64, centre: Point) -> Vec<Vec<Point>> {
    let left = centre.0 - units(number) * self.ux / 2.0;
    let top = centre.1 - ROWS * self.uy / 2.0;
    let mut pen = 0.0;
    let mut out = Vec::new();
    for digit in digits(number) {
      let (trim, columns) = metrics(digit);
      let x0 = left + (pen - trim) * self.ux;
      let place = |&(x, y): &(u8, u8)| (x0 + f64::from(x) * self.ux, top + f64::from(y) * self.uy);
      out.extend(
        OUTLINES[digit]
          .iter()
          .map(|line| line.iter().map(place).collect()),
      );
      pen += columns + GAP;
    }
    out
  }
}
