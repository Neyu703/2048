// The only hand-written JavaScript: what Blood's browser host does not offer yet.
const STORE = 'blood-2048'
// A save this build cannot read is put aside here before anything overwrites it.
const UNREADABLE = 'blood-2048-unreadable'
const build = new URL('.', import.meta.url).pathname.split('/').at(-2)
// Ask the browser not to evict the save; a refusal changes nothing.
navigator.storage?.persist?.().catch(() => {})
const LIMIT = 1024

import { keepFresh } from './update.js'

// The host forwards single characters only, so the arrow keys arrive in Blood as WASD.
const arrows = { ArrowUp: 'w', ArrowLeft: 'a', ArrowDown: 's', ArrowRight: 'd' }
addEventListener('keydown', (event) => {
  const key = arrows[event.key]
  if (!key || event.altKey || event.ctrlKey || event.metaKey) return
  event.preventDefault()
  event.stopImmediatePropagation()
  event.target.dispatchEvent(new KeyboardEvent('keydown', { key, repeat: event.repeat, bubbles: true, cancelable: true }))
}, true)

// The host's WebGPU path copies its canvas into a 2D one and broke rendering on an iPhone. Canvas 2D works there.
Object.defineProperty(navigator, 'gpu', { value: undefined })

// The host times a frame when its callback starts; the frame rate display wants the vsync time.
let vsync = 0
const frame = window.requestAnimationFrame.bind(window)
window.requestAnimationFrame = (callback) => frame((time) => {
  vsync = time
  try { callback(time) } finally { vsync = 0 }
})

// The host keeps its Wasm instance private; wrap it to move the save string in and out of storage.
const instantiate = WebAssembly.instantiate
WebAssembly.instantiate = async (bytes, imports) => {
  const { module, instance } = await instantiate(bytes, imports)
  const wasm = instance.exports
  let buffer = 0
  let started = false
  let writable = true
  let saved = false
  let game = 0
  // A frame rate window never spans the time the page was out of sight.
  addEventListener('visibilitychange', () => { if (game && document.visibilityState === 'visible') wasm.reset_meter(game) })
  const view = () => new Uint8Array(wasm.memory.buffer, buffer, LIMIT)
  const exports = {
    ...wasm,
    open_surface(...args) {
      const handle = wasm.open_surface(...args)
      game = handle
      buffer = wasm.blood_alloc(LIMIT, 1)
      wasm.set_build(handle, parseInt(build, 16))
      try {
        const text = localStorage.getItem(STORE) ?? ''
        const saved = new TextEncoder().encode(text)
        let loaded = false
        if (saved.length && saved.length <= LIMIT) {
          view().set(saved)
          loaded = wasm.load_game(handle, buffer, saved.length)
        }
        if (text && !loaded) {
          writable = false
          localStorage.setItem(UNREADABLE, text)
          writable = true
        }
      } catch { /* storage is blocked or full: play without saving */ }
      return handle
    },
    step_surface(handle, ...args) {
      if (vsync) wasm.stamp_frame(handle, BigInt(Math.round(vsync * 1e6)))
      const result = wasm.step_surface(handle, ...args)
      // The game is up, so a later stale page may reload itself again.
      if (!started) try { sessionStorage.removeItem('blood-2048-retry'); started = true } catch { /* as above */ }
      // Only input changes the save, so plain frames skip writing it out (args[1] is the event kind).
      const length = !saved || args[1] !== 0 ? wasm.save_game(handle, buffer, LIMIT) : 0
      saved = true
      if (length && writable) try { localStorage.setItem(STORE, new TextDecoder().decode(view().slice(0, length))) } catch { /* as above */ }
      return result
    },
  }
  keepFresh(build, () => game !== 0 && wasm.is_sliding(game) !== 0)
  return { module, instance: { exports } }
}

if (new URLSearchParams(location.search).has('log')) await import('./log.js')
// `recover` belongs to the page: a module that is gone must not leave it on "Loading".
await import('./host.js').catch(recover)
