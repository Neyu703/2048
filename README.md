# rust-2048

2048 written in Rust, compiled to WebAssembly. The sibling of
[blood-2048](https://github.com/Neyu703/blood-2048), without any framework.

**Play: https://neyu703.github.io/rust-2048/**

Swipe, or use the arrow keys or WASD. `R` starts a new game, `U` undoes the last move.
The board and your best score stay in your browser.

Tap the title or press `F` for live figures: frame rate now and on average, the 1 % low, the
worst frame, the time Rust needs to draw one frame, and how many moves per second the rules manage
on this device. The display caps the frame rate, so the last two say more about speed. While the
figures are shown the game draws continuously, which costs battery.

On an iPhone, open the link in Safari and choose "Add to Home Screen". The game then starts
full screen and works offline. New versions load by themselves while the app is in the background
or before the first move.

## What is where

| Path | Content |
|---|---|
| `src/` | Rules, saves, layout, digits, animation and drawing, all testable without a browser |
| `src/web.rs` | The only browser code: canvas, input, storage, accessible buttons, updates |
| `xtask/` | Builds the site into `dist/`, icons and splash screen included |
| `web/index.html`, `web/sw.js` | What browsers do not accept as Wasm: the page and the offline cache |

## Build and test

Needs only [Rust](https://rustup.rs); no Node, no Trunk, no wasm-pack.

```sh
cargo test --workspace
cargo xtask build
python -m http.server -d dist
```

`cargo run --release --example versus_python` plays the same random games in Rust and in plain
Python (3.12 or newer) and compares the speed. A checksum proves that both did the same work.

A push to `develop` deploys to GitHub Pages (Pages > Source must be "GitHub Actions").

## Credits

2048 was created by [Gabriele Cirulli](https://github.com/gabrielecirulli/2048).
