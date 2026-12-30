use rust_2048::glyphs::Lettering;
use rust_2048::layout::{Layout, Rect};
use rust_2048::theme::{self, Rgb};

fn luminance(colour: Rgb) -> f64 {
  let channel = |shift: u32| {
    let value = f64::from(colour >> shift & 255) / 255.0;
    if value <= 0.04045 {
      value / 12.92
    } else {
      ((value + 0.055) / 1.055).powf(2.4)
    }
  };
  0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
}

fn contrast(a: Rgb, b: Rgb) -> f64 {
  let (a, b) = (luminance(a), luminance(b));
  (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn text_is_readable() {
  let pairs = [
    (theme::TEXT, theme::PANEL),
    (theme::TEXT_MUTED, theme::PANEL),
    (theme::TEXT_MUTED, theme::STAGE),
    (theme::DISABLED_INK, theme::STAGE),
    (theme::LIGHT_INK, theme::PANEL_HOVER),
    (theme::LIGHT_INK, theme::PANEL_PRESSED),
    (theme::LIGHT_INK, theme::ACCENT),
    (theme::LIGHT_INK, theme::ACCENT_HOVER),
    (theme::LIGHT_INK, theme::ACCENT_PRESSED),
    (theme::WORDMARK, theme::STAGE),
  ];
  for (ink, fill) in pairs {
    assert!(
      contrast(ink, fill) >= 4.5,
      "{} on {}",
      theme::css(ink),
      theme::css(fill)
    );
  }
}

#[test]
fn every_tile_stands_out() {
  let mut looks = Vec::new();
  for exponent in 1..=20 {
    let value = 1 << exponent;
    let look = theme::tile_colours(value);
    assert!(contrast(look.ink, look.fill) >= 4.5, "digits of {value}");
    assert!(contrast(look.rim, theme::PANEL) >= 2.5, "edge of {value}");
    assert!(!looks.contains(&look), "{value} looks like a smaller tile");
    looks.push(look);
  }
}

#[test]
fn lettering_fits_and_is_centred() {
  for number in [0, 1, 7, 16, 128, 2048, 1_073_741_824, u64::MAX] {
    let lettering = Lettering::fit(number, 60.0, 30.0);
    assert!(
      lettering.width(number) <= 60.0 + lettering.stroke + 1e-9,
      "{number}"
    );
    assert!(
      lettering.height() <= 30.0 + lettering.stroke + 1e-9,
      "{number}"
    );
    let points: Vec<_> = lettering.lines(number, (100.0, 50.0)).concat();
    let bounds = |axis: fn(&(f64, f64)) -> f64| {
      let low = points.iter().map(axis).fold(f64::MAX, f64::min);
      let high = points.iter().map(axis).fold(f64::MIN, f64::max);
      (low + high) / 2.0
    };
    assert!((bounds(|p| p.0) - 100.0).abs() < 1e-6, "{number}");
    assert!((bounds(|p| p.1) - 50.0).abs() < 1e-6, "{number}");
  }
}

fn boxes(layout: &Layout) -> Vec<Rect> {
  let mut boxes = vec![layout.title, layout.board];
  boxes.extend(layout.scores);
  boxes.extend(layout.actions);
  boxes.push(layout.note);
  boxes
}

#[test]
fn everything_fits_without_overlap() {
  let sizes = [
    (428.0, 845.0), // iPhone 14 Plus, home screen
    (428.0, 746.0), // the same in Safari
    (832.0, 407.0), // the same on its side
    (320.0, 520.0),
    (360.0, 640.0),
    (568.0, 320.0),
    (768.0, 1024.0),
    (841.0, 701.0),
    (1440.0, 900.0),
    (3440.0, 1440.0),
  ];
  for (width, height) in sizes {
    let layout = Layout::new(width, height, 4);
    let boxes = boxes(&layout);
    for (i, a) in boxes.iter().enumerate() {
      let name = format!("{width}x{height}: {a:?}");
      assert!(a.x >= 0.0 && a.y >= 0.0, "{name}");
      assert!(a.x + a.w <= width && a.y + a.h <= height, "{name}");
      for b in &boxes[i + 1..] {
        let apart = a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
        assert!(apart, "{name} covers {b:?}");
      }
    }
    for target in layout.actions.iter().chain(&layout.choices) {
      assert!(
        target.w >= 44.0 && target.h >= 44.0,
        "{width}x{height}: {target:?}"
      );
    }
    let last = layout.cell(3.0, 3.0);
    let end = layout.board.x + layout.board.w - layout.gap;
    assert!((last.x + last.w - end).abs() < 1e-9);
  }
}

#[test]
fn the_page_is_filled() {
  let layout = Layout::new(428.0, 845.0, 4);
  assert!((layout.board.w - 412.0).abs() < 1e-9);
  let below = 845.0 - layout.note.y - layout.note.h;
  assert!(layout.title.y < 40.0 && below < 40.0, "bands stay empty");
  let desktop = Layout::new(1920.0, 950.0, 4);
  assert!((desktop.board.w - 926.0).abs() < 1e-9);
  assert!(desktop.actions[0].h > 70.0 && desktop.title.w > 280.0);
}

#[test]
fn the_dialog_fits_on_the_board() {
  for (width, height) in [(428.0, 845.0), (320.0, 520.0), (568.0, 320.0)] {
    let Layout { board, setup, .. } = Layout::new(width, height, 4);
    let parts = [
      setup.size,
      setup.smaller,
      setup.larger,
      setup.slider,
      setup.seed_label,
      setup.seed,
      setup.same_seed,
      setup.choices[0],
      setup.choices[1],
    ];
    for part in parts {
      let name = format!("{width}x{height}: {part:?} on {board:?}");
      assert!(
        part.x >= board.x && part.x + part.w <= board.x + board.w,
        "{name}"
      );
      assert!(
        part.y >= board.y && part.y + part.h <= board.y + board.h,
        "{name}"
      );
    }
  }
}

#[test]
fn every_size_fills_the_board() {
  for count in [3, 4, 10, 100] {
    let layout = Layout::new(428.0, 845.0, count);
    let last = layout.cell((count - 1) as f64, 0.0);
    let end = layout.board.x + layout.board.w - layout.gap;
    assert!((last.x + last.w - end).abs() < 1e-6, "{count}");
    assert_eq!(layout.readable(), count <= 20);
  }
}

#[test]
fn colours_become_css() {
  assert_eq!(theme::css(0x00ff0a), "#00ff0a");
}
