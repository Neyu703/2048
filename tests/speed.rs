use rust_2048::meter::Meter;
use rust_2048::playout::playout;

/// Feeds `frames` frames `gap` ms apart, each drawn in 2 ms; returns the time of the last one.
fn run(meter: &mut Meter, from: f64, frames: u32, gap: f64) -> f64 {
  (0..frames).fold(from, |at, _| {
    meter.frame(at + gap, 2.0);
    at + gap
  })
}

fn figures(meter: &Meter) -> Vec<&str> {
  meter
    .readout()
    .iter()
    .map(|(_, value)| value.as_str())
    .collect()
}

#[test]
fn shows_nothing_before_there_is_enough_data() {
  let mut meter = Meter::new(None);
  run(&mut meter, 0.0, 10, 100.0);
  assert_eq!(figures(&meter), ["–"; 6]);
}

#[test]
fn a_steady_rate_reads_the_same_everywhere() {
  let mut meter = Meter::new(Some(3_400_000.0));
  run(&mut meter, 0.0, 200, 20.0);
  assert_eq!(
    figures(&meter),
    ["50", "50", "50", "20 ms", "2.0 ms", "3.4M"]
  );
}

#[test]
fn slow_frames_show_in_low_and_worst() {
  let mut meter = Meter::new(None);
  let end = run(&mut meter, 0.0, 99, 10.0);
  run(&mut meter, end, 2, 300.0);
  // 98 gaps of 10 ms and 2 of 300 ms.
  assert_eq!(figures(&meter)[..4], ["3", "63", "3", "300 ms"]);
}

#[test]
fn the_window_forgets_old_frames_and_ignores_pauses() {
  let mut meter = Meter::new(None);
  let end = run(&mut meter, 0.0, 100, 50.0);
  run(&mut meter, end + 5000.0, 700, 10.0);
  assert_eq!(figures(&meter)[..4], ["100", "100", "100", "10 ms"]);
}

#[test]
fn a_reset_keeps_only_the_engine() {
  let mut meter = Meter::new(Some(12_345.0));
  run(&mut meter, 0.0, 100, 20.0);
  meter.reset();
  assert_eq!(figures(&meter), ["–", "–", "–", "–", "–", "12k"]);
  assert_eq!(figures(&Meter::new(Some(950.0)))[5], "950");
}

/// `python3 bench/playout.py 2048 20000` prints the same number.
#[test]
fn playouts_are_the_ones_python_plays() {
  assert_eq!(playout(2048, 20_000), 17672981034644888799);
}
