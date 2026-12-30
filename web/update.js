// Makes the game work offline and keeps the home screen app on the newest deploy. iOS often
// resumes it without loading the page again, so it asks for a new version whenever it comes back.
const INTERVAL = 10 * 60 * 1000

export async function keepFresh(busy, save) {
  const workers = navigator.serviceWorker
  if (!workers) return
  let touching = false
  addEventListener('pointerdown', () => { touching = true }, true)
  for (const type of ['pointerup', 'pointercancel']) addEventListener(type, () => { touching = false }, true)
  // A finger lifted while the app was away never reports it.
  document.addEventListener('visibilitychange', () => { if (document.visibilityState === 'hidden') touching = false })

  // Without one before, this is the first visit and the page is already the newest.
  let known = workers.controller !== null
  workers.addEventListener('controllerchange', async () => {
    if (!known) return void (known = true)
    // Never mid-gesture, mid-slide or while the dialog is open.
    while (touching || busy() || !document.getElementById('size').hidden) await new Promise((resolve) => setTimeout(resolve, 200))
    save()
    location.reload()
  })
  try {
    const registration = await workers.register('../sw.js', { scope: '../', updateViaCache: 'none' })
    // Registering a known worker does not look for a newer one.
    const check = () => { if (document.visibilityState === 'visible') registration.update().catch(() => { /* offline */ }) }
    document.addEventListener('visibilitychange', check)
    addEventListener('pageshow', (event) => { if (event.persisted) check() })
    setInterval(check, INTERVAL)
    check()
  } catch { /* not allowed here: the game still works online */ }
}
