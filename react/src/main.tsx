import logUrl from '../../shared/log.js?url&no-inline'
import '../../shared/update.js'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { Provider } from 'react-redux'
import { App } from './components/App.tsx'
import { toggleSpeed } from './controls.ts'
import { KEY, load, persist } from './store/persist.ts'
import { createStore } from './store/store.ts'
import './styles/main.scss'
import { BUILD } from './version.ts'

const store = createStore(load())
if (store.getState().game.session.figures) toggleSpeed(store)
persist(store)
// Ask the browser not to evict the save; a refusal changes nothing.
void navigator.storage?.persist?.().catch(() => undefined)

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <Provider store={store}>
      <App />
    </Provider>
  </StrictMode>,
)
document.getElementById('loading')?.remove()

// Diagnostics: a button that shares a one-screen report.
if (new URLSearchParams(location.search).has('log')) {
  const log = document.createElement('script')
  log.type = 'module'
  log.src = `${logUrl}?key=${KEY}&build=${BUILD}`
  document.head.append(log)
}
