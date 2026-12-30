//! `cargo xtask build` writes the finished site to `dist/`, with nothing but Cargo installed.

mod image;

use std::error::Error;
use std::path::Path;
use std::process::{Command, ExitCode};
use std::{env, fs};

use rust_2048::theme;
use wasm_bindgen_cli_support::Bindgen;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

const DIST: &str = "dist";
const TARGET: &str = "wasm32-unknown-unknown";

fn main() -> ExitCode {
  let outcome = match env::args().nth(1).as_deref() {
    Some("build") => build(),
    _ => Err("usage: cargo xtask build".into()),
  };
  match outcome {
    Ok(()) => ExitCode::SUCCESS,
    Err(error) => {
      eprintln!("{error}");
      ExitCode::FAILURE
    }
  }
}

/// FNV-1a. File names only have to change with the content.
fn digest(data: &[u8]) -> String {
  let hash = data.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| {
    (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
  });
  format!("{hash:016x}")
}

fn build() -> Result {
  let root = Path::new(env!("CARGO_MANIFEST_DIR"))
    .parent()
    .ok_or("the workspace folder is missing")?;
  let target = root.join("target");
  let status = Command::new(env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
    .current_dir(root)
    .args(["build", "--release", "--package", "rust-2048", "--lib"])
    .args(["--target", TARGET, "--target-dir"])
    .arg(&target)
    .status()?;
  if !status.success() {
    return Err("the Wasm build failed".into());
  }

  let mut bindings = Bindgen::new()
    .input_path(target.join(TARGET).join("release/rust_2048.wasm"))
    .web(true)?
    .typescript(false)
    .remove_name_section(true)
    .remove_producers_section(true)
    .generate_output()?;
  let wasm = bindings.wasm_mut().emit_wasm();
  let script = bindings.js().to_owned();

  let wasm_name = format!("game-{}.wasm", digest(&wasm));
  let script_name = format!("game-{}.js", digest(script.as_bytes()));
  let build = digest(&wasm)[..8].to_owned();
  let page = fill(include_str!("../../web/index.html"))
    .replace("__BUILD__", &build)
    .replace("__WASM__", &wasm_name)
    .replace("__SCRIPT__", &script_name);
  let update = include_bytes!("../../../shared/update.js").to_vec();

  let mut files = vec![
    ("index.html".to_owned(), page.into_bytes()),
    (script_name, script.into_bytes()),
    (wasm_name, wasm),
    ("update.js".to_owned(), update),
    ("manifest.webmanifest".to_owned(), manifest().into_bytes()),
  ];
  for size in [180, 192, 512] {
    files.push((format!("icon-{size}.png"), image::icon(size)?));
  }

  // The worker keeps the set above. Diagnostics are not worth it, and the splash screen is only for iOS, which stores it itself.
  let names: Vec<String> = files
    .iter()
    .map(|(name, _)| if name == "index.html" { "./" } else { name })
    .map(|name| format!("'{name}'"))
    .collect();
  let template = include_str!("../../../shared/sw.js");
  let everything: Vec<u8> = files
    .iter()
    .flat_map(|(_, data)| data)
    .chain(template.as_bytes())
    .copied()
    .collect();
  let worker = template
    .replace("__NAME__", "rust-2048")
    .replace("__BUILD__", &digest(&everything))
    .replace("__FILES__", &format!("[{}]", names.join(", ")));
  files.push(("sw.js".to_owned(), worker.into_bytes()));
  let log = include_bytes!("../../../shared/log.js").to_vec();
  files.push(("log.js".to_owned(), log));
  files.push((
    "splash-1284x2778.png".to_owned(),
    image::splash(1284, 2778)?,
  ));

  let dist = root.join(DIST);
  if dist.exists() {
    fs::remove_dir_all(&dist)?;
  }
  fs::create_dir(&dist)?;
  for (name, data) in &files {
    fs::write(dist.join(name), data)?;
    println!("{:>7.1} KB  {name}", data.len() as f64 / 1000.0);
  }
  Ok(())
}

/// Fills in what the pages of all versions share, and the colours of this one.
fn fill(page: &str) -> String {
  let colours = [
    ("__STAGE__", theme::STAGE),
    ("__TEXT__", theme::TEXT),
    ("__TEXT_MUTED__", theme::TEXT_MUTED),
    ("__ACCENT__", theme::ACCENT),
    ("__LIGHT_INK__", theme::LIGHT_INK),
  ];
  let page = page
    .replace("__BACK__", include_str!("../../../shared/back.html").trim())
    .replace("__START__", "../");
  colours.iter().fold(page, |page, (name, colour)| {
    page.replace(name, &theme::css(*colour))
  })
}

fn manifest() -> String {
  fill(include_str!("../../../shared/manifest.webmanifest")).replace("__LANGUAGE__", "Rust")
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn digest_follows_the_content() {
    assert_eq!(digest(b""), "cbf29ce484222325");
    assert_eq!(digest(b"a"), "af63dc4c8601ec8c");
  }

  #[test]
  fn manifest_makes_the_page_installable() {
    let manifest = manifest();
    for part in [
      "\"standalone\"",
      "\"#14110f\"",
      "icon-192.png",
      "icon-512.png",
    ] {
      assert!(manifest.contains(part), "{part}");
    }
  }
}
