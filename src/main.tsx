import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { Provider } from 'react-redux'
import { App } from './components/App.tsx'
import { load, persist } from './store/persist.ts'
import { createStore } from './store/store.ts'
import './styles/main.scss'
import { keepFresh } from './update.ts'

const store = createStore(load())
const first = store.getState().game.session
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
void keepFresh(() => store.getState().game.session !== first)
