// The only hand-written JavaScript: what Blood's browser host does not offer yet.
import { keepFresh } from './update.js'

// Beside the other versions the game has a save of its own.
const STORE = location.search.startsWith('?compare') ? 'blood-2048-compare' : 'blood-2048'
// A save this build cannot read is put aside here before anything overwrites it.
const UNREADABLE = 'blood-2048-unreadable'
// While the solver plays, saving every move would only cost time.
const AUTO_SAVE_MS = 1000
const CALM_MS = 250
// How long the solver thinks between two frames in turbo mode: two frames of most displays, less what
// drawing needs.
const TURBO_MS = 30
// Long enough for a clock that some browsers round to a millisecond.
const ENGINE_MS = 40
const ENGINE_MOVES = 5000
const AUTO = 1
const FIGURES = 2
const TURBO = 8
const build = new URL('.', import.meta.url).pathname.split('/').at(-2)
const $ = (id) => document.getElementById(id)
const [surface, size, seed, plain, board, said] = ['surface', 'size', 'seed', 'plain', 'board', 'said'].map($)
const calm = matchMedia('(prefers-reduced-motion: reduce)')
const now = () => performance.now()
const us = (ms) => Math.max(0, Math.round(ms * 1000))
// Ask the browser not to evict the save; a refusal changes nothing.
navigator.storage?.persist?.().catch(() => {})

// The host's WebGPU path copies its canvas into a 2D one and broke rendering on an iPhone. Canvas 2D works there.
Object.defineProperty(navigator, 'gpu', { value: undefined })

/** Types a key into the game as if it had the focus; '\0' only makes it draw. */
const press = (key, init) => surface.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...init }))

// The host forwards single characters only, so the arrow keys arrive in Blood as WASD.
const arrows = { ArrowUp: 'w', ArrowLeft: 'a', ArrowDown: 's', ArrowRight: 'd' }
addEventListener('keydown', (event) => {
  const key = arrows[event.key]
  if (event.altKey || event.ctrlKey || event.metaKey) return
  if (event.target === size || event.target === seed) {
    const wanted = { Enter: '\r', Escape: 'Escape', ...(event.target === size && arrows) }[event.key]
    event.stopImmediatePropagation()
    if (!wanted) return
    event.preventDefault()
    press(wanted)
  } else if (key) {
    event.preventDefault()
    event.stopImmediatePropagation()
    event.target.dispatchEvent(new KeyboardEvent('keydown', { key, repeat: event.repeat, bubbles: true, cancelable: true }))
  }
}, true)
// Swipes do not reach the page while VoiceOver is on, so it gets buttons instead.
for (const button of document.querySelectorAll('[data-key]')) button.onclick = () => press(button.dataset.key)

/** Everything around the running module `wasm`, whose game is `handle`. */
const attach = (wasm, handle) => {
  const numbers = wasm.blood_alloc(11 * 8, 8)
  const read = (count) => [...new Float64Array(wasm.memory.buffer, numbers, count)]
  // Memory that grows on demand; views on it only live until the next call.
  const room = { at: 0, length: 0 }
  const reserve = (length) => {
    if (length > room.length) {
      if (room.at) wasm.blood_free(room.at, room.length)
      room.at = wasm.blood_alloc(length, 16)
      room.length = length
    }
    return room.at
  }
  const bytes = (length) => new Uint8Array(wasm.memory.buffer, room.at, length)
  const text = (length) => new TextDecoder().decode(bytes(length))

  let writable = true
  let nextSave = 0
  const save = () => {
    const length = writable && wasm.save_size(handle)
    if (!length) return false
    const start = now()
    const used = wasm.save_game(handle, reserve(length), length)
    try { localStorage.setItem(STORE, text(used)) } catch { /* storage is blocked or full: play without saving */ }
    // Saving a huge board takes long, so it then happens less often.
    nextSave = now() + Math.max(AUTO_SAVE_MS, 50 * (now() - start))
    return true
  }
  const load = () => {
    let saved = ''
    try { saved = localStorage.getItem(STORE) ?? '' } catch { /* as above */ }
    if (!saved) return
    const data = new TextEncoder().encode(saved)
    reserve(data.length)
    bytes(data.length).set(data)
    if (wasm.load_game(handle, room.at, data.length)) return
    writable = false
    try {
      localStorage.setItem(UNREADABLE, saved)
      writable = true
    } catch { /* no room to keep it: then nothing may overwrite it either */ }
  }

  const describe = () => {
    const length = wasm.describe_game(handle, reserve(4096), 4096)
    const [spoken, seen] = text(length).split('\n')
    said.textContent = spoken
    board.ariaLabel = seen
  }

  const place = (element, [x, y, w, h]) => {
    Object.assign(element.style, { left: `${x}px`, top: `${y}px`, width: `${w}px`, height: `${h}px` })
  }
  /** Lays the page's slider and seed field over their painted counterparts. */
  const showDialog = () => {
    const open = wasm.read_dialog(handle, numbers, 11) !== 0
    const opened = open && size.hidden
    const closed = !open && !size.hidden
    size.hidden = seed.hidden = !open
    // The dialog takes the focus and gives it back.
    if (closed) surface.focus({ preventScroll: true })
    if (!open) return
    const values = read(11)
    place(size, values.slice(0, 4))
    place(seed, values.slice(4, 8))
    size.value = values[8]
    size.ariaValueText = `${values[9]} by ${values[9]}`
    if (opened) seed.value = ''
    if (Number(seed.value) !== values[10]) seed.value = values[10] || ''
    if (opened) size.focus({ preventScroll: true })
  }

  const context = plain.getContext('2d')
  /** Boards of small tiles are an image that Blood paints pixel by pixel. */
  const showBoard = () => {
    const density = Math.min(3, Math.max(1, devicePixelRatio))
    const width = wasm.fit_board(handle, density, numbers, 4)
    plain.hidden = !width
    if (!width) return
    const [x, y, side] = read(4)
    if (plain.width !== width) plain.width = plain.height = width
    if (!wasm.paint_board(handle, BigInt(Math.round(now() * 1e6)), reserve(width * width * 4), width * width)) return
    // Whole pixels where cells have some, so that all gaps look the same.
    const shown = width / density > side * 0.9 ? width / density : side
    const edge = (side - shown) / 2
    place(plain, [surface.offsetLeft + x, surface.offsetTop + y, side, side])
    plain.style.padding = `${edge}px`
    context.putImageData(new ImageData(new Uint8ClampedArray(wasm.memory.buffer, room.at, width * width * 4), width, width), 0, 0)
  }

  /** Times the rules on this device, once each time the figures are switched on. */
  const measure = () => {
    const start = now()
    let moves = 0
    while (now() - start < ENGINE_MS) {
      wasm.play_out(moves, ENGINE_MOVES)
      moves += ENGINE_MOVES
    }
    wasm.note_engine(handle, Math.round(moves * 1000 / (now() - start)))
  }

  size.oninput = () => { wasm.set_step(handle, Number(size.value)); press('\0') }
  seed.oninput = () => {
    seed.value = seed.value.replace(/\D/g, '')
    wasm.set_seed(handle, Number(seed.value))
    press('\0')
  }
  document.addEventListener('visibilitychange', () => {
    // A frame rate window never spans the time the page was out of sight.
    if (document.visibilityState === 'visible') wasm.reset_meter(handle)
    else save()
  })

  let state = 0
  let vsync = 0
  let thought = -Infinity
  /** When turbo mode was switched on, and the moves made since. */
  let turbo
  // The host times a frame when its callback starts; the figures want the vsync time.
  const frame = window.requestAnimationFrame.bind(window)
  window.requestAnimationFrame = (callback) => frame((time) => {
    // The host can ask for several callbacks per frame, but the solver takes one turn.
    if (state & AUTO && time !== thought && !(calm.matches && !(state & TURBO) && time - thought < CALM_MS)) {
      const start = now()
      let moves = 0
      while (wasm.think(handle)) {
        moves++
        if (!(state & TURBO) || now() - start >= TURBO_MS) break
      }
      if (moves) {
        wasm.note_thought(handle, us(now() - start), moves)
        thought = time
      }
      if (state & TURBO) {
        turbo ??= { since: start, moves: 0 }
        turbo.moves += moves
        wasm.note_pace(handle, Math.round(turbo.moves * 1000 / Math.max(1, now() - turbo.since)))
      }
    }
    const start = now()
    vsync = time
    try { callback(time) } finally { vsync = 0 }
    wasm.note_draw(handle, us(now() - start))
  })

  wasm.seed_game(handle, crypto.getRandomValues(new BigUint64Array(1))[0])
  load()
  keepFresh(() => wasm.is_sliding(handle) !== 0, save)
  return {
    before: () => { if (vsync) wasm.stamp_frame(handle, BigInt(Math.round(vsync * 1e6))) },
    after: () => {
      const last = state
      state = wasm.game_state(handle)
      if (state & FIGURES && !(last & FIGURES)) measure()
      if (!(state & TURBO)) {
        // The last pace stays to be read until the solver goes on without turbo mode.
        if (turbo && state & AUTO) wasm.note_pace(handle, 0)
        turbo = undefined
      }
      showBoard()
      showDialog()
      const auto = (state & AUTO) !== 0
      const changed = (!auto || now() >= nextSave) && save()
      if ((changed && !auto) || !said.textContent) describe()
    },
  }
}

// The host keeps its Wasm instance private; wrap the calls around which the page has work to do.
const instantiate = WebAssembly.instantiate
WebAssembly.instantiate = async (bytes, imports) => {
  const { module, instance } = await instantiate(bytes, imports)
  const wasm = instance.exports
  let page
  const exports = {
    ...wasm,
    open_surface(...args) {
      const handle = wasm.open_surface(...args)
      wasm.set_build(handle, parseInt(build, 16))
      page = attach(wasm, handle)
      return handle
    },
    step_surface(...args) {
      page.before()
      const result = wasm.step_surface(...args)
      page.after()
      // The game is up, so a later stale page may reload itself again.
      if ($('loading')) {
        $('loading').remove()
        try { sessionStorage.removeItem('blood-2048-retry') } catch { /* as above */ }
      }
      return result
    },
  }
  return { module, instance: { exports } }
}

if (new URLSearchParams(location.search).has('log')) await import(`./log.js?key=${STORE}&build=${build}`)
// `recover` belongs to the page: a module that is gone must not leave it on "Loading".
await import('./host.js').catch(recover)
