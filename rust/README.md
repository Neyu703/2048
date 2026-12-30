# 2048 in Rust

Compiled to WebAssembly, without any framework. What the game can do is in the
[main README](../README.md).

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
