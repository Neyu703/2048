/**
 * The saved-game text: `2;bests;game;previous`, plus `;p` while the figures are shown. `bests` lists `side:score`, separated by commas.
 * A game is `side,seed,moves,score,flags,random,cells` with one base 36 digit per cell for the
 * exponent, so that even a million cells fit into the storage. `previous` may be empty.
 * Storage is untrusted, so reading validates it all.
 */
import { MAX_EXPONENT, MAX_SEED, MAX_SIDE, MIN_SIDE, type Game } from './game.ts'
import { fromBigInt, toBigInt } from './random.ts'
import { withBest, type Session } from './session.ts'

const VERSION = '2'
const DIGITS = '0123456789abcdefghijklmnopqrstu'
/** Storage is limited and shared with other games, so larger boards are saved without undo. */
const UNDO_SIDE = 300

const encodeCells = (cells: Uint8Array): string => {
  const text = new Uint8Array(cells.length)
  for (let at = 0; at < cells.length; at++) text[at] = DIGITS.charCodeAt(cells[at]!)
  return new TextDecoder().decode(text)
}

const encodeGame = (game: Game): string => {
  const flags = (game.won ? 1 : 0) + (game.keepGoing ? 2 : 0) + (game.assisted ? 4 : 0)
  const { side, seed, moves, score, random, cells } = game
  return [side, seed, moves, score, flags, toBigInt(random), encodeCells(cells)].join(',')
}

export const encode = ({ game, previous, best, figures }: Session): string => {
  const bests = Object.entries(best).map(([side, score]) => `${side}:${score}`)
  const undoable = previous && Math.max(previous.side, game.side) <= UNDO_SIDE
  const parts = [VERSION, bests.join(','), encodeGame(game), undoable ? encodeGame(previous) : '']
  return [...parts, ...(figures ? ['p'] : [])].join(';')
}

/** A whole number from `min` to `max`, or `undefined`. */
const whole = (text: string | undefined, min: number, max: number): number | undefined => {
  if (!text || !/^\d{1,16}$/.test(text)) return undefined
  const value = Number(text)
  return value >= min && value <= max ? value : undefined
}

/** Reads one game, numbering its tiles from `firstId`. */
const decodeGame = (text: string, firstId: number): Game | undefined => {
  const parts = text.split(',')
  const [sideText, seedText, movesText, scoreText, flagsText, randomText, cellsText] = parts
  const side = whole(sideText, MIN_SIDE, MAX_SIDE)
  const seed = whole(seedText, 0, MAX_SEED)
  const moves = whole(movesText, 0, 0xffffffff)
  const score = whole(scoreText, 0, Number.MAX_SAFE_INTEGER)
  const flags = whole(flagsText, 0, 7)
  if (parts.length !== 7 || side === undefined || seed === undefined || moves === undefined) {
    return undefined
  }
  if (score === undefined || flags === undefined || cellsText?.length !== side * side) {
    return undefined
  }
  if (!randomText || !/^\d{1,20}$/.test(randomText) || BigInt(randomText) >= 1n << 64n) {
    return undefined
  }
  const cells = new Uint8Array(cellsText.length)
  const ids = new Uint32Array(cellsText.length)
  let nextId = firstId
  for (let at = 0; at < cells.length; at++) {
    const exponent = DIGITS.indexOf(cellsText[at]!)
    if (exponent < 0 || exponent > MAX_EXPONENT) return undefined
    cells[at] = exponent
    if (exponent > 0) ids[at] = nextId++
  }
  if (nextId === firstId) return undefined
  return {
    side,
    cells,
    ids,
    seed,
    moves,
    score,
    random: fromBigInt(BigInt(randomText)),
    nextId,
    won: (flags & 1) !== 0,
    keepGoing: (flags & 2) !== 0,
    assisted: (flags & 4) !== 0,
  }
}

const decodeBests = (text: string): Record<number, number> | undefined => {
  const best: Record<number, number> = {}
  for (const entry of text ? text.split(',') : []) {
    const [sideText, scoreText, ...rest] = entry.split(':')
    const side = whole(sideText, MIN_SIDE, MAX_SIDE)
    const score = whole(scoreText, 0, Number.MAX_SAFE_INTEGER)
    if (side === undefined || score === undefined || rest.length > 0) return undefined
    best[side] = score
  }
  return best
}

/** `undefined` for anything that is not a well-formed save. */
export const decode = (text: string): Session | undefined => {
  const [version, bests, gameText, previousText, ...rest] = text.split(';')
  const figures = rest.length === 1 && rest[0] === 'p'
  if (version !== VERSION || bests === undefined || (rest.length > 0 && !figures)) return undefined
  if (gameText === undefined || previousText === undefined) return undefined
  const best = decodeBests(bests)
  const game = decodeGame(gameText, 1)
  if (!best || !game) return undefined
  if (!previousText) return withBest({ game, previous: undefined, best, figures })
  // Undo restores this game's tiles, so they need ids of their own.
  const previous = decodeGame(previousText, game.nextId)
  if (!previous) return undefined
  return withBest({ game: { ...game, nextId: previous.nextId }, previous, best, figures })
}
