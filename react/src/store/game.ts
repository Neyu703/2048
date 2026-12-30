/** The whole state of the app. Boards are plain typed arrays that are replaced, never changed. */
import { createSlice, type PayloadAction } from '@reduxjs/toolkit'
import {
  MAX_SEED,
  MAX_SIDE,
  MIN_SIDE,
  statusOf,
  type Direction,
  type Game,
  type Ghost,
} from '../engine/game.ts'
import { NO_FIGURES, type Figures } from '../engine/meter.ts'
import * as rules from '../engine/session.ts'
import type { Session } from '../engine/session.ts'

/** The open dialog; `seed` has up to nine digits and is empty for a random one. */
export type Setup = Readonly<{ side: number; seed: string }>

export type Speed = Readonly<{
  /** Random moves per second the rules manage on this device. */
  engine: number
  /** Milliseconds the solver needs for one move, once it has played. */
  solver: number | undefined
  /** Moves per second in turbo mode, everything included. */
  pace: number | undefined
  figures: Figures
}>

export type Slide = Readonly<{ from: Game; direction: Direction }>

export type GameState = Readonly<{
  session: Session
  /** What the last move merged, for the animation. */
  ghosts: readonly Ghost[]
  /** The last move and the board before it, for boards too large to follow single tiles. */
  slide: Slide | undefined
  /** Tiles from this id on have just appeared. */
  newFrom: number
  /** The solver is playing. */
  auto: boolean
  /** It makes as many moves as it can between two frames. */
  turbo: boolean
  setup: Setup | undefined
  /** Present while the performance figures are shown. */
  speed: Speed | undefined
}>

/** What the solver did for one frame. */
export type SolverStep = Readonly<{
  /** Of a single move, so that it can be animated. */
  direction: Direction | undefined
  game: Game
  /** There is no move left. */
  done: boolean
  /** Milliseconds it needs on average. */
  solver: number
  pace: number | undefined
}>

export const initialState = (session: Session): GameState => ({
  session,
  ghosts: [],
  slide: undefined,
  newFrom: session.game.nextId,
  auto: false,
  turbo: false,
  setup: undefined,
  speed: undefined,
})

/** Shows `session` without motion and with every dialog closed. */
const show = (state: GameState, session: Session): GameState => ({
  ...state,
  ...{ session, ghosts: [], slide: undefined, newFrom: session.game.nextId },
  ...{ auto: false, setup: undefined },
})

const withSetup = (state: GameState, change: Partial<Setup>): GameState =>
  state.setup ? { ...state, setup: { ...state.setup, ...change } } : state

const start = (state: GameState, side: number, seed?: number): GameState => ({
  ...show(state, rules.restart(state.session, side, seed)),
  // Every tile of a new game may grow in.
  newFrom: 0,
})

/** Hands the game to the solver, if there is anything left to play. */
const startSolver = (state: GameState, turbo: boolean): GameState => {
  if (state.setup || statusOf(state.session.game) === 'over') return state
  const speed = state.speed && { ...state.speed, pace: undefined }
  return { ...show(state, rules.assist(state.session)), speed, auto: true, turbo }
}

const slice = createSlice({
  name: 'game',
  // The real state comes from storage, see `store.ts`.
  initialState: initialState(rules.newSession(1)),
  reducers: {
    moved: (state: GameState, { payload }: PayloadAction<Direction>): GameState => {
      if (state.setup) return state
      // Whatever the player does takes over from the solver.
      const still = state.auto ? { ...state, auto: false } : state
      const newFrom = state.session.game.nextId
      const played = rules.play(state.session, payload)
      const slide = { from: state.session.game, direction: payload }
      return played ? { ...still, ...played, slide, newFrom } : still
    },
    undone: (state: GameState): GameState => {
      const session = state.setup ? undefined : rules.undo(state.session)
      return session ? show(state, session) : { ...state, auto: false }
    },
    restarted: (state: GameState): GameState => start(state, state.session.game.side),
    keptGoing: (state: GameState): GameState =>
      show(state, {
        ...state.session,
        game: { ...state.session.game, keepGoing: true },
      }),
    autoToggled: (state: GameState): GameState =>
      state.auto ? { ...state, auto: false } : startSolver(state, false),
    /** Switches turbo mode, starting the solver if it does not play yet. */
    turboToggled: (state: GameState): GameState => {
      if (!state.auto) return startSolver(state, true)
      const speed = state.speed && { ...state.speed, pace: undefined }
      return { ...state, speed, turbo: !state.turbo }
    },
    /** The solver's next position. */
    autoPlayed: (state: GameState, { payload }: PayloadAction<SolverStep>): GameState => {
      const { game, direction, done, solver, pace } = payload
      const speed = state.speed && { ...state.speed, solver, pace }
      const slide = direction && { from: state.session.game, direction }
      const session = { ...state.session, game }
      const shown = { ...state, speed, session, slide, ghosts: [], newFrom: game.nextId }
      return { ...shown, auto: !done }
    },
    setupToggled: (state: GameState): GameState => ({
      ...state,
      auto: false,
      setup: state.setup ? undefined : { side: state.session.game.side, seed: '' },
    }),
    /** Closes the dialog or stops the solver. */
    cancelled: (state: GameState): GameState => ({ ...state, auto: false, setup: undefined }),
    sideChosen: (state: GameState, { payload }: PayloadAction<number>): GameState =>
      withSetup(state, { side: Math.min(MAX_SIDE, Math.max(MIN_SIDE, payload)) }),
    /** Keeps the digits of whatever was typed or pasted. */
    seedTyped: (state: GameState, { payload }: PayloadAction<string>): GameState =>
      withSetup(state, { seed: payload.replace(/\D/g, '').slice(0, String(MAX_SEED).length) }),
    started: (state: GameState): GameState =>
      state.setup ? start(state, state.setup.side, Number(state.setup.seed) || undefined) : state,
    /** Shows the figures with the measured speed of the rules, or hides them. */
    speedToggled: (state: GameState, { payload }: PayloadAction<number>): GameState => ({
      ...state,
      session: { ...state.session, figures: !state.speed },
      speed: state.speed
        ? undefined
        : { engine: payload, solver: undefined, pace: undefined, figures: NO_FIGURES },
    }),
    figuresRead: (state: GameState, { payload }: PayloadAction<Figures>): GameState => ({
      ...state,
      speed: state.speed && { ...state.speed, figures: payload },
    }),
  },
})

export const {
  moved,
  undone,
  restarted,
  keptGoing,
  autoToggled,
  turboToggled,
  autoPlayed,
  setupToggled,
  cancelled,
  sideChosen,
  seedTyped,
  started,
  speedToggled,
  figuresRead,
} = slice.actions
export const gameReducer = slice.reducer
