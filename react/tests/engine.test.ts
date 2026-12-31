// @vitest-environment node
import { readFileSync } from 'node:fs'
import { describe, expect, it, test } from 'vitest'
import { letter } from '../src/engine/digits.ts'
import {
  advance,
  canMove,
  countEmpty,
  DIRECTIONS,
  largest,
  MAX_EXPONENT,
  MAX_SEED,
  newGame,
  shortSeed,
  slide,
  spawn,
  spawnsOf,
  statusOf,
  trips,
  turn,
} from '../src/engine/game.ts'
import { compact, perSecond, createMeter, NO_FIGURES, type Meter } from '../src/engine/meter.ts'
import { fingerprint, playout, solve } from '../src/engine/playout.ts'
import { createDice, fromBigInt, mix, modulo, toBigInt, word } from '../src/engine/random.ts'
import { decode, encode } from '../src/engine/save.ts'
import { assist, bestOf, newSession, play, restart, undo, withBest } from '../src/engine/session.ts'
import { createSolver } from '../src/engine/solver.ts'
import { sideAt, stepOf } from '../src/size.ts'
import { TILES, tileColours } from '../src/theme.ts'
import { buildOf } from '../src/version.ts'
import { board, PAIR, session, STUCK } from './helpers.ts'

const MASK = (1n << 64n) - 1n

test('chance is SplitMix64', () => {
  const reference = (seed: bigint): bigint => {
    let z = (seed + 0x9e3779b97f4a7c15n) & MASK
    z = ((z ^ (z >> 30n)) * 0xbf58476d1ce4e5b9n) & MASK
    z = ((z ^ (z >> 27n)) * 0x94d049bb133111ebn) & MASK
    return z ^ (z >> 31n)
  }
  let value = 42n
  let state = word(42)
  for (let round = 0; round < 1000; round++) {
    value = reference(value)
    state = mix(state)
    expect(toBigInt(state)).toBe(value)
    expect(BigInt(modulo(state, 999_983))).toBe(value % 999_983n)
  }
  expect(fromBigInt(value)).toEqual(state)
})

test('dice roll what chance gives', () => {
  const dice = createDice(word(42))
  let state = word(42)
  for (const below of [10, 999_983, 3, 1_000_000, 1, 2 ** 20]) {
    for (let round = 0; round < 500; round++) {
      state = mix(state)
      expect(dice.roll(below)).toBe(modulo(state, below))
    }
  }
  expect(dice.seed()).toEqual(state)
})

describe('rules', () => {
  test('a new game has two tiles and follows its seed', () => {
    const game = newGame(4, 7)
    expect(countEmpty(game)).toBe(14)
    expect(newGame(4, 7)).toEqual(game)
    expect(newGame(4, 8).cells).not.toEqual(game.cells)
    expect(shortSeed(word(5))).toBeLessThanOrEqual(MAX_SEED)
  })

  test.each([
    ['left', [1, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0]],
    ['right', [0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 3]],
    ['up', [0, 1, 3, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]],
    ['down', [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 3, 2]],
  ] as const)('slides %s', (direction, end) => {
    const start = board([0, 1, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 3, 0])
    expect([...slide(start, direction)!.game.cells]).toEqual(end)
  })

  test('each tile merges once, starting at the edge', () => {
    const moved = slide(board([1, 1, 1, 1, 2, 2, 3, 0, 1, 1, 1, 0, 0, 0, 0, 0]), 'left')!
    expect([...moved.game.cells]).toEqual([2, 2, 0, 0, 3, 3, 0, 0, 2, 1, 0, 0, 0, 0, 0, 0])
    expect(moved.game.score).toBe(20)
    expect(moved.ghosts.map(({ to }) => to)).toEqual([0, 0, 1, 1, 4, 4, 8, 8])
  })

  test('the largest tiles never merge', () => {
    const game = board([MAX_EXPONENT, MAX_EXPONENT, ...STUCK.slice(2)])
    expect(canMove(game)).toBe(false)
    expect(turn(game, 'left')).toBeUndefined()
  })

  test('status follows the board', () => {
    expect(statusOf(board(STUCK))).toBe('over')
    expect(statusOf(board([...STUCK.slice(0, 12), 1, 1, 2, 1]))).toBe('playing')
    expect(statusOf(board([...STUCK.slice(0, 14), 1, 1]))).toBe('playing')
    const won = slide(board([10, 10, ...Array<number>(14).fill(0)]), 'left')!.game
    expect(statusOf(won)).toBe('won')
    expect(statusOf({ ...won, keepGoing: true })).toBe('playing')
    expect(largest(won)).toBe(2048)
    expect(largest(board([0, 0, 0, 0]))).toBe(0)
  })

  test('large boards get more tiles and full ones none', () => {
    expect([3, 4, 8, 100].map(spawnsOf)).toEqual([1, 1, 4, 625])
    expect(countEmpty(newGame(100, 1))).toBe(10_000 - 1250)
    expect(spawn(board(STUCK)).cells).toEqual(board(STUCK).cells)
  })

  test('identities start over once they run out', () => {
    expect(spawn(board([0, 0, 0, 0], { nextId: 0xffffffff })).nextId).toBe(1)
    const moved = slide(board([1, 1, 0, 0], { nextId: 0xffffffff }), 'left')!
    expect(moved.game.nextId).toBe(1)
  })
})

test('trips end where the slide puts the tiles', () => {
  for (const direction of DIRECTIONS) {
    let game = newGame(30, 5)
    for (let move = 0; move < 3; move++) game = turn(game, direction)?.game ?? game
    game = turn(game, 'left')!.game
    const sums = new Uint32Array(900)
    const ways = trips(game, direction)
    for (let at = 0; at < ways.length; at += 3) sums[ways[at + 2]!]! += 2 ** ways[at]!
    const cells = slide(game, direction)!.game.cells
    expect(sums).toEqual(Uint32Array.from(cells, (cell) => (cell === 0 ? 0 : 2 ** cell)))
  }
})

describe('session', () => {
  test('a move can be undone once and then gives the same tile', () => {
    const start = session(PAIR)
    const first = play(start, 'left')!.session
    expect(bestOf(first)).toBe(4)
    const back = undo(first)!
    expect(back.game).toEqual({ ...start.game, nextId: first.game.nextId })
    expect(undo(back)).toBeUndefined()
    expect(play(back, 'left')!.session.game.cells).toEqual(first.game.cells)
  })

  test('ended games and useless moves change nothing', () => {
    expect(play(session(STUCK), 'left')).toBeUndefined()
    expect(play(session([1, 2, ...Array<number>(14).fill(0)]), 'left')).toBeUndefined()
  })

  test('a restart keeps the game worth keeping', () => {
    const played = play(session(PAIR), 'left')!.session
    const once = restart(played, 4)
    expect(once.previous).toBe(played.game)
    const twice = restart(once, 5, 42)
    expect(twice.previous).toBe(played.game)
    expect(twice.game).toMatchObject({ side: 5, seed: 42 })
    expect(bestOf(twice)).toBe(0)
  })

  test('the solver does not count towards the best score', () => {
    const helped = assist(newSession(1))
    expect(withBest({ ...helped, game: { ...helped.game, score: 9 } }).best).toEqual({})
    expect(undo(helped)?.game.assisted).toBe(false)
  })
})

describe('large boards', () => {
  test('play the same turn without recording what merged', () => {
    const start = restart(newSession(3), 21, 9)
    const played = play(start, 'up')!
    expect(played.ghosts).toEqual([])
    expect(played.session.game).toEqual(turn(start.game, 'up')!.game)
  })

  test('refuse a move that changes nothing', () => {
    const start = restart(newSession(3), 21, 9)
    const up = {
      ...start,
      game: { ...start.game, cells: start.game.cells.map((_, at) => (at ? 0 : 1)) },
    }
    expect(play(up, 'up')).toBeUndefined()
  })
})

describe('save', () => {
  test('survives a round trip', () => {
    const played = play(restart(newSession(3), 20, 9), 'up')!.session
    const state = { ...played, game: { ...played.game, won: true, keepGoing: true } }
    const text = encode(state)
    expect(encode(decode(text)!)).toBe(text)
    expect(encode(decode(encode(assist(state)))!)).toBe(encode(assist(state)))
  })

  test('huge boards are saved without undo', () => {
    const text = encode(restart(play(session(PAIR), 'left')!.session, 1000, 1))
    expect(text.endsWith(';')).toBe(true)
    expect(text.length).toBeLessThan(1_100_000)
  })

  test('reads what rust-2048 writes', () => {
    const text = '2;4:20;4,42,0,0,0,9259733493969227271,0000011000000000;'
    expect(encode(decode(text)!)).toBe(text)
  })

  const cells = '1200000000000000'
  const good = `2;4:9,5:20;4,42,3,100,0,7,${cells};`
  it.each([
    ['2;', '3;'],
    ['4:9', '4'],
    ['4:9', '2:9'],
    ['4:9', '4:9:9'],
    [';4,42', ';1001,42'],
    [';4,42', ';x,42'],
    [',42,', ',1000000000,'],
    [',3,', ',x,'],
    [',100,', ',-1,'],
    [',0,7', ',8,7'],
    [',7,', ',18446744073709551616,'],
    [',7,', ',x,'],
    ['12', 'v2'],
    ['12', '1'],
    ['12', '00'],
    [',7,', ','],
    [`${cells};`, `${cells};x`],
    [`${cells};`, cells],
    [`${cells};`, `${cells};;`],
  ])('rejects %s replaced by %s', (part, replacement) => {
    const broken = good.replace(part, replacement)
    expect(broken).not.toBe(good)
    expect(decode(good)).toBeDefined()
    expect(decode(broken)).toBeUndefined()
  })

  test('rejects the empty text', () => expect(decode('')).toBeUndefined())
})

describe('solver', () => {
  const runs = readFileSync('../shared/runs.txt', 'utf8').trim().split('\n')
  it.each(runs)(
    'plays %s like the other versions do',
    (run) => {
      const [side, seed, most, ...expected] = run.split(' ').map(BigInt)
      const game = solve(Number(side), Number(seed), Number(most))
      expect([BigInt(game.moves), BigInt(game.score), fingerprint(game)]).toEqual(expected)
    },
    20_000,
  )

  test('copes with tiles too large to pack', () => {
    const best = createSolver()
    const empty = Array<number>(14).fill(0)
    expect(['left', 'right']).toContain(best(board([16, 16, ...empty])))
    expect(best(board([15, 15, ...empty]))).toBeDefined()
    expect(best(board([MAX_EXPONENT, MAX_EXPONENT, ...empty]))).toBeDefined()
    expect(best(board(STUCK))).toBeUndefined()
    expect(best(board([1, 2, 1, 2, 1, 2, 1, 2, 1]))).toBeUndefined()
  })

  test('remembers more positions than its table starts with', () => {
    const cells = [6, 8, 9, 13, 2, 3, 5, 7, 1, 2, 3, 4, 1, 1, 3, 2]
    expect(createSolver()(board(cells))).toBe('right')
  })

  test('finds the only move of a large board, of which it looks at some lines first', () => {
    const best = createSolver()
    const side = 230
    const cells = Array.from({ length: side * side }, (_, at) => {
      return 1 + ((Math.floor(at / side) + (at % side)) % 2)
    })
    expect(best(board(cells))).toBeUndefined()
    // Row and column 26 lie between the first two bands.
    cells[26 * side + 26] = 2
    const direction = best(board(cells))
    expect(direction && advance(board(cells), direction)).toBeDefined()
  })
})

test('random games are the ones Rust and Python play', () => {
  expect(playout(2048, 20_000)).toBe(17481647875089499570n)
})

describe('meter', () => {
  const run = (meter: Meter, from: number, frames: number, gap: number, draw?: number) => {
    let last = NO_FIGURES
    for (let frame = 1; frame <= frames; frame++) {
      last = meter.frame(from + frame * gap, draw) ?? last
    }
    return last
  }

  test('says nothing before there is enough data', () => {
    expect(run(createMeter(), 0, 10, 100)).toEqual(NO_FIGURES)
  })

  test('a steady rate reads the same everywhere', () => {
    const steady = { fps: '50', average: '50', low: '50', worst: '20 ms' }
    expect(run(createMeter(), 0, 200, 20, 2)).toEqual({ ...steady, draw: '2.0 ms' })
    expect(run(createMeter(), 0, 200, 20)).toEqual({ ...steady, draw: '–' })
  })

  test('slow frames show in the worst figures and pauses do not', () => {
    const meter = createMeter()
    run(meter, 0, 99, 10)
    expect(run(meter, 990, 2, 300)).toMatchObject({ fps: '3', average: '63', worst: '300 ms' })
    expect(run(meter, 9000, 700, 10)).toMatchObject({ low: '100', worst: '10 ms' })
  })

  test('large numbers are shortened', () => {
    expect([950, 12_345, 3_400_000].map(compact)).toEqual(['950', '12k', '3.4M'])
  })
})

describe('look', () => {
  const luminance = (colour: string): number => {
    const [r, g, b] = [1, 3, 5].map((at) => {
      const value = parseInt(colour.slice(at, at + 2), 16) / 255
      return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4
    })
    return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!
  }

  test('digits are readable and every tile differs', () => {
    for (const { fill, ink } of TILES) {
      const [light, dark] = [luminance(fill), luminance(ink)].sort((a, b) => b - a)
      expect((light! + 0.05) / (dark! + 0.05), fill).toBeGreaterThanOrEqual(4.5)
    }
    expect(new Set(TILES.map(({ fill }) => fill)).size).toBe(TILES.length)
    expect(tileColours(30)).toBe(TILES.at(-1))
  })

  test('digits fit their box', () => {
    for (const text of ['0', '16', '2048', '1073741824']) {
      const { width, height, path } = letter(text, 60, 30)
      expect(width).toBeLessThanOrEqual(60)
      expect(height).toBeLessThanOrEqual(30)
      expect(path).toMatch(/^M[\d. ]+L/)
    }
  })

  test('the slider reaches every end and common sizes', () => {
    for (const side of [3, 4, 5, 8, 10, 20, 100, 1000]) expect(sideAt(stepOf(side))).toBe(side)
    expect([sideAt(0), sideAt(1000)]).toEqual([3, 1000])
  })
})

test('the build is the hash in the name of the script', () => {
  expect(buildOf('https://example.org/react-2048/assets/index-B_5m-QAx.js')).toBe('B_5m-QAx')
  expect(buildOf('http://localhost/src/version.ts')).toBe('dev')
})

test('a save remembers whether the figures were shown', () => {
  const text = encode({ ...session(PAIR), figures: true })
  expect(text.endsWith(';p')).toBe(true)
  expect(decode(text)?.figures).toBe(true)
  expect(decode(text.slice(0, -2))?.figures).toBe(false)
  expect(decode(`${text};p`)).toBeUndefined()
})

test('the pace of the turbo mode stays exact while it is short', () => {
  expect([perSecond(812.4), perSecond(12_345)]).toEqual(['812/s', '12k/s'])
})
