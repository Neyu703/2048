//! A stroke typeface for the digits, so numbers look the same on every device and in the icons.

/// The strokes of each digit as polylines on a grid 4 wide and 6 high, two characters per point.
const OUTLINES: [&str; 10] = [
  "103041453616050110",
  "112026 1636",
  "01103041420646",
  "01103041423313 334445361605",
  "300444 3036",
  "400003334445361605",
  "4130100105163645443303",
  "004016",
  "130201103041423313 1304051636454433",
  "0516364541301001021343",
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
      let place = |point: &[u8]| {
        let [x, y] = [point[0], point[1]].map(|digit| f64::from(digit - b'0'));
        (x0 + x * self.ux, top + y * self.uy)
      };
      out.extend(
        OUTLINES[digit]
          .split(' ')
          .map(|line| line.as_bytes().chunks(2).map(place).collect()),
      );
      pen += columns + GAP;
    }
    out
  }
}
