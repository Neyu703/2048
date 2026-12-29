// Diagnostics, loaded only with `?log` in the address: a button that copies what the device did.
const entries = []
const note = (...parts) => {
  entries.push([Math.round(performance.now()), ...parts].join(' '))
  if (entries.length > 600) entries.shift()
}

for (const level of ['warn', 'error']) {
  const original = console[level]
  console[level] = (...args) => { note(level, ...args); original.apply(console, args) }
}
addEventListener('error', (event) => note('uncaught', event.message))
addEventListener('unhandledrejection', (event) => note('rejected', event.reason))
for (const type of ['pointerdown', 'pointerup', 'pointercancel']) {
  addEventListener(type, (event) => note(type, Math.round(event.clientX), Math.round(event.clientY)), true)
}
for (const type of ['resize', 'visibilitychange']) addEventListener(type, () => note(type, innerWidth, innerHeight), true)

// Per animation frame: gap since the previous one and time spent drawing.
const request = window.requestAnimationFrame.bind(window)
let last = 0
window.requestAnimationFrame = (callback) => request((time) => {
  const start = performance.now()
  callback(time)
  note('frame', `gap=${Math.round(time - last)}`, `draw=${(performance.now() - start).toFixed(1)}`)
  last = time
})

const report = () => [
  navigator.userAgent,
  `screen ${innerWidth}x${innerHeight} @${devicePixelRatio}`,
  `webgpu ${'GPU' in window}`,
  `save ${localStorage.getItem('blood-2048')}`,
  ...entries,
].join('\n')

const button = document.createElement('button')
button.textContent = 'Copy log'
button.style.cssText = 'position:fixed;left:50%;bottom:calc(8px + env(safe-area-inset-bottom));transform:translateX(-50%);min-height:44px;padding:0 20px;border:1px solid #bfa9a6;border-radius:8px;background:#2a1f21;color:#f5ece8;font:16px system-ui'
button.onclick = async () => {
  try {
    await navigator.clipboard.writeText(report())
    button.textContent = 'Copied'
  } catch {
    button.textContent = 'Copy failed'
  }
  setTimeout(() => { button.textContent = 'Copy log' }, 2000)
}
document.body.append(button)
