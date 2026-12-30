// Diagnostics, loaded only with `?log` in the address: a button that sends a one-screen report.
// The same file serves all three versions of the game; the address names the save and the build.
const { key: STORE, build } = Object.fromEntries(new URL(import.meta.url).searchParams)
const BUCKETS = 500 // one per millisecond; anything longer lands in the last one
const gaps = new Uint32Array(BUCKETS * 10) // tenths, so the rates match the game's own display
const draws = new Uint32Array(BUCKETS)
const swipes = []
const slow = []
const problems = new Map()
const totals = { swipes: 0, moves: 0, frames: 0, slow: 0, gap: 0, draw: 0 }
let swipe = null

const keep = (list, entry, limit) => {
  list.push(entry)
  if (list.length > limit) list.shift()
}
const problem = (...parts) => {
  const text = parts.map(String).join(' ')
  const count = (problems.get(text) ?? 0) + 1
  problems.delete(text)
  problems.set(text, count)
  if (problems.size > 10) problems.delete(problems.keys().next().value)
}
for (const level of ['warn', 'error']) {
  const original = console[level]
  console[level] = (...args) => { problem(level, ...args); original.apply(console, args) }
}
addEventListener('error', (event) => problem('uncaught', event.message))
addEventListener('unhandledrejection', (event) => problem('rejected', event.reason))

// A move is a save whose board differs from the one before.
const cells = (save) => save?.split(';')[2]?.split(',').slice(3).join()
let board = cells(localStorage.getItem(STORE))
const setItem = Storage.prototype.setItem
Storage.prototype.setItem = function (key, value) {
  setItem.call(this, key, value)
  if (key !== STORE || cells(value) === board) return
  const dealt = board === undefined
  board = cells(value)
  // The first board of a fresh install is not a move.
  if (dealt) return
  totals.moves++
  if (swipe && !swipe.delay) swipe.moved = true
}

addEventListener('pointerdown', (event) => {
  // A tap on the report button is not part of the game.
  if (event.target === button) return void (swipe = null)
  swipe = { x: event.clientX, y: event.clientY, start: performance.now(), dir: 'none', distance: 0, duration: 0, frames: 0, worst: 0, delay: 0 }
}, true)
for (const type of ['pointerup', 'pointercancel']) {
  addEventListener(type, (event) => {
    if (!swipe || swipe.duration) return
    const dx = event.clientX - swipe.x
    const dy = event.clientY - swipe.y
    swipe.distance = Math.round(Math.hypot(dx, dy))
    swipe.duration = Math.round(performance.now() - swipe.start)
    // Same threshold as the game.
    if (Math.max(Math.abs(dx), Math.abs(dy)) >= 20) {
      swipe.dir = Math.abs(dx) > Math.abs(dy) ? (dx < 0 ? 'left' : 'right') : (dy < 0 ? 'up' : 'down')
      totals.swipes++
    }
    keep(swipes, swipe, 15)
  }, true)
}

// A gap only counts while an animation runs: a frame requested by a frame, not the pause before a new one.
const request = window.requestAnimationFrame.bind(window)
const cancel = window.cancelAnimationFrame.bind(window)
let inFrame = false
let carried = false
let pending = false
let last = 0
window.requestAnimationFrame = (callback) => {
  const chained = inFrame || carried
  carried = false
  pending = chained
  return request((time) => {
    pending = false
    const start = performance.now()
    inFrame = true
    try { callback(time) } finally { inFrame = false }
    const end = performance.now()
    const exact = chained ? Math.max(0, time - last) : 0
    const gap = Math.round(exact)
    const draw = end - start
    last = time
    totals.frames++
    totals.draw = Math.max(totals.draw, draw)
    draws[Math.min(BUCKETS - 1, Math.round(draw))]++
    if (chained) {
      totals.gap = Math.max(totals.gap, gap)
      gaps[Math.min(gaps.length - 1, Math.round(exact * 10))]++
    }
    if (gap > 34 || draw > 8) {
      totals.slow++
      keep(slow, `slow @${(start / 1000).toFixed(1)}s gap ${gap} draw ${draw.toFixed(1)}`, 5)
    }
    // With the frame rate on, frames never stop: a swipe only owns those around its own slide.
    if (swipe && (!swipe.duration || start - swipe.start < swipe.duration + 500)) {
      swipe.frames++
      swipe.worst = Math.max(swipe.worst, gap)
      if (swipe.moved && !swipe.delay) swipe.delay = Math.round(end - swipe.start)
    }
  })
}
window.cancelAnimationFrame = (id) => {
  carried = pending
  cancel(id)
}

const percentile = (buckets, share) => {
  const rank = Math.ceil(buckets.reduce((sum, count) => sum + count, 0) * share)
  let seen = 0
  return buckets.findIndex((count) => (seen += count) >= rank)
}
const average = (buckets) => buckets.reduce((sum, count, ms) => sum + count * ms, 0) / (buckets.reduce((sum, count) => sum + count, 0) || 1)
const report = () => {
  const canvases = document.querySelectorAll('canvas:not([hidden])').length
  return [
    `${STORE} build ${build} · ${canvases} canvases · ${Math.round(performance.now() / 1000)}s`,
    navigator.userAgent,
    `viewport ${innerWidth}x${innerHeight} @${devicePixelRatio}`,
    // Boards can have a million cells.
    `save ${localStorage.getItem(STORE)?.slice(0, 300)}`,
    `swipes ${totals.swipes} moves ${totals.moves} frames ${totals.frames} slow ${totals.slow}`,
    `gap avg ${(average(gaps) / 10).toFixed(1)} med ${percentile(gaps, 0.5) / 10} max ${totals.gap} · draw med ${percentile(draws, 0.5)} max ${totals.draw.toFixed(1)} (ms)`,
    `1% low ${Math.round(10000 / percentile(gaps, 0.99)) || '-'} fps`,
    'dir px/ms delay frames worst-gap',
    ...swipes.map((s) => `${s.dir} ${s.distance}/${s.duration} ${s.delay || '-'} ${s.frames} ${s.worst}`),
    ...slow,
    ...[...problems].map(([text, count]) => (count > 1 ? `${text} x${count}` : text)),
  ].join('\n')
}

const button = document.createElement('button')
const idle = navigator.share ? 'Send log' : 'Copy log'
button.textContent = idle
button.style.cssText = 'position:fixed;left:calc(8px + env(safe-area-inset-left));bottom:calc(8px + env(safe-area-inset-bottom));min-height:44px;padding:0 20px;border:1px solid #bfa9a6;border-radius:8px;background:#2a1f21;color:#f5ece8;font:16px system-ui'
const say = (text) => {
  button.textContent = text
  setTimeout(() => { button.textContent = idle }, 2000)
}
button.onclick = async () => {
  const text = report()
  try {
    if (navigator.share) {
      await navigator.share({ text })
      return say('Sent')
    }
  } catch (error) {
    if (error.name === 'AbortError') return
  }
  try {
    await navigator.clipboard.writeText(text)
    say('Copied')
  } catch {
    say('Copy failed')
  }
}
document.body.append(button)
