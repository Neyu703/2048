// Keeps the start page for playing offline. Each version has a worker of its own for its folder.
// The deployment fills in its commit, so every deployment brings a fresh copy.
const PREFIX = '2048-start-'
const CACHE = PREFIX + '__BUILD__'
const FILES = ['./', 'compare/', 'manifest.webmanifest', 'icon-180.png', 'icon-192.png', 'rust/icon-512.png', 'blood/icon-512.png', 'react/icon-512.png']

addEventListener('install', (event) => {
  const fresh = FILES.map((file) => new Request(file, { cache: 'reload' }))
  event.waitUntil(caches.open(CACHE).then((cache) => cache.addAll(fresh)).then(() => skipWaiting()))
})

addEventListener('activate', (event) => {
  // The three versions keep their caches on the same origin: touch only our own.
  const old = (key) => key.startsWith(PREFIX) && key !== CACHE
  event.waitUntil(caches.keys().then((keys) => Promise.all(keys.filter(old).map((key) => caches.delete(key)))).then(() => clients.claim()))
})

addEventListener('fetch', (event) => {
  const { request } = event
  if (request.method !== 'GET') return
  const found = caches.open(CACHE).then((cache) => cache.match(request, { ignoreSearch: request.mode === 'navigate' }))
  event.respondWith(found.then((hit) => hit ?? fetch(request)))
})
