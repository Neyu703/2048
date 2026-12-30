import type { Game } from '../src/engine/game.ts'
import { word } from '../src/engine/random.ts'
import type { Session } from '../src/engine/session.ts'

/** A board from exponents, 0 for an empty cell. */
export const board = (cells: readonly number[], change: Partial<Game> = {}): Game => ({
  side: Math.sqrt(cells.length),
  cells: Uint8Array.from(cells),
  ids: Uint32Array.from(cells, (cell, at) => (cell > 0 ? at + 1 : 0)),
  seed: 1,
  moves: 0,
  score: 0,
  random: word(1),
  nextId: cells.length + 1,
  won: false,
  keepGoing: false,
  assisted: false,
  ...change,
})

export const session = (cells: readonly number[], change: Partial<Game> = {}): Session => ({
  game: board(cells, change),
  previous: undefined,
  best: {},
  figures: false,
})

export const PAIR = [1, 0, 0, 1, ...Array<number>(12).fill(0)]
export const STUCK = [1, 2, 1, 2, 2, 1, 2, 1, 1, 2, 1, 2, 2, 1, 2, 1]
export const NEARLY = [10, 10, ...Array<number>(14).fill(0)]
