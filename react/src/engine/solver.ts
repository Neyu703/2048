/**
 * Finds the best move. The classic board gets an expectimax search over packed rows; other sizes
 * use the same judgement of a line with a shallower search over plain cells. All judgements are
 * whole numbers, and every step mirrors `rust/src/solver.rs`, so both choose the same moves.
 *
 * The weights come from Robert Xiao's 2048 AI (MIT, github.com/nneonneo/2048-ai).
 */
import { DIRECTIONS, MAX_EXPONENT, SIDE, type Direction, type Game } from './game.ts'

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
/** Slots of an empty table of positions already rated; always a power of two. */
const SLOTS = 1 << 14
/** Cells tried for the next tile on boards that are not 4 by 4. */
const SAMPLES = 6
const BANDS = 8
/** Lines in each band. */
const BAND = 25
/** Boards up to this side are judged as a whole, larger ones by a few bands of their lines. */
const WHOLE_SIDE = BANDS * BAND

type Board = Pick<Game, 'side' | 'cells'>
export type Solver = (game: Board) => Direction | undefined

/** What a cell adds to the judgement, rounded because the last bits of a root may differ. */
const WORTH = Int32Array.from({ length: 32 }, (_, e) =>
  e === 0 ? EMPTY : -SUM * Math.floor(e * e * e * Math.sqrt(e) + 0.5),
)
/** The height of a cell, whose ups and downs along a line count as disorder. */
const HEIGHT = Int32Array.from({ length: 32 }, (_, e) => e * e * e * e)

/** Cells of a part of a board, row by row; the array may be longer. */
type Part = { width: number; count: number; cells: Uint8Array }

const createPart = (count = 0): Part => ({ width: 1, count, cells: new Uint8Array(count) })

const resize = (part: Part, width: number, count: number): void => {
  if (part.cells.length < count) part.cells = new Uint8Array(count)
  part.width = width
  part.count = count
}

/** Copies `height` rows of `width` cells, the first of which is cell `first`. */
const load = (part: Part, board: Board, first: number, width: number, height: number): void => {
  resize(part, width, width * height)
  for (let row = 0; row < height; row++) {
    const from = first + row * board.side
    part.cells.set(board.cells.subarray(from, from + width), row * width)
  }
}

/** All ups less all downs is last less first, which leaves the smaller of the two. */
const verdict = (first: number, last: number, steps: number, merges: number): number =>
  ALIVE + MERGES * merges - (MONOTONY * (steps - Math.abs(last - first))) / 2

/** What is known about each column so far, because jumping from row to row would be slow. */
const createJudge = () => {
  let before = new Int32Array(0)
  let steps = new Int32Array(0)
  let merges = new Int32Array(0)
  let lastTile = new Uint8Array(0)
  let paired = new Uint8Array(0)

  /** How promising all rows and columns are: room, possible merges, and values in order. */
  return ({ width, count, cells }: Part): number => {
    if (before.length < width) {
      before = new Int32Array(width)
      steps = new Int32Array(width)
      merges = new Int32Array(width)
      lastTile = new Uint8Array(width)
      paired = new Uint8Array(width)
    }
    for (let x = 0; x < width; x++) before[x] = HEIGHT[cells[x]!]!
    steps.fill(0)
    merges.fill(0)
    lastTile.fill(0)
    paired.fill(0)
    let total = 0
    for (let row = 0; row < count; row += width) {
      const first = HEIGHT[cells[row]!]!
      let rowBefore = first
      let rowSteps = 0
      let rowMerges = 0
      let rowTile = 0
      /** The last tile has already counted as one of an equal pair. */
      let rowPaired = 0
      let worth = 0
      for (let x = 0; x < width; x++) {
        const exponent = cells[row + x]!
        const height = HEIGHT[exponent]!
        worth += WORTH[exponent]!
        rowSteps += Math.abs(height - rowBefore)
        rowBefore = height
        steps[x] = steps[x]! + Math.abs(height - before[x]!)
        before[x] = height
        if (exponent === 0) continue
        if (exponent === rowTile) {
          rowMerges += 2 - rowPaired
          rowPaired = 1
        } else {
          rowTile = exponent
          rowPaired = 0
        }
        if (exponent === lastTile[x]) {
          merges[x] = merges[x]! + 2 - paired[x]!
          paired[x] = 1
        } else {
          lastTile[x] = exponent
          paired[x] = 0
        }
      }
      total += verdict(first, rowBefore, rowSteps, rowMerges) + 2 * worth
    }
    for (let x = 0; x < width; x++) {
      total += verdict(HEIGHT[cells[x]!]!, before[x]!, steps[x]!, merges[x]!)
    }
    return total
  }
}

/** Slides rows forwards or backwards; false if nothing moves. */
const slideRows = ({ width, count, cells }: Part, out: Uint8Array, step: 1 | -1): boolean => {
  let moved = false
  for (let row = 0; row < count; row += width) {
    const start = step === 1 ? row : row + width - 1
    const end = start + step * width
    let place = start
    /** The tile the next one could merge with. */
    let open = 0
    for (let at = start; at !== end; at += step) {
      const cell = cells[at]!
      if (cell === 0) continue
      if (cell === open && cell < MAX_EXPONENT) {
        out[place - step] = cell + 1
        open = 0
        moved = true
      } else {
        out[place] = cell
        if (place !== at) moved = true
        place += step
        open = cell
      }
    }
  }
  return moved
}

/** The same for columns. Row by row as well, which fills all columns at once. */
const createColumnSlide = () => {
  let places = new Int32Array(0)
  let opens = new Uint8Array(0)

  return ({ width, count, cells }: Part, out: Uint8Array, direction: 'up' | 'down'): boolean => {
    if (places.length < width) {
      places = new Int32Array(width)
      opens = new Uint8Array(width)
    }
    const step = direction === 'up' ? width : -width
    const start = direction === 'up' ? 0 : count - width
    for (let x = 0; x < width; x++) places[x] = start + x
    opens.fill(0)
    let moved = false
    for (let row = start, left = count; left > 0; row += step, left -= width) {
      for (let x = 0; x < width; x++) {
        const cell = cells[row + x]!
        if (cell === 0) continue
        const place = places[x]!
        if (cell === opens[x] && cell < MAX_EXPONENT) {
          out[place - step] = cell + 1
          opens[x] = 0
          moved = true
        } else {
          out[place] = cell
          if (place !== row + x) moved = true
          places[x] = place + step
          opens[x] = cell
        }
      }
    }
    return moved
  }
}

const depthFor = (side: number): number => {
  if (side <= 3) return 3
  if (side <= 8) return 2
  return side <= 20 ? 1 : 0
}

const createPlainSolver = (): Solver => {
  const judge = createJudge()
  const slideColumns = createColumnSlide()
  /** The board to move on, then one for every slide that is tried after the other. */
  const parts = Array.from({ length: 5 }, () => createPart())

  /** Fills `out` with the cells after a move; false if nothing moves. */
  const slideInto = (part: Part, out: Part, direction: Direction): boolean => {
    resize(out, part.width, part.count)
    out.cells.fill(0)
    if (direction === 'up' || direction === 'down') return slideColumns(part, out.cells, direction)
    return slideRows(part, out.cells, direction === 'left' ? 1 : -1)
  }

  /** Average outcome over a few evenly spread cells that stand for all empty ones. */
  const sampled = (level: number, depth: number): number => {
    const part = parts[level]!
    if (depth === 0) return judge(part)
    const { cells, count } = part
    let empty = 0
    for (let at = 0; at < count; at++) if (cells[at] === 0) empty++
    const step = Math.ceil(empty / SAMPLES)
    let total = 0
    for (let at = 0, hole = 0; at < count; at++) {
      if (cells[at] !== 0 || hole++ % step !== 0) continue
      cells[at] = 1
      total += bestReply(level, depth - 1)
      cells[at] = 0
    }
    return total / Math.ceil(empty / step)
  }

  const bestReply = (level: number, depth: number): number => {
    let best = 0
    for (const direction of DIRECTIONS) {
      if (slideInto(parts[level]!, parts[level + 1]!, direction)) {
        best = Math.max(best, sampled(level + 1, depth))
      }
    }
    return best
  }

  const solveWhole: Solver = (board) => {
    const { side } = board
    load(parts[0]!, board, 0, side, side)
    let choice: Direction | undefined
    let best = 0
    for (const direction of DIRECTIONS) {
      if (!slideInto(parts[0]!, parts[1]!, direction)) continue
      const rating = sampled(1, depthFor(side))
      if (choice === undefined || rating > best) {
        choice = direction
        best = rating
      }
    }
    return choice
  }

  /**
   * The move that improves a few bands of lines most: on a large board they stand for all others.
   * `undefined` if nothing moves in any of them.
   */
  const solveByBands: Solver = (board) => {
    const { side } = board
    const [band, next] = [parts[0]!, parts[1]!]
    let choice: Direction | undefined
    let best = 0
    for (const directions of [DIRECTIONS.slice(0, 2), DIRECTIONS.slice(2)]) {
      const gains: (number | undefined)[] = [undefined, undefined]
      for (let index = 0; index < BANDS; index++) {
        const start = Math.floor((index * (side - BAND)) / (BANDS - 1))
        if (directions[0] === 'up') load(band, board, start, BAND, side)
        else load(band, board, start * side, side, BAND)
        const before = judge(band)
        directions.forEach((direction, at) => {
          if (slideInto(band, next, direction)) gains[at] = (gains[at] ?? 0) + judge(next) - before
        })
      }
      directions.forEach((direction, at) => {
        const gain = gains[at]
        if (gain === undefined || (choice !== undefined && gain <= best)) return
        choice = direction
        best = gain
      })
    }
    return choice
  }

  return (board) => (board.side > WHOLE_SIDE ? solveByBands(board) : undefined) ?? solveWhole(board)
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

/** What the search already knows: a hash table with open addressing. */
type Seen = Readonly<{
  mask: number
  los: Int32Array
  his: Int32Array
  values: Float64Array
  depths: Uint8Array
  /** Which search an entry belongs to; older ones count as empty slots. */
  searches: Uint32Array
}>

const createSeen = (size: number): Seen => ({
  mask: size - 1,
  los: new Int32Array(size),
  his: new Int32Array(size),
  values: new Float64Array(size),
  depths: new Uint8Array(size),
  searches: new Uint32Array(size),
})

/** The lowest bit of every packed cell. */
const ONES = 0x11111111

/**
 * A board is two 32-bit halves of two rows each, first row lowest. Functions that make a board
 * leave its halves in `outLo` and `outHi`, because millions of small objects would be slow.
 */
const createPackedSolver = (): Solver => {
  const judge = createJudge()
  const left = new Uint16Array(ROWS)
  const right = new Uint16Array(ROWS)
  const scores = new Int32Array(ROWS)
  const line = createPart(4)
  line.width = 4
  for (let row = 0; row < ROWS; row++) {
    left[row] = slideRow(row)
    let worth = 0
    for (let at = 0; at < 4; at++) {
      const cell = (row >> (4 * at)) & 15
      line.cells[at] = cell
      worth += WORTH[cell]!
    }
    // Without the four columns of one cell and what the cells are worth in them.
    scores[row] = judge(line) - 4 * ALIVE - worth
  }
  for (let row = 0; row < ROWS; row++) right[row] = mirror(left[mirror(row)]!)

  let seen = createSeen(SLOTS)
  let used = 0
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

  /** The slot that holds this board, or the free one where it belongs. */
  const slotOf = ({ mask, los, his, searches }: Seen, lo: number, hi: number): number => {
    let hash = Math.imul(lo ^ Math.imul(hi, 0x9e3779b1), 0x85ebca77)
    hash ^= hash >>> 15
    let slot = hash & mask
    while (searches[slot] === search && (los[slot] !== lo || his[slot] !== hi)) {
      slot = (slot + 1) & mask
    }
    return slot
  }

  const put = (lo: number, hi: number, depth: number, value: number): void => {
    const slot = slotOf(seen, lo, hi)
    if (seen.searches[slot] !== search) used++
    seen.los[slot] = lo
    seen.his[slot] = hi
    seen.depths[slot] = depth
    seen.values[slot] = value
    seen.searches[slot] = search
  }

  /** Doubles the table once half of it is in use. */
  const remember = (lo: number, hi: number, depth: number, value: number): void => {
    if (used * 2 >= seen.values.length) {
      const old = seen
      seen = createSeen(old.values.length * 2)
      used = 0
      old.searches.forEach((round, slot) => {
        if (round === search) {
          put(old.los[slot]!, old.his[slot]!, old.depths[slot]!, old.values[slot]!)
        }
      })
    }
    put(lo, hi, depth, value)
  }

  const countEmpty = (lo: number, hi: number): number => {
    const any = (half: number): number => (half | (half >>> 1) | (half >>> 2) | (half >>> 3)) & ONES
    // At most two marks per four bits, whose sum ends up in the highest byte.
    const pairs = any(lo) + any(hi)
    return 16 - (Math.imul((pairs & 0x0f0f0f0f) + ((pairs >>> 4) & 0x0f0f0f0f), 0x01010101) >>> 24)
  }

  /** Judgement of the four rows in two halves. */
  const rate = (lo: number, hi: number): number =>
    scores[lo & 0xffff]! + scores[lo >>> 16]! + scores[hi & 0xffff]! + scores[hi >>> 16]!

  /** Best judgement after a 2 in each cell, then the same for a 4; 0 if nothing moves. */
  const best = new Int32Array(32)
  const slid = new Int32Array(4)

  /** Spreads a row over the lower or, from its upper half, the upper two rows that cross it. */
  const spread = (row: number): number => (row & 15) | ((row & 0xf0) << 12)

  /**
   * Slides the rows of a board one way after one more tile in any cell. Such a tile changes only
   * its own row, so the others are worked out once for all of them. Going one cell further along a
   * row or to the next row adds `step` or `line` to the index into `best`.
   */
  const reply = (table: Uint16Array, lo: number, hi: number, step: number, line: number): void => {
    let total = 0
    let moving = 0
    let acrossLo = 0
    let acrossHi = 0
    for (let y = 0; y < 4; y++) {
      const row = ((y < 2 ? lo : hi) >>> (16 * (y & 1))) & 0xffff
      const after = table[row]!
      slid[y] = after
      total += scores[after]!
      if (after !== row) moving++
      acrossLo |= spread(after) << (4 * y)
      acrossHi |= spread(after >> 8) << (4 * y)
    }
    for (let y = 0; y < 4; y++) {
      const row = ((y < 2 ? lo : hi) >>> (16 * (y & 1))) & 0xffff
      const before = slid[y]!
      const others = total - scores[before]!
      const moves = moving > (before === row ? 0 : 1)
      for (let x = 0; x < 4; x++) {
        if (((row >> (4 * x)) & 15) !== 0) continue
        for (let exponent = 1; exponent <= 2; exponent++) {
          const tried = row | (exponent << (4 * x))
          const after = table[tried]!
          if (after === tried && !moves) continue
          const changed = after ^ before
          const upper = acrossLo ^ (spread(changed) << (4 * y))
          const lower = acrossHi ^ (spread(changed >> 8) << (4 * y))
          const rating = others + scores[after]! + rate(upper, lower)
          const at = 16 * (exponent - 1) + y * line + x * step
          if (rating > best[at]!) best[at] = rating
        }
      }
    }
  }

  /** What `afterMove` finds for the last tile of the search, where nearly all the time goes. */
  const lastLevel = (lo: number, hi: number, empty: number): number => {
    const columnsLo = column(lo, hi, 0) | (column(lo, hi, 4) << 16)
    const columnsHi = column(lo, hi, 8) | (column(lo, hi, 12) << 16)
    best.fill(0)
    reply(left, lo, hi, 1, 4)
    reply(right, lo, hi, 1, 4)
    reply(left, columnsLo, columnsHi, 4, 1)
    reply(right, columnsLo, columnsHi, 4, 1)
    let twos = 0
    let fours = 0
    for (let at = 0; at < 16; at++) {
      twos += best[at]!
      fours += best[16 + at]!
    }
    // Whole numbers until here, so the order of the cells cannot matter.
    return (9 * twos + fours) / (10 * empty)
  }

  const oneTileMore = (lo: number, hi: number, depth: number, each: number): number => {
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
    return total
  }

  /** Average outcome over every tile that may appear on the board. */
  const afterMove = (lo: number, hi: number, depth: number, chance: number): number => {
    nodes++
    if (chance < UNLIKELY) {
      const columnsLo = column(lo, hi, 0) | (column(lo, hi, 4) << 16)
      const columnsHi = column(lo, hi, 8) | (column(lo, hi, 12) << 16)
      return rate(lo, hi) + rate(columnsLo, columnsHi)
    }
    const known = slotOf(seen, lo, hi)
    if (seen.searches[known] === search && seen.depths[known]! >= depth) return seen.values[known]!
    const empty = countEmpty(lo, hi)
    let value: number
    if (depth === 1) {
      // About as many positions as the four replies to either tile lead to.
      nodes += 6 * empty
      value = lastLevel(lo, hi, empty)
    } else {
      value = oneTileMore(lo, hi, depth, chance / empty) / empty
    }
    remember(lo, hi, depth, value)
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
      used = 0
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
  const plain = createPlainSolver()
  return (game) => {
    if (game.side !== SIDE || game.cells.some((cell) => cell > PACKED_MAX)) {
      return plain(game)
    }
    packed ??= createPackedSolver()
    return packed(game)
  }
}
