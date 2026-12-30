import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { Provider } from 'react-redux'
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest'
import { App } from '../src/components/App.tsx'
import { decode, encode } from '../src/engine/save.ts'
import { play, type Session } from '../src/engine/session.ts'
import { KEY, keyFor, load, persist, UNREADABLE } from '../src/store/persist.ts'
import { createStore } from '../src/store/store.ts'
import { EMPTY_CELL } from '../src/theme.ts'
import { NEARLY, PAIR, session, STUCK } from './helpers.ts'

const context = {
  setTransform: vi.fn(),
  fillRect: vi.fn(),
  putImageData: vi.fn(),
  drawImage: vi.fn(),
}
let frames = new Map<number, FrameRequestCallback>()
let requests = 0
let calm = false
let now = 0

/** Runs `count` animation frames, 20 ms apart. */
const tick = (count = 1): void => {
  for (let frame = 0; frame < count; frame++) {
    now += 20
    const due = [...frames.values()]
    frames.clear()
    act(() => due.forEach((callback) => callback(now)))
  }
}

const setHidden = (hidden: boolean): void => {
  Object.defineProperty(document, 'visibilityState', {
    configurable: true,
    value: hidden ? 'hidden' : 'visible',
  })
  act(() => void document.dispatchEvent(new Event('visibilitychange')))
}

beforeEach(() => {
  frames = new Map()
  calm = false
  now = 0
  localStorage.clear()
  vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) => {
    frames.set(++requests, callback)
    return requests
  })
  vi.stubGlobal('cancelAnimationFrame', (request: number) => frames.delete(request))
  vi.stubGlobal('matchMedia', () => ({ matches: calm }))
  vi.stubGlobal(
    'ImageData',
    class {
      data: Uint8ClampedArray
      width: number
      constructor(width: number, height: number) {
        this.width = width
        this.data = new Uint8ClampedArray(width * height * 4)
      }
    },
  )
  vi.stubGlobal(
    'ResizeObserver',
    class {
      readonly callback: () => void
      constructor(callback: () => void) {
        this.callback = callback
      }
      observe = () => this.callback()
      disconnect = () => undefined
    },
  )
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(404)
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(context as never)
})

afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
  setHidden(false)
})

const open = (start: Session) => {
  const store = createStore(start)
  render(
    <Provider store={store}>
      <App />
    </Provider>,
  )
  return { store, state: () => store.getState().game }
}

const button = (name: string): HTMLElement => screen.getByRole('button', { name })
const press = (key: string, more: KeyboardEventInit = {}): boolean =>
  fireEvent.keyDown(document.body, { key, ...more })
const pointer = (
  type: string,
  target: Element,
  x: number,
  y: number,
  { isPrimary = true, ...more }: MouseEventInit & { isPrimary?: boolean } = {},
): void => {
  const event = new MouseEvent(type, { bubbles: true, clientX: x, clientY: y, ...more })
  act(() => void target.dispatchEvent(Object.assign(event, { isPrimary })))
}

describe('playing', () => {
  test('keys move, undo and restart', () => {
    const { state } = open(session(PAIR))
    expect(screen.getByRole('img').getAttribute('aria-label')).toMatch(
      /^Board\. 2, empty, empty, 2;/,
    )
    expect(screen.getByText('Swipe to move')).toBeTruthy()
    expect(press('ArrowLeft')).toBe(false)
    expect(state().session.game.score).toBe(4)
    expect(screen.getByRole('status').textContent).toBe('Score 4')
    expect(document.querySelectorAll('.tile__face--ghost')).toHaveLength(2)
    expect(document.querySelectorAll('.tile__face--merged, .tile__face--fresh')).toHaveLength(2)
    press('u')
    expect(state().session.game.score).toBe(0)
    press('u', { repeat: true })
    press('d', { ctrlKey: true })
    expect(press('q')).toBe(true)
    expect(press('toString')).toBe(true)
    expect(state().session.game.moves).toBe(0)
    press('w')
    press('r')
    expect(state().session.game.moves).toBe(0)
  })

  test('one gesture makes one move and no click', () => {
    const { state } = open(session(PAIR))
    const target = button('New game')
    const seed = state().session.game.seed
    pointer('pointermove', target, 90, 0)
    pointer('pointerdown', target, 100, 100)
    pointer('pointermove', target, 110, 100)
    expect(state().session.game.moves).toBe(0)
    pointer('pointermove', target, 70, 100)
    expect(state().session.game.moves).toBe(1)
    pointer('pointermove', target, 70, 200)
    pointer('pointerup', target, 70, 200)
    pointer('click', target, 70, 200, { detail: 1 })
    expect(state().session.game).toMatchObject({ moves: 1, seed })
    fireEvent.click(target)
    expect(state().session.game.moves).toBe(0)
  })

  test.each([
    [130, 100, 'right'],
    [100, 70, 'up'],
    [100, 130, 'down'],
  ])('swipes to %i, %i move %s', (x, y, direction) => {
    const { state } = open(session(PAIR))
    const expected = play(session(PAIR), direction as 'up')
    pointer('pointerdown', document.body, 100, 100)
    pointer('pointermove', document.body, x, y)
    expect(state().session.game.cells).toEqual((expected?.session ?? session(PAIR)).game.cells)
  })

  test('other fingers and mouse buttons do nothing', () => {
    const { state } = open(session(PAIR))
    pointer('pointerdown', document.body, 100, 100, { button: 2 })
    pointer('pointermove', document.body, 0, 100)
    pointer('pointerdown', document.body, 100, 100)
    pointer('pointermove', document.body, 0, 100, { isPrimary: false })
    pointer('pointercancel', document.body, 0, 100, { isPrimary: false })
    expect(state().session.game.moves).toBe(0)
  })

  test('buttons work, also those for screen readers', () => {
    const { state } = open(session(PAIR))
    expect(button('Undo').getAttribute('aria-disabled')).toBe('true')
    fireEvent.click(button('Undo'))
    fireEvent.click(screen.getByText('Move left'))
    fireEvent.click(button('Undo'))
    expect(state().session.game.moves).toBe(0)
  })
})

describe('end screens', () => {
  test('a win can be played on', () => {
    const { state } = open(session(NEARLY))
    press('a')
    expect(screen.getByText('You made 2048')).toBeTruthy()
    expect(screen.getByRole('status').textContent).toBe('You made 2048. Score 2048')
    fireEvent.click(button('Keep going'))
    expect(state().session.game.keepGoing).toBe(true)
  })

  test('a lost game can be taken back or replaced', () => {
    const previous = session(PAIR).game
    const { state } = open({ ...session(STUCK), previous })
    expect(document.querySelector('.end__run')?.textContent).toBe('Score 0 in 0 movesSeed 1')
    press('p')
    expect(state().auto).toBe(false)
    fireEvent.click(button('Undo'))
    expect(state().session.game.cells).toEqual(previous.cells)
  })

  test('a lost game without a past only offers a new one', () => {
    const { state } = open(session(STUCK))
    fireEvent.click(button('New game'))
    expect(state().session.game.cells).not.toEqual(session(STUCK).game.cells)
  })
})

describe('dialog', () => {
  test('starts a game of any size and seed', () => {
    const { state } = open(play(session(PAIR), 'left')!.session)
    fireEvent.click(button('Board size and seed'))
    const slider = screen.getByRole('slider')
    expect(document.activeElement).toBe(slider)
    press('ArrowRight')
    press('u')
    press('p')
    expect(state()).toMatchObject({ auto: false, session: { game: { moves: 1 } } })
    fireEvent.click(button('Larger board'))
    fireEvent.click(button('Smaller board'))
    fireEvent.keyDown(slider, { key: 'ArrowRight' })
    fireEvent.keyDown(slider, { key: 'ArrowLeft' })
    fireEvent.keyDown(slider, { key: 'x' })
    expect(state().setup?.side).toBe(4)
    fireEvent.change(slider, { target: { value: '1000' } })
    expect(button('Larger board').getAttribute('aria-disabled')).toBe('true')
    fireEvent.change(slider, { target: { value: '327' } })
    fireEvent.click(button('Use the seed of this game'))
    const seed = screen.getByLabelText<HTMLInputElement>('Seed')
    expect(seed.value).toBe('1')
    fireEvent.change(seed, { target: { value: 'a4 2' } })
    pointer('pointerdown', seed, 100, 100)
    pointer('pointermove', seed, 0, 100)
    fireEvent.submit(screen.getByRole('form'))
    expect(state().session.game).toMatchObject({ side: 20, seed: 42, moves: 0 })
    expect(document.activeElement).toBe(button('Board size and seed'))
    expect(screen.getByRole('img').getAttribute('aria-label')).toMatch(/^Board, 20 by 20\. Largest/)
  })

  test('closes without a new game', () => {
    const { store, state } = open(session(PAIR))
    press('b')
    fireEvent.click(button('Cancel'))
    press('b')
    fireEvent.keyDown(screen.getByRole('slider'), { key: 'Escape' })
    press('b')
    press('b')
    expect(state().setup).toBeUndefined()
    act(() => {
      store.dispatch({ type: 'game/started' })
      store.dispatch({ type: 'game/sideChosen', payload: 9 })
    })
    expect(state().session.game.side).toBe(4)
  })
})

describe('plain boards', () => {
  const start = (step: string): (() => Session) => {
    const { state } = open(session(PAIR))
    press('b')
    fireEvent.change(screen.getByRole('slider'), { target: { value: step } })
    fireEvent.submit(screen.getByRole('form'))
    return () => state().session
  }

  test('small tiles are squares', () => {
    context.fillRect.mockClear()
    start('604')
    expect(context.fillRect.mock.calls.length).toBeGreaterThan(10_000)
  })

  test('a million cells are one image', () => {
    context.drawImage.mockClear()
    start('1000')
    expect(context.putImageData).toHaveBeenCalled()
    expect(context.drawImage).toHaveBeenCalledWith(expect.anything(), 0, 0, 404, 404)
  })

  test.each([
    ['ArrowLeft', (at: number) => at % 1000],
    ['ArrowUp', (at: number) => Math.floor(at / 1000)],
  ] as const)('a million cells slide after %s', (key, place) => {
    const played = start('1000')
    const middles: number[] = []
    context.putImageData.mockImplementation(({ data }: ImageData) => {
      const pixels = new Uint32Array(data.buffer)
      let sum = 0
      let tiles = 0
      pixels.forEach((colour, at) => {
        if (colour === EMPTY) return
        sum += place(at)
        tiles++
      })
      middles.push(sum / tiles)
    })
    const EMPTY = 0xff000000 + parseInt(EMPTY_CELL.slice(1).match(/../g)!.reverse().join(''), 16)
    press(key)
    tick(12)
    context.putImageData.mockReset()
    expect(middles.length).toBeGreaterThan(5)
    // Closer to the edge with every picture; the last one also has the new tiles.
    const ways = middles.slice(0, -1)
    expect(ways).toEqual([...ways].sort((a, b) => b - a))
    expect(ways.at(-1)).toBeLessThan(ways[0]! - 50)
    expect(played().game.moves).toBe(1)
  })

  /** Where the leftmost tiles of the last picture are, on average. */
  const middle = (): number => {
    const tiles = context.fillRect.mock.calls.slice(10_001).map(([x]) => Number(x))
    context.fillRect.mockClear()
    return tiles.reduce((sum, x) => sum + x, 0) / tiles.length
  }

  test('small tiles slide', () => {
    start('604')
    context.fillRect.mockClear()
    press('ArrowLeft')
    tick()
    const first = middle()
    tick()
    expect(middle()).toBeLessThan(first)
    tick(7)
    context.fillRect.mockClear()
    tick()
    expect(middle()).toBeLessThan(first)
    tick()
    expect(context.fillRect).not.toHaveBeenCalled()
  })

  test('small tiles jump for people who asked for less motion', () => {
    calm = true
    start('604')
    context.fillRect.mockClear()
    press('ArrowLeft')
    expect(context.fillRect).toHaveBeenCalled()
  })

  test('the solver plays on while the tiles slide', () => {
    const played = start('604')
    press('p')
    tick(2)
    const first = middle()
    tick(4)
    expect(played().game.moves).toBe(6)
    expect(middle()).not.toBe(first)
    tick(20)
    expect(played().game.moves).toBe(26)
  })

  test('nothing is painted without a canvas', () => {
    vi.mocked(HTMLCanvasElement.prototype.getContext).mockReturnValue(null)
    context.fillRect.mockClear()
    start('604')
    expect(context.fillRect).not.toHaveBeenCalled()
  })
})

test('the comparison has a save of its own', () => {
  expect([keyFor(''), keyFor('?compare')]).toEqual([KEY, `${KEY}-compare`])
})

describe('solver and figures', () => {
  test('the solver plays until stopped and can be undone', () => {
    const { state } = open(session(PAIR))
    fireEvent.click(button('2048. Performance figures'))
    expect(screen.getByText('Moves/s')).toBeTruthy()
    fireEvent.click(button('Let the solver play'))
    tick(30)
    expect(state().session.game.moves).toBe(30)
    expect(screen.getByText('Solver')).toBeTruthy()
    expect(state().speed?.figures.fps).toBe('50')
    setHidden(true)
    press('Escape')
    expect(state().auto).toBe(false)
    tick(20)
    press('u')
    expect(state().session.game.cells).toEqual(session(PAIR).game.cells)
    expect(state().session.figures).toBe(true)
    press('f')
    expect(state().speed).toBeUndefined()
    expect(state().session.figures).toBe(false)
  })

  test('the solver ends with the game and a swipe takes over', () => {
    const almost = [1, 2, 3, 4, 5, 6, 7, 8, 0]
    const { state } = open(session(almost))
    press('p')
    tick(200)
    expect(state().auto).toBe(false)
    expect(screen.getByText('No moves left')).toBeTruthy()
    press('r')
    press('p')
    tick(2)
    press('ArrowLeft')
    press('p')
    press('p')
    expect(state().auto).toBe(false)
  }, 20_000)

  test('turbo makes many moves per frame', () => {
    const { state } = open(session(PAIR))
    press('f')
    press('t')
    expect(state().auto && state().turbo).toBe(true)
    tick(3)
    const { moves } = state().session.game
    expect(moves).toBeGreaterThan(6)
    expect(screen.getByText('Turbo', { selector: 'dt' })).toBeTruthy()
    expect(screen.getByText(/^\d+k?\/s$/)).toBeTruthy()
    fireEvent.click(button('Turbo'))
    expect(state().auto && !state().turbo).toBe(true)
    expect(screen.getByText('Solver')).toBeTruthy()
    tick()
    expect(state().session.game.moves).toBe(moves + 1)
    fireEvent.click(button('Turbo'))
    press('Escape')
    expect(button('Undo')).toBeTruthy()
  })

  test('turbo plays to the end, and not behind the dialog', () => {
    const { state } = open(session([1, 2, 3, 4, 5, 6, 7, 8, 0]))
    press('b')
    press('t')
    expect(state().auto).toBe(false)
    press('b')
    press('t')
    tick(200)
    expect(state().auto).toBe(false)
    expect(screen.getByText('No moves left')).toBeTruthy()
  }, 20_000)

  test('people who asked for less motion get fewer moves', () => {
    calm = true
    const { state } = open(session(PAIR))
    press('p')
    tick(26)
    expect(state().session.game.moves).toBe(2)
  })
})

describe('storage', () => {
  test('continues a saved game and puts unreadable ones aside', () => {
    const text = encode(session(PAIR))
    localStorage.setItem(KEY, text)
    expect(encode(load())).toBe(text)
    localStorage.setItem(KEY, 'junk')
    expect(load(0.5).game.moves).toBe(0)
    expect(localStorage.getItem(UNREADABLE)).toBe('junk')
    localStorage.clear()
    expect(load().game.side).toBe(4)
  })

  test('saves every move, but not every one of the solver', () => {
    const store = createStore(session(PAIR))
    persist(store)
    const saved = () => decode(localStorage.getItem(KEY) ?? '')?.game.moves
    store.dispatch({ type: 'game/moved', payload: 'left' })
    expect(saved()).toBe(1)
    store.dispatch({ type: 'game/autoToggled' })
    const { game } = store.getState().game.session
    store.dispatch({
      type: 'game/autoPlayed',
      payload: { game: { ...game, moves: 9 }, done: false, solver: 1 },
    })
    expect(saved()).toBe(1)
    setHidden(true)
    expect(saved()).toBe(9)
  })

  test('plays on when storage is blocked', () => {
    const blocked = () => {
      throw new Error('blocked')
    }
    vi.spyOn(Storage.prototype, 'getItem').mockImplementation(blocked)
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(blocked)
    const store = createStore(load())
    persist(store)
    store.dispatch({ type: 'game/restarted' })
    expect(store.getState().game.session.game.side).toBe(4)
  })
})

describe('updates', () => {
  const reload = vi.fn()
  const update = vi.fn(() => Promise.reject(new Error('offline')))

  const install = (controller: object | null, register = () => Promise.resolve({ update })) => {
    reload.mockClear()
    const worker = Object.assign(new EventTarget(), { controller, register })
    vi.stubGlobal('navigator', { serviceWorker: worker })
    vi.stubGlobal('location', { reload, href: 'http://localhost/react/' })
    return worker
  }

  /** Runs the script afresh, as every page does. */
  const keepFresh = async (): Promise<void> => {
    vi.resetModules()
    await import('../../shared/update.js')
  }

  test('a new version waits until nobody is looking', async () => {
    const worker = install({})
    await keepFresh()
    expect(update).toHaveBeenCalled()
    pointer('pointerdown', document.body, 1, 1)
    worker.dispatchEvent(new Event('controllerchange'))
    expect(reload).not.toHaveBeenCalled()
    setHidden(true)
    expect(reload).toHaveBeenCalledOnce()
    setHidden(false)
  })

  test('a new version replaces an untouched page at once', async () => {
    const worker = install({})
    await keepFresh()
    worker.dispatchEvent(new Event('controllerchange'))
    expect(reload).toHaveBeenCalledOnce()
  })

  test('a first visit does not reload', async () => {
    const worker = install(null)
    await keepFresh()
    worker.dispatchEvent(new Event('controllerchange'))
    expect(reload).not.toHaveBeenCalled()
  })

  test('works without service workers', async () => {
    install(null, () => Promise.reject(new Error('refused')))
    await expect(keepFresh()).resolves.toBeUndefined()
    vi.stubGlobal('navigator', {})
    await expect(keepFresh()).resolves.toBeUndefined()
  })
})
