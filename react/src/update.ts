/** Makes the game work offline and picks up new versions. */

/** Reloads only while nobody is looking or before the first move; the game is saved by then. */
export const keepFresh = async (touched: () => boolean): Promise<void> => {
  if (!('serviceWorker' in navigator)) return
  const { serviceWorker } = navigator
  let ready = false
  const reloadIfIdle = (): void => {
    if (ready && (document.visibilityState === 'hidden' || !touched())) location.reload()
  }
  // The first worker of a new visitor is not an update.
  if (serviceWorker.controller) {
    serviceWorker.addEventListener('controllerchange', () => {
      ready = true
      reloadIfIdle()
    })
  }
  try {
    const registration = await serviceWorker.register('sw.js', { updateViaCache: 'none' })
    // Being offline is normal here, so a failed request is no error.
    const look = (): void => void registration.update().catch(() => undefined)
    // Registering a known worker does not look for a new one by itself.
    look()
    // A home screen app may stay open for days, so it asks again whenever it comes back.
    document.addEventListener('visibilitychange', () => {
      reloadIfIdle()
      if (document.visibilityState === 'visible') look()
    })
  } catch {
    // Play without offline support.
  }
}
