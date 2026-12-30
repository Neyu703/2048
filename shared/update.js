// Makes a version work offline and picks up new ones. Reloads only while nobody is looking or before
// the first move; the game saves itself when the page goes out of sight.
const { serviceWorker } = navigator
let touched = false
let ready = false

const reloadIfIdle = () => {
  if (ready && (document.visibilityState === 'hidden' || !touched)) location.reload()
}

if (serviceWorker) {
  for (const type of ['pointerdown', 'keydown']) {
    addEventListener(type, () => { touched = true }, { capture: true, once: true })
  }
  // The first worker of a new visitor is not an update.
  if (serviceWorker.controller) {
    serviceWorker.addEventListener('controllerchange', () => {
      ready = true
      reloadIfIdle()
    })
  }
  try {
    // Beside the page, wherever this script is.
    const registration = await serviceWorker.register(new URL('sw.js', location.href), { updateViaCache: 'none' })
    // Being offline is normal here, so a failed request is no error.
    const look = () => registration.update().catch(() => undefined)
    // Registering a known worker does not look for a new one by itself.
    look()
    // A home screen app may stay open for days, so it asks again whenever it comes back.
    document.addEventListener('visibilitychange', () => {
      reloadIfIdle()
      if (document.visibilityState === 'visible') look()
    })
  } catch {
    // Not allowed here: the game still works online.
  }
}

export {}
