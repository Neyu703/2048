/** Everything around one game: best score per board size and one-step undo. */
import { READABLE_SIDE } from '../size.ts'
import {
  advance,
  countEmpty,
  newGame,
  shortSeed,
  SIDE,
  spawnsOf,
  statusOf,
  turn,
  type Direction,
  type Game,
  type Ghost,
  type Moved,
} from './game.ts'
import { word, xor } from './random.ts'

export type Session = Readonly<{
  game: Game
  previous: Game | undefined
  /** Best score by side length. */
  best: Readonly<Record<number, number>>
  /** The performance figures are shown. */
  figures: boolean
}>

export type Played = Readonly<{ session: Session; ghosts: readonly Ghost[] }>

export const newSession = (seed: number): Session => ({
  game: newGame(SIDE, seed),
  previous: undefined,
  best: {},
  figures: false,
})

/** The best score on boards of the current size. */
export const bestOf = ({ best, game }: Session): number => best[game.side] ?? 0

export const withBest = (session: Session): Session => {
  const { game, best } = session
  if (game.assisted || game.score <= bestOf(session)) return session
  return { ...session, best: { ...best, [game.side]: game.score } }
}

/** A turn without the merged tiles. */
const wholeTurn = (game: Game, direction: Direction): Moved | undefined => {
  const next = advance(game, direction)
  return next && { game: next, ghosts: [] }
}

/** Plays a whole turn. `undefined` if the game has ended or nothing would move. */
export const play = (session: Session, direction: Direction): Played | undefined => {
  if (statusOf(session.game) !== 'playing') return undefined
  // Boards of small tiles never show what merged, and recording it takes long there.
  const moved =
    session.game.side > READABLE_SIDE
      ? wholeTurn(session.game, direction)
      : turn(session.game, direction)
  if (!moved) return undefined
  const next = { ...session, game: moved.game, previous: session.game }
  return { session: withBest(next), ghosts: moved.ghosts }
}

/** Hands the game to the solver. Undo then returns to this point, not to the solver's last move. */
export const assist = (session: Session): Session => ({
  ...session,
  previous: session.game,
  game: { ...session.game, assisted: true, keepGoing: true },
})

/** Takes back the last move, solver run or new game. */
export const undo = (session: Session): Session | undefined => {
  const { previous, game } = session
  // Ids stay unique; chance goes back too, so the same move gives the same tile again.
  return previous && { ...session, previous: undefined, game: { ...previous, nextId: game.nextId } }
}

/** Starts a game from `seed`, or from a fresh one. */
export const restart = (session: Session, side: number, seed?: number): Session => {
  const old = session.game
  const next = newGame(side, seed ?? shortSeed(xor(old.random, word(old.moves))), old.nextId)
  // A second tap must not replace the game worth keeping with an untouched board.
  const untouched = old.score === 0 && countEmpty(old) + 2 * spawnsOf(old.side) === old.cells.length
  return { ...session, game: next, previous: untouched ? session.previous : old }
}
