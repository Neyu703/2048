// The offline cache of each version and of the start page; the builds fill in name, build and files.
// Each build caches its own complete set of files, so versions never mix.
const PREFIX = '__NAME__-'
const CACHE = PREFIX + '__BUILD__'
const FILES = __FILES__

addEventListener('install', (event) => {
  const fresh = FILES.map((file) => new Request(file, { cache: 'reload' }))
  event.waitUntil(caches.open(CACHE).then((cache) => cache.addAll(fresh)).then(() => skipWaiting()))
})

addEventListener('activate', (event) => {
  // The others keep their caches on the same origin: touch only our own.
  const old = (key) => key.startsWith(PREFIX) && key !== CACHE
  event.waitUntil(caches.keys().then((keys) => Promise.all(keys.filter(old).map((key) => caches.delete(key)))).then(() => clients.claim()))
})

addEventListener('fetch', (event) => {
  const { request } = event
  // A page that could not load asks past every cache.
  if (request.method !== 'GET' || request.cache === 'reload') return
  // The address of a page may carry `?compare` or `?log`.
  const found = caches.open(CACHE).then((cache) => cache.match(request, { ignoreSearch: request.mode === 'navigate' }))
  event.respondWith(found.then((hit) => hit ?? fetch(request)))
})
