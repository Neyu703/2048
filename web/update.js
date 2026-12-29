// Keeps the home screen app on the newest deploy. iOS often resumes it without loading the page
// again, so the page asks for itself whenever it comes back. No service worker.
const GUARD = 'blood-2048-update'
const INTERVAL = 10 * 60 * 1000

/** The build the server's page names; `cache` says how to get past the browser's copy. */
const served = async (cache) => {
  const response = await fetch(location.href, { cache })
  return response.ok ? (await response.text()).match(/<base href="([0-9a-f]+)\/">/)?.[1] : undefined
}

export function keepFresh(build, busy) {
  let touching = false
  let checking = false
  addEventListener('pointerdown', () => { touching = true }, true)
  for (const type of ['pointerup', 'pointercancel']) addEventListener(type, () => { touching = false }, true)
  // Never mid-gesture or mid-slide. The game saves after every step, so nothing is left to write.
  const rest = async () => {
    while (touching || busy()) await new Promise((resolve) => setTimeout(resolve, 200))
  }
  const check = async () => {
    if (checking || document.visibilityState !== 'visible') return
    checking = true
    try {
      const latest = await served('no-store')
      // One reload per new build, so a server that keeps sending the old page cannot loop.
      if (!latest || latest === build || sessionStorage.getItem(GUARD) === latest) return
      await rest()
      // Replace the browser's copy first; only reload once that has worked.
      if (await served('reload') !== latest) return
      await rest()
      sessionStorage.setItem(GUARD, latest)
      location.reload()
    } catch { /* offline, or no storage for the guard: keep playing */ } finally {
      checking = false
    }
  }
  addEventListener('visibilitychange', () => {
    // A finger lifted while the app was away never reports it.
    if (document.visibilityState === 'hidden') touching = false
    check()
  })
  addEventListener('pageshow', (event) => { if (event.persisted) check() })
  setInterval(check, INTERVAL)
  check()
}
