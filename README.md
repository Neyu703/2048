# 2048 in Rust, Blood and React

The same game three times, to compare how fast three languages play it. Rules, seeds, solver, saves
and screens are the same; only the language differs.

**Play: https://neyu703.github.io/2048/**

| Version | Play | Written with |
|---|---|---|
| [`rust/`](rust) | [2048/rust](https://neyu703.github.io/2048/rust/) | Rust as WebAssembly, on a canvas, without a framework |
| [`blood/`](blood) | [2048/blood](https://neyu703.github.io/2048/blood/) | [Blood](https://github.com/anomalyco/blood) as WebAssembly |
| [`react/`](react) | [2048/react](https://neyu703.github.io/2048/react/) | React, TypeScript, Redux and SCSS |

## Playing

| | Touch | Key |
|---|---|---|
| Move | Swipe | Arrow keys or WASD |
| New game | New | `R` |
| Undo the last move, new game or solver run | Undo | `U` |
| Let the solver play | Auto | `P` |
| Let it play as fast as it can | Auto, then Turbo | `T` |
| Board size and seed | 4 × 4 | `B` |
| Performance figures | Tap the title | `F` |

**Sizes** go from 3 × 3 to 1000 × 1000. Large boards get one new tile per 16 cells and move, so they
fill up like the classic one. Best scores count per size. Tiles too small for a number are plain
colours.

**Seeds:** the same seed, size and moves always give the same game, in every version. Every end
screen names the seed.

**Solver:** on 4 × 4 an expectimax search, which usually reaches 8192; other sizes search less deeply.
Above 200 × 200 it judges eight bands of 25 lines instead of the whole board.
It makes one move per frame and does not wait for the tiles of large boards to finish their slide.
Its games do not count towards the best score, and Undo returns to where it took over.

**Turbo** lets the solver make as many moves as fit into 30 ms before each frame, and shows only the
latest board. The last performance figure is then the number of moves per second. Without it the
display sets the pace: 60 moves per second at 60 Hz.

The **performance figures** are the frame rate now and on average, the 1 % low, the worst frame, the
time needed to draw one frame, and how many moves per second the rules manage on this device, or the
time per move once the solver plays. The display caps the frame rate, so the last two say more about
speed. While the figures are shown the game draws continuously, which costs battery.

On an iPhone, open the [start page](https://neyu703.github.io/2048/) in Safari and choose "Add to
Home Screen". All three versions are then one app that starts full screen and works offline. The
arrow in the top left corner leads back to the choice. A single version can be installed in the same
way. New versions load by themselves. The board and your best scores stay in your browser. The
dialog for size and seed names the running build, and `?log` in the address gives a button that
shares a short diagnostics report.

## Comparing side by side

On a screen at least 1024 pixels wide the start page offers [all three at once](https://neyu703.github.io/2048/compare/):
the same size and seed, and every key goes to all of them.
With Turbo each version gets the same time per frame, so the faster one gets further. These games are
saved apart from the normal ones. The three share one processor core there, so a slow one slows the
others down: compare the time for drawing and for the solver, not the frame rate.

## Comparing without a browser

Each version can let its solver play and print a fingerprint. All three have to print the same one,
which makes their times comparable. The arguments are side, seed and moves:

```sh
cd rust && cargo run --release --example solve -- 4 42 2000
cd blood && blood build blood2048.playout.main --release -o solve && ./solve 4 42 2000
cd react && pnpm solve 4 42 2000
```

## Developing

A change to the game belongs into all three versions. How to build and test one is in its README.
What only surrounds the game, such as the offline cache, is once in [`shared/`](shared). There is
also the list of runs that the solver of every version has to play.

`./build-site.sh` puts the start page and the three built versions into `dist/`, as the deployment does.

A push to `develop` checks and builds all of them at the same time and deploys them together with
`site/`, the start page. If one fails, nothing is deployed. Pages > Source must be "GitHub Actions".

The history before the merge is included. Issues from that time are in
[rust-2048](https://github.com/Neyu703/rust-2048/issues?q=is%3Aissue),
[blood-2048](https://github.com/Neyu703/blood-2048/issues?q=is%3Aissue) and
[react-2048](https://github.com/Neyu703/react-2048/issues?q=is%3Aissue).

## Credits

2048 was created by [Gabriele Cirulli](https://github.com/gabrielecirulli/2048). The weights of the
solver come from [Robert Xiao's 2048 AI](https://github.com/nneonneo/2048-ai) (MIT). Blood is by
Anomaly; its browser host is used under the MIT licence, included in the built site as
`blood/blood-licence.txt`.
