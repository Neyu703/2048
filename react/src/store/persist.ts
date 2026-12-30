/** Moves the game in and out of local storage, which may be blocked or full: then nothing is saved. */
import { shortSeed } from '../engine/game.ts'
import { word } from '../engine/random.ts'
import { decode, encode } from '../engine/save.ts'
import { newSession, type Session } from '../engine/session.ts'
import type { AppStore } from './store.ts'

/**
 * The page shares its origin with other games, so the key names this one. Beside the other versions
 * the game has a save of its own.
 */
export const keyFor = (search: string): string =>
  search.startsWith('?compare') ? 'react-2048-compare' : 'react-2048'
export const KEY = keyFor(location.search)
/** A save this version cannot read is put aside here before anything overwrites it. */
export const UNREADABLE = `${KEY}-unreadable`
/** While the solver plays, saving every move would only cost time. */
const AUTO_SAVE_MS = 1000

export const load = (chance = Math.random()): Session => {
  try {
    const text = localStorage.getItem(KEY)
    const session = text ? decode(text) : undefined
    if (session) return session
    if (text) localStorage.setItem(UNREADABLE, text)
  } catch {
    // Play without saving.
  }
  return newSession(shortSeed(word(Math.floor(chance * Number.MAX_SAFE_INTEGER))))
}

export const persist = (store: AppStore): void => {
  let saved = store.getState().game.session
  let savedAt = 0
  let every = AUTO_SAVE_MS
  const save = (): void => {
    const { session } = store.getState().game
    if (session === saved) return
    const start = performance.now()
    saved = session
    try {
      localStorage.setItem(KEY, encode(session))
    } catch {
      // Play on without saving.
    }
    savedAt = performance.now()
    // Saving a huge board takes long, so it then happens less often.
    every = Math.max(AUTO_SAVE_MS, 50 * (savedAt - start))
  }
  store.subscribe(() => {
    if (!store.getState().game.auto || performance.now() - savedAt >= every) save()
  })
  document.addEventListener('visibilitychange', save)
}
