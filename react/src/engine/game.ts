/** Pure 2048 rules: deterministic from the seed. The board is flat arrays, so it scales to a million cells. */
import { createDice, mix, modulo, word, type Word } from './random.ts'

export const SIDE = 4
export const MIN_SIDE = 3
export const MAX_SIDE = 1000
/** Nine digits, easy to type on another device. */
export const MAX_SEED = 999_999_999
export const WIN_EXPONENT = 11
/** Tiles of this exponent no longer merge. */
export const MAX_EXPONENT = 30

export const DIRECTIONS = ['up', 'down', 'left', 'right'] as const
export type Direction = (typeof DIRECTIONS)[number]
export type Status = 'playing' | 'won' | 'over'

export type Game = Readonly<{
  side: number
  /** Power of two per cell, row by row; 0 is an empty cell. */
  cells: Uint8Array
  /** Identity of the tile in each cell, so the view can animate it. */
  ids: Uint32Array
  /** The same seed, size and moves always give the same game. 0 when unknown. */
  seed: number
  moves: number
  score: number
  random: Word
  nextId: number
  won: boolean
  keepGoing: boolean
  /** The solver has played in this game, so it does not count towards the best score. */
  assisted: boolean
}>

/** A tile consumed by a merge: it slides into cell `to` and then disappears. */
export type Ghost = Readonly<{ id: number; exponent: number; to: number }>

export type Moved = Readonly<{ game: Game; ghosts: readonly Ghost[] }>

/** Index of the first cell of line 0, and the steps to the next line and the next cell. */
export const walk = (
  side: number,
  direction: Direction,
): readonly [start: number, line: number, step: number] => {
  switch (direction) {
    case 'left':
      return [0, side, 1]
    case 'right':
      return [side - 1, side, -1]
    case 'up':
      return [0, 1, side]
    case 'down':
      return [(side - 1) * side, 1, -side]
  }
}

/** A short seed drawn from `chance`. */
export const shortSeed = (chance: Word): number => modulo(mix(chance), 999_999) + 1

/** New tiles per move: one for every 16 cells, so that large boards fill up like the classic one. */
export const spawnsOf = (side: number): number =>
  Math.max(1, Math.floor((side * side) / (SIDE * SIDE)))

export const countEmpty = ({ cells }: Pick<Game, 'cells'>): number => {
  let empty = 0
  for (const cell of cells) if (cell === 0) empty++
  return empty
}

export const largest = ({ cells }: Pick<Game, 'cells'>): number => {
  let highest = 0
  for (const cell of cells) if (cell > highest) highest = cell
  return highest === 0 ? 0 : 2 ** highest
}

/** Free cells of the last spawn; kept, because a new array for a million cells takes a while. */
let free = new Uint32Array(0)

/** `spawn` into a game nobody else has seen yet, so its arrays need no copy. */
const spawnInto = (game: Game): Game => {
  const { cells, ids } = game
  if (free.length <= cells.length) free = new Uint32Array(cells.length + 1)
  let left = 0
  // Every cell is written and only empty ones are kept: skipping the others would be slower.
  for (let at = 0; at < cells.length; at++) {
    free[left] = at
    left += cells[at] === 0 ? 1 : 0
  }
  let { nextId } = game
  const dice = createDice(game.random)
  for (let count = Math.min(spawnsOf(game.side), left); count > 0; count--) {
    const pick = dice.roll(left)
    const at = free[pick]!
    free[pick] = free[--left]!
    cells[at] = dice.roll(10) === 0 ? 2 : 1
    ids[at] = nextId
    nextId = (nextId + 1) >>> 0 || 1
  }
  return { ...game, random: dice.seed(), nextId }
}

/** Puts 2s (90 %) and 4s (10 %) on random empty cells, as many as there is room for. */
export const spawn = (game: Game): Game =>
  spawnInto({ ...game, cells: game.cells.slice(), ids: game.ids.slice() })

export const newGame = (side: number, seed: number, firstId = 1): Game => {
  const empty: Game = {
    side,
    cells: new Uint8Array(side * side),
    ids: new Uint32Array(side * side),
    seed,
    moves: 0,
    score: 0,
    random: word(seed),
    nextId: firstId,
    won: false,
    keepGoing: false,
    assisted: false,
  }
  return spawnInto(spawnInto(empty))
}

/** Slides and adds the tiles that merges consume to `ghosts`, if anyone wants them. */
const slideInto = (game: Game, direction: Direction, ghosts?: Ghost[]): Game | undefined => {
  // Read once: in a reducer `game` is a draft, and every access through it costs.
  const { side, cells: from, ids: fromIds } = game
  const cells = new Uint8Array(from.length)
  const ids = new Uint32Array(cells.length)
  const [start, line, step] = walk(side, direction)
  let { score, won, nextId } = game
  let changed = false
  for (let index = 0; index < side; index++) {
    const first = start + index * line
    let place = first
    /** Exponent of the last placed tile while it may still merge. */
    let open = 0
    for (let pos = 0, at = first; pos < side; pos++, at += step) {
      const exponent = from[at]!
      if (exponent === 0) continue
      const id = fromIds[at]!
      if (exponent === open && exponent < MAX_EXPONENT) {
        const to = place - step
        ghosts?.push({ id: ids[to]!, exponent, to }, { id, exponent, to })
        cells[to] = exponent + 1
        ids[to] = nextId
        nextId = (nextId + 1) >>> 0 || 1
        score += 2 ** (exponent + 1)
        won ||= exponent + 1 === WIN_EXPONENT
        open = 0
        changed = true
        continue
      }
      cells[place] = exponent
      ids[place] = id
      changed ||= place !== at
      place += step
      open = exponent
    }
  }
  return changed ? { ...game, cells, ids, score, won, nextId } : undefined
}

/** Slides and merges without spawning; `undefined` if nothing moved. Each tile merges at most once. */
export const slide = (game: Game, direction: Direction): Moved | undefined => {
  const ghosts: Ghost[] = []
  const slid = slideInto(game, direction, ghosts)
  return slid && { game: slid, ghosts }
}

const play = (game: Game, direction: Direction, ghosts?: Ghost[]): Game | undefined => {
  const slid = slideInto(game, direction, ghosts)
  return slid && { ...spawnInto(slid), moves: game.moves + 1 }
}

/** A whole turn without a record of the merged tiles, for boards nobody watches tile by tile. */
export const advance = (game: Game, direction: Direction): Game | undefined => play(game, direction)

/** A whole turn: slides, then spawns. `undefined` if nothing moved. */
export const turn = (game: Game, direction: Direction): Moved | undefined => {
  const ghosts: Ghost[] = []
  const next = play(game, direction, ghosts)
  return next && { game: next, ghosts }
}

/** Exponent, start and end of every tile when the board slides, three numbers each. */
export const trips = (game: Game, direction: Direction): Uint32Array => {
  const { side, cells } = game
  const found = new Uint32Array(cells.length * 3)
  const [start, line, step] = walk(side, direction)
  let count = 0
  for (let index = 0; index < side; index++) {
    let place = start + index * line - step
    let open = 0
    for (let pos = 0, at = start + index * line; pos < side; pos++, at += step) {
      const exponent = cells[at]!
      if (exponent === 0) continue
      const merges = exponent === open && exponent < MAX_EXPONENT
      if (!merges) place += step
      open = merges ? 0 : exponent
      found[count++] = exponent
      found[count++] = at
      found[count++] = place
    }
  }
  return found.subarray(0, count)
}

export const canMove = ({ side, cells }: Pick<Game, 'side' | 'cells'>): boolean => {
  for (let at = 0; at < cells.length; at++) {
    const cell = cells[at]!
    if (cell === 0) return true
    if (cell === MAX_EXPONENT) continue
    if ((at % side) + 1 < side && cells[at + 1] === cell) return true
    if (cells[at + side] === cell) return true
  }
  return false
}

export const statusOf = (game: Game): Status => {
  if (game.won && !game.keepGoing) return 'won'
  return canMove(game) ? 'playing' : 'over'
}
