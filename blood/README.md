# 2048 in Blood

Written in [Blood](https://github.com/anomalyco/blood) and compiled to WebAssembly. What the game can
do is in the [main README](../README.md).

## What is where

| Path | Content |
|---|---|
| `src/` | Rules, solver, save format, layout, interface and Wasm exports, all in Blood |
| `scripts/build.blood` | Builds the site into `dist/`; fills in the files from `../shared/` |
| `web/` | The page and a small script for what Blood's browser host lacks (arrow keys, storage, clock) |

The browser host itself comes unmodified from Blood's `ui.web` package at build time.

## Build and test

Needs Blood 0.0.26, Clang 16 or newer and `wasm-ld` (Linux x86-64).

```sh
blood pkg fetch
blood check && blood lint && blood test --release
blood run scripts/build.blood
python3 -m http.server -d dist
```
