//! `cargo run --release --example versus_python`: the same random games in Rust and in Python.

use std::error::Error;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

use rust_2048::playout::playout;

const SEED: u32 = 2048;
/// Python takes a few seconds for these; Rust gets more, so that both can be timed well.
const PYTHON_MOVES: u32 = 200_000;
const RUST_MOVES: u32 = 10_000_000;
const RUNS: u32 = 3;

/// Checksum and seconds of one Python run.
fn python(program: &str) -> Result<(u64, f64), Box<dyn Error>> {
  let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("bench/playout.py");
  let output = Command::new(program)
    .arg(script)
    .args([SEED.to_string(), PYTHON_MOVES.to_string()])
    .output()?;
  if !output.status.success() {
    return Err(String::from_utf8_lossy(&output.stderr).into());
  }
  let text = String::from_utf8(output.stdout)?;
  let (checksum, seconds) = text.trim().split_once(' ').ok_or("unexpected output")?;
  Ok((checksum.parse()?, seconds.parse()?))
}

fn main() -> Result<(), Box<dyn Error>> {
  let program = if cfg!(windows) { "python" } else { "python3" };
  let expected = playout(SEED, PYTHON_MOVES);
  // The best of several runs is the one least disturbed by other programs.
  let (mut rust, mut slow) = (f64::MAX, f64::MAX);
  for _ in 0..RUNS {
    let start = Instant::now();
    std::hint::black_box(playout(SEED, RUST_MOVES));
    rust = rust.min(start.elapsed().as_secs_f64());
    let (checksum, seconds) = python(program)?;
    if checksum != expected {
      return Err("Rust and Python played different games".into());
    }
    slow = slow.min(seconds);
  }
  let (rust, slow) = (f64::from(RUST_MOVES) / rust, f64::from(PYTHON_MOVES) / slow);
  println!("Rust    {rust:>12.0} moves/s");
  println!("Python  {slow:>12.0} moves/s");
  println!("Rust is {:.0} times as fast", rust / slow);
  Ok(())
}
