/**
 * Finds the best move. The classic board gets an expectimax search over packed rows; other sizes
 * use the same judgement of a line with a shallower search over plain cells. Every step mirrors
 * `src/solver.rs` of rust-2048, so both choose the same moves.
 *
 * The weights come from Robert Xiao's 2048 AI (MIT, github.com/nneonneo/2048-ai).
 */
import { DIRECTIONS, MAX_EXPONENT, SIDE, walk, type Direction, type Game } from './game.ts'

const ALIVE = 200_000
const EMPTY = 270
const MERGES = 700
const MONOTONY = 47
const SUM = 11

/** Positions one search may look at before it settles for the depth it has reached. */
const NODES = 200_000
const MAX_DEPTH = 8
/** Lines of play less likely than this are not followed further. */
const UNLIKELY = 0.0001
/** Largest exponent a packed cell can hold. */
const PACKED_MAX = 15
const ROWS = 1 << 16
/** Slots of the table of positions already rated; a power of two. */
const SEEN = 1 << 19
/** Cells tried for the next tile on boards that are not 4 by 4. */
const SAMPLES = 6

export type Solver = (game: Pick<Game, 'side' | 'cells'>) => Direction | undefined

/** Powers of every exponent, from exactly rounded operations only. */
const SUM_POWER = Float64Array.from({ length: 32 }, (_, e) => e * e * e * Math.sqrt(e))
const MONOTONY_POWER = Float64Array.from({ length: 32 }, (_, e) => e * e * e * e)

/** How promising one row or column is: room, possible merges, and values in order. */
const judgeLine = (
  cells: Uint8Array | readonly number[],
  start: number,
  step: number,
  length: number,
): number => {
  let sum = 0
  let empty = 0
  let merges = 0
  let rising = 0
  let falling = 0
  /** Further tiles equal to the last one seen. */
  let run = 0
  let lastTile = 0
  let before = MONOTONY_POWER[cells[start]!]!
  for (let index = 0, at = start; index < length; index++, at += step) {
    const exponent = cells[at]!
    sum += SUM_POWER[exponent]!
    if (exponent === 0) empty++
    else if (exponent === lastTile) run++
    else {
      if (run > 0) merges += 1 + run
      run = 0
      lastTile = exponent
    }
    const power = MONOTONY_POWER[exponent]!
    if (before > power) falling += before - power
    else rising += power - before
    before = power
  }
  if (run > 0) merges += 1 + run
  return ALIVE + EMPTY * empty + MERGES * merges - MONOTONY * Math.min(rising, falling) - SUM * sum
}

const judgeCells = (side: number, cells: Uint8Array): number => {
  let total = 0
  for (let row = 0; row < side; row++) total += judgeLine(cells, row * side, 1, side)
  for (let column = 0; column < side; column++) total += judgeLine(cells, column, side, side)
  return total
}

/** `undefined` if nothing moves. */
const slideCells = (
  side: number,
  cells: Uint8Array,
  direction: Direction,
): Uint8Array | undefined => {
  const out = new Uint8Array(cells.length)
  const [start, line, step] = walk(side, direction)
  let changed = false
  for (let index = 0; index < side; index++) {
    const first = start + index * line
    let place = first
    let open = 0
    for (let pos = 0, at = first; pos < side; pos++, at += step) {
      const cell = cells[at]!
      if (cell === 0) continue
      if (cell === open && cell < MAX_EXPONENT) {
        out[place - step] = cell + 1
        open = 0
        changed = true
      } else {
        out[place] = cell
        changed ||= place !== at
        place += step
        open = cell
      }
    }
  }
  return changed ? out : undefined
}

/** Average outcome over a few evenly spread cells that stand for all empty ones. */
const sampled = (side: number, cells: Uint8Array, depth: number): number => {
  if (depth === 0) return judgeCells(side, cells)
  const empty: number[] = []
  cells.forEach((cell, at) => {
    if (cell === 0) empty.push(at)
  })
  const step = Math.ceil(empty.length / SAMPLES)
  let total = 0
  let tried = 0
  for (let index = 0; index < empty.length; index += step) {
    const at = empty[index]!
    cells[at] = 1
    let best = 0
    for (const direction of DIRECTIONS) {
      const next = slideCells(side, cells, direction)
      if (next) best = Math.max(best, sampled(side, next, depth - 1))
    }
    total += best
    tried++
    cells[at] = 0
  }
  return total / tried
}

const depthFor = (side: number): number => {
  if (side <= 3) return 3
  if (side <= 8) return 2
  return side <= 20 ? 1 : 0
}

const solveAnySize: Solver = ({ side, cells }) => {
  let choice: Direction | undefined
  let best = 0
  for (const direction of DIRECTIONS) {
    const next = slideCells(side, cells, direction)
    if (!next) continue
    const rating = sampled(side, next, depthFor(side))
    if (choice === undefined || rating > best) {
      choice = direction
      best = rating
    }
  }
  return choice
}

const pack = (a: number, b: number, c: number, d: number): number =>
  a | (b << 4) | (c << 8) | (d << 12)

const slideRow = (row: number): number => {
  const out = [0, 0, 0, 0]
  let place = 0
  let open = 0
  for (let shift = 0; shift < 16; shift += 4) {
    const cell = (row >> shift) & 15
    if (cell === 0) continue
    if (cell === open && cell < PACKED_MAX) {
      out[place - 1] = cell + 1
      open = 0
    } else {
      out[place++] = cell
      open = cell
    }
  }
  return pack(out[0]!, out[1]!, out[2]!, out[3]!)
}

const mirror = (row: number): number =>
  (row >> 12) | ((row >> 4) & 0xf0) | ((row << 4) & 0xf00) | ((row & 15) << 12)

/**
 * A board is two 32-bit halves of two rows each, first row lowest. Functions that make a board
 * leave its halves in `outLo` and `outHi`, because millions of small objects would be slow.
 */
const createPackedSolver = (): Solver => {
  const left = new Uint16Array(ROWS)
  const right = new Uint16Array(ROWS)
  const scores = new Float64Array(ROWS)
  for (let row = 0; row < ROWS; row++) {
    left[row] = slideRow(row)
    scores[row] = judgeLine([row & 15, (row >> 4) & 15, (row >> 8) & 15, row >> 12], 0, 1, 4)
  }
  for (let row = 0; row < ROWS; row++) right[row] = mirror(left[mirror(row)]!)

  const seenLo = new Int32Array(SEEN)
  const seenHi = new Int32Array(SEEN)
  const seenValue = new Float64Array(SEEN)
  const seenDepth = new Uint8Array(SEEN)
  /** Which search an entry belongs to; older ones count as empty slots. */
  const seenSearch = new Uint32Array(SEEN)
  let search = 0
  let nodes = 0
  let outLo = 0
  let outHi = 0

  /** Column `shift / 4` as a packed row. */
  const column = (lo: number, hi: number, shift: number): number =>
    ((lo >>> shift) & 15) |
    (((lo >>> (shift + 16)) & 15) << 4) |
    (((hi >>> shift) & 15) << 8) |
    (((hi >>> (shift + 16)) & 15) << 12)

  const slideBoard = (lo: number, hi: number, direction: Direction): void => {
    const table = direction === 'left' || direction === 'up' ? left : right
    if (direction === 'left' || direction === 'right') {
      outLo = table[lo & 0xffff]! | (table[lo >>> 16]! << 16)
      outHi = table[hi & 0xffff]! | (table[hi >>> 16]! << 16)
      return
    }
    const a = table[column(lo, hi, 0)]!
    const b = table[column(lo, hi, 4)]!
    const c = table[column(lo, hi, 8)]!
    const d = table[column(lo, hi, 12)]!
    const lowRows = a | (b << 16)
    const highRows = c | (d << 16)
    outLo = column(lowRows, highRows, 0) | (column(lowRows, highRows, 4) << 16)
    outHi = column(lowRows, highRows, 8) | (column(lowRows, highRows, 12) << 16)
  }

  const judge = (lo: number, hi: number): number =>
    scores[lo & 0xffff]! +
    scores[lo >>> 16]! +
    scores[hi & 0xffff]! +
    scores[hi >>> 16]! +
    scores[column(lo, hi, 0)]! +
    scores[column(lo, hi, 4)]! +
    scores[column(lo, hi, 8)]! +
    scores[column(lo, hi, 12)]!

  /** The slot that holds this board, or the free one where it belongs. */
  const slotOf = (lo: number, hi: number): number => {
    let hash = Math.imul(lo ^ Math.imul(hi, 0x9e3779b1), 0x85ebca77)
    hash ^= hash >>> 15
    let slot = hash & (SEEN - 1)
    while (seenSearch[slot] === search && (seenLo[slot] !== lo || seenHi[slot] !== hi)) {
      slot = (slot + 1) & (SEEN - 1)
    }
    return slot
  }

  const emptyIn = (half: number): number => {
    let count = 0
    for (let shift = 0; shift < 32; shift += 4) if (((half >>> shift) & 15) === 0) count++
    return count
  }

  /** Average outcome over every tile that may appear on the board. */
  const afterMove = (lo: number, hi: number, depth: number, chance: number): number => {
    nodes++
    if (depth === 0 || chance < UNLIKELY) return judge(lo, hi)
    const known = slotOf(lo, hi)
    if (seenSearch[known] === search && seenDepth[known]! >= depth) return seenValue[known]!
    const empty = emptyIn(lo) + emptyIn(hi)
    const each = chance / empty
    let total = 0
    for (let shift = 0; shift < 32; shift += 4) {
      if (((lo >>> shift) & 15) === 0) {
        total += 0.9 * bestReply(lo | (1 << shift), hi, depth - 1, each * 0.9)
        total += 0.1 * bestReply(lo | (2 << shift), hi, depth - 1, each * 0.1)
      }
    }
    for (let shift = 0; shift < 32; shift += 4) {
      if (((hi >>> shift) & 15) === 0) {
        total += 0.9 * bestReply(lo, hi | (1 << shift), depth - 1, each * 0.9)
        total += 0.1 * bestReply(lo, hi | (2 << shift), depth - 1, each * 0.1)
      }
    }
    const value = total / empty
    // The search below may have taken the slot found above.
    const slot = slotOf(lo, hi)
    seenLo[slot] = lo
    seenHi[slot] = hi
    seenDepth[slot] = depth
    seenValue[slot] = value
    seenSearch[slot] = search
    return value
  }

  /** 0 when the game is lost, which is worse than any living board. */
  const bestReply = (lo: number, hi: number, depth: number, chance: number): number => {
    let best = 0
    for (const direction of DIRECTIONS) {
      slideBoard(lo, hi, direction)
      if (outLo === lo && outHi === hi) continue
      best = Math.max(best, afterMove(outLo, outHi, depth, chance))
    }
    return best
  }

  const half = (cells: Uint8Array, from: number): number =>
    pack(cells[from]!, cells[from + 1]!, cells[from + 2]!, cells[from + 3]!) |
    (pack(cells[from + 4]!, cells[from + 5]!, cells[from + 6]!, cells[from + 7]!) << 16)

  return ({ cells }) => {
    const lo = half(cells, 0)
    const hi = half(cells, 8)
    let choice: Direction | undefined
    nodes = 0
    for (let depth = 1; depth <= MAX_DEPTH; depth++) {
      const before = nodes
      search++
      let best = 0
      choice = undefined
      for (const direction of DIRECTIONS) {
        slideBoard(lo, hi, direction)
        if (outLo === lo && outHi === hi) continue
        const rating = afterMove(outLo, outHi, depth, 1)
        if (choice === undefined || rating > best) {
          choice = direction
          best = rating
        }
      }
      // One level deeper costs about as much again, several times over.
      if ((nodes - before) * 6 > NODES) break
    }
    return choice
  }
}

/** Builds the tables, which takes a moment, on first use. */
export const createSolver = (): Solver => {
  let packed: Solver | undefined
  return (game) => {
    if (game.side !== SIDE || game.cells.some((cell) => cell > PACKED_MAX)) {
      return solveAnySize(game)
    }
    packed ??= createPackedSolver()
    return packed(game)
  }
}
