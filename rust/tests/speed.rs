use rust_2048::game::{Dir, Game, Tile};
use rust_2048::meter::Meter;
use rust_2048::playout::{fingerprint, playout, solve};
use rust_2048::solver::Solver;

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
  let mut meter = Meter::new(None, None);
  run(&mut meter, 0.0, 10, 100.0);
  assert_eq!(figures(&meter), ["–"; 6]);
}

#[test]
fn a_steady_rate_reads_the_same_everywhere() {
  let mut meter = Meter::new(Some(3_400_000.0), None);
  run(&mut meter, 0.0, 200, 20.0);
  assert_eq!(
    figures(&meter),
    ["50", "50", "50", "20 ms", "2.0 ms", "3.4M"]
  );
}

#[test]
fn slow_frames_show_in_low_and_worst() {
  let mut meter = Meter::new(None, None);
  let end = run(&mut meter, 0.0, 99, 10.0);
  run(&mut meter, end, 2, 300.0);
  // 98 gaps of 10 ms and 2 of 300 ms.
  assert_eq!(figures(&meter)[..4], ["3", "63", "3", "300 ms"]);
}

#[test]
fn the_window_forgets_old_frames_and_ignores_pauses() {
  let mut meter = Meter::new(None, None);
  let end = run(&mut meter, 0.0, 100, 50.0);
  run(&mut meter, end + 5000.0, 700, 10.0);
  assert_eq!(figures(&meter)[..4], ["100", "100", "100", "10 ms"]);
}

#[test]
fn a_reset_keeps_only_the_engine() {
  let mut meter = Meter::new(Some(12_345.0), None);
  run(&mut meter, 0.0, 100, 20.0);
  meter.reset();
  assert_eq!(figures(&meter), ["–", "–", "–", "–", "–", "12k"]);
  assert_eq!(figures(&Meter::new(Some(950.0), None))[5], "950");
}

/// `python3 bench/playout.py 2048 20000` prints the same number.
#[test]
fn playouts_are_the_ones_python_plays() {
  assert_eq!(playout(2048, 20_000), 17481647875089499570);
}

/// The other implementations of this game have to reach the same positions.
#[test]
fn solver_runs_are_reproducible() {
  let runs = [
    (3, 1, 149, 1944, 16176821250273097948),
    (4, 42, 300, 4544, 2921082491767896242),
    (4, 7, 300, 4568, 4210059506874089007),
    (5, 42, 300, 4548, 13215119800768473746),
    (8, 42, 300, 18364, 1919427911068771540),
    (10, 42, 300, 26056, 8603156264507617554),
    (20, 42, 300, 74568, 16824146558596232787),
    (100, 42, 300, 4515152, 1540854200112873802),
  ];
  for (side, seed, moves, score, print) in runs {
    let game = solve(side, seed, 300);
    let found = (game.moves, game.score, fingerprint(&game));
    assert_eq!(found, (moves, score, print), "{side} from {seed}");
  }
}

#[test]
fn the_solver_reaches_2048() {
  assert!(solve(4, 42, 1200).largest() >= 1024);
}

#[test]
fn the_solver_copes_with_tiles_too_large_to_pack() {
  let mut game = Game::new(4, 1, 1);
  game.cells = vec![None; 16];
  let tile = |id, value| Some(Tile { id, value });
  game.cells[0] = tile(1, 1 << 16);
  game.cells[1] = tile(2, 1 << 16);
  let mut solver = Solver::default();
  assert!(matches!(solver.best(&game), Some(Dir::Left | Dir::Right)));
  // The largest tiles stay apart, and a packed row keeps two of 32768 apart as well.
  for value in [1 << 15, 1 << 30] {
    game.cells = (0..16).map(|id| tile(id, value >> (id % 2))).collect();
    game.cells[1] = tile(1, value);
    solver.best(&game);
  }
  game.cells = (0..16)
    .map(|id| tile(id, 2 << ((id + id / 4) % 2)))
    .collect();
  assert_eq!(solver.best(&game), None);
}
