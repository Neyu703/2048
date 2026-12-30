//! Icons and splash screen, rasterised from the game's own digits.

use rust_2048::glyphs::{Lettering, Point};
use rust_2048::theme::{self, Rgb};

struct Strokes {
  lines: Vec<Vec<Point>>,
  width: f64,
}

fn strokes(number: u64, lettering: Lettering, centre: Point) -> Strokes {
  Strokes {
    lines: lettering.lines(number, centre),
    width: lettering.stroke,
  }
}

/// Distance from `p` to the line between `a` and `b`.
fn distance(a: Point, b: Point, p: Point) -> f64 {
  let (dx, dy) = (b.0 - a.0, b.1 - a.1);
  let along = ((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy);
  let t = along.clamp(0.0, 1.0);
  (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

const fn channels(colour: Rgb) -> [u8; 3] {
  let [_, r, g, b] = colour.to_be_bytes();
  [r, g, b]
}

fn png(
  width: u32,
  height: u32,
  back: Rgb,
  ink: Rgb,
  words: &[Strokes],
) -> Result<Vec<u8>, png::EncodingError> {
  let (back, ink) = (channels(back), channels(ink));
  let mut pixels = back.repeat(width as usize * height as usize);
  for word in words {
    for ends in word.lines.iter().flat_map(|line| line.windows(2)) {
      let (a, b) = (ends[0], ends[1]);
      let reach = word.width / 2.0 + 1.0;
      let span = |a: f64, b: f64, limit: u32| {
        (a.min(b) - reach).max(0.0) as u32..((a.max(b) + reach) as u32 + 1).min(limit)
      };
      for y in span(a.1, b.1, height) {
        for x in span(a.0, b.0, width) {
          let centre = (f64::from(x) + 0.5, f64::from(y) + 0.5);
          let cover = (word.width / 2.0 + 0.5 - distance(a, b, centre)).clamp(0.0, 1.0);
          let at = (y as usize * width as usize + x as usize) * 3;
          for (i, pixel) in pixels[at..at + 3].iter_mut().enumerate() {
            let full = f64::from(ink[i]) - f64::from(back[i]);
            let mixed = (f64::from(back[i]) + full * cover).round();
            // Strokes overlap at their joints: keep whichever covers more.
            if (mixed - f64::from(back[i])).abs() > (f64::from(*pixel) - f64::from(back[i])).abs() {
              *pixel = mixed as u8;
            }
          }
        }
      }
    }
  }
  let mut out = Vec::new();
  let mut encoder = png::Encoder::new(&mut out, width, height);
  encoder.set_color(png::ColorType::Rgb);
  encoder.set_compression(png::Compression::High);
  let mut writer = encoder.write_header()?;
  writer.write_image_data(&pixels)?;
  writer.finish()?;
  Ok(out)
}

/// "20" above "48", as four tiles of a board would read.
/// Coloured digits on a dark ground: iOS replaces the ground in dark mode and keeps the digits.
pub fn icon(size: u32) -> Result<Vec<u8>, png::EncodingError> {
  let side = f64::from(size);
  let unit = side / 17.0;
  let lettering = Lettering {
    ux: unit,
    uy: unit * 0.9,
    stroke: unit * 1.25,
  };
  let shift = (lettering.height() + unit) / 2.0;
  let middle = side / 2.0;
  let words = [
    strokes(20, lettering, (middle, middle - shift)),
    strokes(48, lettering, (middle, middle + shift)),
  ];
  png(size, size, theme::STAGE, theme::WORDMARK_ACTIVE, &words)
}

/// What iOS shows while the home screen app starts.
pub fn splash(width: u32, height: u32) -> Result<Vec<u8>, png::EncodingError> {
  let (w, h) = (f64::from(width), f64::from(height));
  let lettering = Lettering::fit(2048, w * 0.5, w * 0.14);
  let words = [strokes(2048, lettering, (w / 2.0, h / 2.0))];
  png(width, height, theme::STAGE, theme::WORDMARK, &words)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn decode(data: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut reader = png::Decoder::new(std::io::Cursor::new(data))
      .read_info()
      .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    (info.width, info.height, pixels)
  }

  #[test]
  fn icon_is_opaque_and_has_digits_inside_a_margin() {
    let (width, height, pixels) = decode(&icon(180).unwrap());
    assert_eq!((width, height, pixels.len()), (180, 180, 180 * 180 * 3));
    let (back, ink) = (channels(theme::STAGE), channels(theme::WORDMARK_ACTIVE));
    let is_back = |at: usize| pixels[at * 3..at * 3 + 3] == back;
    assert!(pixels.chunks(3).any(|pixel| pixel == ink));
    let margin = 12;
    assert!(
      (0..180 * 180)
        .filter(|at| [at % 180, at / 180]
          .iter()
          .any(|&p| p < margin || p >= 180 - margin))
        .all(is_back)
    );
  }

  #[test]
  fn splash_fills_an_iphone_14_plus() {
    let (width, height, pixels) = decode(&splash(1284, 2778).unwrap());
    assert_eq!((width, height), (1284, 2778));
    let ink = channels(theme::WORDMARK);
    assert!(pixels.chunks(3).any(|pixel| pixel == ink));
  }
}
