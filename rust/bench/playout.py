"""The rules from src/game.rs and the random games from src/playout.rs, in plain Python.

Usage: python playout.py SEED MOVES. Prints the checksum and the seconds it took.
"""

import sys
from time import perf_counter

SIDE = 4
CELLS = SIDE * SIDE
WIN_VALUE = 2048
MAX_VALUE = 1 << 30
MAX_SEED = 999_999_999
MASK = (1 << 64) - 1

type Tile = tuple[int, int]
type Cells = list[Tile | None]

# Cell indices of each line, counted from the edge the move pushes towards.
LINES: list[list[list[int]]] = [
  [[pos * SIDE + line for pos in range(SIDE)] for line in range(SIDE)],
  [[(SIDE - 1 - pos) * SIDE + line for pos in range(SIDE)] for line in range(SIDE)],
  [[line * SIDE + pos for pos in range(SIDE)] for line in range(SIDE)],
  [[line * SIDE + (SIDE - 1 - pos) for pos in range(SIDE)] for line in range(SIDE)],
]


def mix(seed: int) -> int:
  z = (seed + 0x9E3779B97F4A7C15) & MASK
  z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & MASK
  z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & MASK
  return z ^ (z >> 31)


class Game:
  __slots__ = ("cells", "next_id", "rng", "score", "won")

  def __init__(self, seed: int) -> None:
    self.cells: Cells = [None] * CELLS
    self.score = 0
    self.rng = seed
    self.next_id = 1
    self.won = False
    self.spawn()
    self.spawn()

  def spawn(self) -> None:
    free = [i for i, cell in enumerate(self.cells) if cell is None]
    if not free:
      return
    self.rng = mix(self.rng)
    at = free[self.rng % len(free)]
    self.rng = mix(self.rng)
    self.cells[at] = (self.next_id, 4 if self.rng % 10 == 0 else 2)
    self.next_id += 1

  def slide(self, direction: int) -> list[tuple[Tile, int]] | None:
    before = self.cells
    cells: Cells = [None] * CELLS
    ghosts: list[tuple[Tile, int]] = []
    for line in LINES[direction]:
      tiles = [tile for at in line if (tile := before[at]) is not None]
      i = place = 0
      while i < len(tiles):
        tile = tiles[i]
        to = line[place]
        place += 1
        i += 1
        if i == len(tiles) or tiles[i][1] != tile[1] or tile[1] >= MAX_VALUE:
          cells[to] = tile
          continue
        value = tile[1] * 2
        cells[to] = (self.next_id, value)
        self.next_id += 1
        self.score += value
        self.won = self.won or value == WIN_VALUE
        ghosts += [(tile, to), (tiles[i], to)]
        i += 1
    self.cells = cells
    return ghosts if cells != before else None


def playout(seed: int, moves: int) -> int:
  choice = seed
  game = Game(seed)
  checksum = played = 0
  while played < moves:
    choice = mix(choice)
    first = choice % 4
    if any(game.slide((first + turn) % 4) is not None for turn in range(4)):
      game.spawn()
      played += 1
    else:
      checksum = mix(checksum ^ game.score)
      game = Game(choice % MAX_SEED)
  return mix(checksum ^ game.score ^ game.rng)


def main() -> None:
  seed, moves = int(sys.argv[1]), int(sys.argv[2])
  start = perf_counter()
  checksum = playout(seed, moves)
  print(checksum, perf_counter() - start)


if __name__ == "__main__":
  main()
