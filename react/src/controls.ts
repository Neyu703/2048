/** Keyboard, swipes and the loop that runs once per frame. */
import { useEffect } from 'react'
import { flushSync } from 'react-dom'
import { turn, type Direction } from './engine/game.ts'
import { createMeter, type Meter } from './engine/meter.ts'
import { playout } from './engine/playout.ts'
import { createSolver } from './engine/solver.ts'
import {
  autoPlayed,
  autoToggled,
  cancelled,
  figuresRead,
  moved,
  restarted,
  setupToggled,
  speedToggled,
  turboToggled,
  undone,
  type SolverStep,
} from './store/game.ts'
import { useAppDispatch, useAppSelector, useAppStore, type AppStore } from './store/store.ts'

/** Travel before a gesture counts as a swipe. */
const SWIPE_DISTANCE = 20
/** Long enough for a clock that some browsers round to a millisecond. */
const ENGINE_MS = 40
const ENGINE_MOVES = 5000
/** Pause between the solver's moves for people who asked for less motion. */
const CALM_MS = 250
/**
 * How long the solver thinks between two frames in turbo mode: two frames of most displays, less what
 * drawing needs.
 */
const TURBO_MS = 30

/** The drawing time of plain boards, which paint outside of React; taken by the next frame. */
export const painting: { ms: number | undefined } = { ms: undefined }

const ARROWS: Readonly<Record<string, Direction>> = {
  arrowup: 'up',
  w: 'up',
  arrowleft: 'left',
  a: 'left',
  arrowdown: 'down',
  s: 'down',
  arrowright: 'right',
  d: 'right',
}

/** Shows or hides the figures; showing them measures how fast the rules run on this device. */
export const toggleSpeed = (store: AppStore): void => {
  let engine = 0
  if (!store.getState().game.speed) {
    const start = performance.now()
    let moves = 0
    while (performance.now() - start < ENGINE_MS) {
      playout(moves, ENGINE_MOVES)
      moves += ENGINE_MOVES
    }
    engine = (moves * 1000) / (performance.now() - start)
  }
  store.dispatch(speedToggled(engine))
}

/** Runs the command of a key; false if it has none. */
const press = (store: AppStore, key: string, repeat: boolean): boolean => {
  const direction = ARROWS[key]
  if (direction) {
    store.dispatch(moved(direction))
    return true
  }
  const commands: Readonly<Record<string, () => void>> = {
    r: () => store.dispatch(restarted()),
    u: () => store.dispatch(undone()),
    p: () => store.dispatch(autoToggled()),
    t: () => store.dispatch(turboToggled()),
    b: () => store.dispatch(setupToggled()),
    f: () => toggleSpeed(store),
    escape: () => store.dispatch(cancelled()),
  }
  const command = Object.hasOwn(commands, key) ? commands[key] : undefined
  if (command && !repeat) command()
  return command !== undefined
}

export const useKeyboard = (): void => {
  const store = useAppStore()
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.altKey || event.ctrlKey || event.metaKey) return
      const key = event.key.toLowerCase()
      // The slider and the seed field need every other key themselves.
      if (event.target instanceof HTMLInputElement && key !== 'escape') return
      if (press(store, key, event.repeat)) event.preventDefault()
    }
    addEventListener('keydown', onKeyDown)
    return () => removeEventListener('keydown', onKeyDown)
  }, [store])
}

const directionOf = (dx: number, dy: number): Direction | undefined => {
  if (Math.max(Math.abs(dx), Math.abs(dy)) < SWIPE_DISTANCE) return undefined
  if (Math.abs(dx) > Math.abs(dy)) return dx < 0 ? 'left' : 'right'
  return dy < 0 ? 'up' : 'down'
}

/** Moves as soon as a gesture is long enough, once per gesture, wherever it starts. */
export const useSwipes = (): void => {
  const dispatch = useAppDispatch()
  useEffect(() => {
    let start: readonly [x: number, y: number] | undefined
    let swiped = false
    const onDown = (event: PointerEvent): void => {
      if (!event.isPrimary || event.button !== 0) return
      swiped = false
      start = event.target instanceof HTMLInputElement ? undefined : [event.clientX, event.clientY]
    }
    const onMove = (event: PointerEvent): void => {
      if (!start || !event.isPrimary) return
      const direction = directionOf(event.clientX - start[0], event.clientY - start[1])
      if (!direction) return
      start = undefined
      swiped = true
      dispatch(moved(direction))
    }
    const onEnd = (event: PointerEvent): void => {
      if (event.isPrimary) start = undefined
    }
    // The click that ends a swipe is not one. Keyboard clicks have a detail of 0.
    const onClick = (event: MouseEvent): void => {
      if (swiped && event.detail !== 0) event.stopPropagation()
      swiped = false
    }
    addEventListener('pointerdown', onDown)
    addEventListener('pointermove', onMove)
    addEventListener('pointerup', onEnd)
    addEventListener('pointercancel', onEnd)
    addEventListener('click', onClick, true)
    return () => {
      removeEventListener('pointerdown', onDown)
      removeEventListener('pointermove', onMove)
      removeEventListener('pointerup', onEnd)
      removeEventListener('pointercancel', onEnd)
      removeEventListener('click', onClick, true)
    }
  }, [dispatch])
}

const solver = createSolver()

/** Lets the solver make its moves for every frame and times the frames while anyone wants to know. */
export const useFrames = (): void => {
  const store = useAppStore()
  const active = useAppSelector(({ game }) => game.auto || game.speed !== undefined)

  useEffect(() => {
    if (!active) return undefined
    let meter: Meter | undefined
    let request = 0
    let thought = 0
    let moves = 0
    /** When the solver last moved. */
    let since = -Infinity
    const calm = matchMedia('(prefers-reduced-motion: reduce)')

    /** When turbo mode was switched on, and the moves made since. */
    let turboSince: number | undefined
    let turboMoves = 0

    const solve = (turbo: boolean): SolverStep => {
      const start = performance.now()
      if (turbo) turboSince ??= start
      let { game } = store.getState().game.session
      let direction: Direction | undefined
      let end: number
      do {
        direction = solver(game)
        game = (direction && turn(game, direction)?.game) ?? game
        end = performance.now()
        moves++
        turboMoves++
      } while (turbo && direction && end - start < TURBO_MS)
      thought += end - start
      const pace = turboSince && (turboMoves * 1000) / Math.max(1, end - turboSince)
      // Nobody could see every move of the turbo mode, so only the latest board is shown.
      const animated = turbo ? undefined : direction
      return { direction: animated, game, done: !direction, solver: thought / moves, pace }
    }

    const onFrame = (vsync: number): void => {
      let draw = painting.ms
      painting.ms = undefined
      const { auto, turbo, speed } = store.getState().game
      if (!auto) {
        thought = moves = 0
        since = -Infinity
      }
      if (!auto || !turbo) {
        turboSince = undefined
        turboMoves = 0
      }
      if (auto && !(calm.matches && !turbo && vsync - since < CALM_MS)) {
        since = vsync
        const step = solve(turbo)
        const start = performance.now()
        // At once instead of whenever React likes, so that the time can be measured.
        flushSync(() => store.dispatch(autoPlayed(step)))
        draw = (draw ?? 0) + performance.now() - start
      }
      meter = speed ? (meter ?? createMeter()) : undefined
      const figures = meter?.frame(vsync, draw)
      if (figures) store.dispatch(figuresRead(figures))
      request = requestAnimationFrame(onFrame)
    }
    // A window of frames never spans the time the page was out of sight.
    const onVisible = (): void => {
      meter = undefined
    }
    document.addEventListener('visibilitychange', onVisible)
    request = requestAnimationFrame(onFrame)
    return () => {
      cancelAnimationFrame(request)
      document.removeEventListener('visibilitychange', onVisible)
    }
  }, [store, active])
}
