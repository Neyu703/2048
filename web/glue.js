// The only hand-written JavaScript: what Blood's browser host does not offer yet.
const STORE = 'blood-2048'
const LIMIT = 1024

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

// The host keeps its Wasm instance private; wrap it to move the save string in and out of storage.
const instantiate = WebAssembly.instantiate
WebAssembly.instantiate = async (bytes, imports) => {
  const { module, instance } = await instantiate(bytes, imports)
  const wasm = instance.exports
  let buffer = 0
  let started = false
  const view = () => new Uint8Array(wasm.memory.buffer, buffer, LIMIT)
  const exports = {
    ...wasm,
    open_surface(...args) {
      const handle = wasm.open_surface(...args)
      buffer = wasm.blood_alloc(LIMIT, 1)
      try {
        const saved = new TextEncoder().encode(localStorage.getItem(STORE) ?? '')
        if (saved.length && saved.length <= LIMIT) {
          view().set(saved)
          wasm.load_game(handle, buffer, saved.length)
        }
      } catch { /* storage is blocked: play without saving */ }
      return handle
    },
    step_surface(handle, ...args) {
      const result = wasm.step_surface(handle, ...args)
      // The game is up, so a later stale page may reload itself again.
      if (!started) try { sessionStorage.removeItem('blood-2048-retry'); started = true } catch { /* as above */ }
      const length = wasm.save_game(handle, buffer, LIMIT)
      if (length) try { localStorage.setItem(STORE, new TextDecoder().decode(view().slice(0, length))) } catch { /* as above */ }
      return result
    },
  }
  return { module, instance: { exports } }
}

if (new URLSearchParams(location.search).has('log')) await import('./log.js')
// `recover` belongs to the page: a module that is gone must not leave it on "Loading".
await import('./host.js').catch(recover)
