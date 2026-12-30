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
  let colours = [
    ("{{STAGE}}", theme::STAGE),
    ("{{TEXT}}", theme::TEXT),
    ("{{TEXT_MUTED}}", theme::TEXT_MUTED),
    ("{{ACCENT}}", theme::ACCENT),
    ("{{LIGHT_INK}}", theme::LIGHT_INK),
  ];
  let page = colours
    .iter()
    .fold(
      include_str!("../../web/index.html").to_owned(),
      |page, (name, colour)| page.replace(name, &theme::css(*colour)),
    )
    .replace("{{BUILD}}", &digest(&wasm)[..8])
    .replace("{{WASM}}", &wasm_name)
    .replace("{{SCRIPT}}", &script_name);

  let mut files = vec![
    ("index.html".to_owned(), page.into_bytes()),
    (script_name, script.into_bytes()),
    (wasm_name, wasm),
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
  let template = include_str!("../../web/sw.js");
  let everything: Vec<u8> = files
    .iter()
    .flat_map(|(_, data)| data)
    .chain(template.as_bytes())
    .copied()
    .collect();
  let worker = template
    .replace("{{BUILD}}", &digest(&everything))
    .replace("{{FILES}}", &format!("[{}]", names.join(", ")));
  files.push(("sw.js".to_owned(), worker.into_bytes()));
  let log = include_bytes!("../../web/log.js").to_vec();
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

fn manifest() -> String {
  let stage = theme::css(theme::STAGE);
  let icon = |size: u32| {
    format!(r#"{{ "src": "icon-{size}.png", "sizes": "{size}x{size}", "type": "image/png" }}"#)
  };
  format!(
    r#"{{
  "id": "./",
  "name": "2048 in Rust",
  "short_name": "2048 Rust",
  "description": "The 2048 sliding puzzle, written in Rust.",
  "start_url": "./",
  "scope": "./",
  "display": "standalone",
  "background_color": "{stage}",
  "theme_color": "{stage}",
  "icons": [
    {},
    {}
  ]
}}
"#,
    icon(192),
    icon(512),
  )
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
