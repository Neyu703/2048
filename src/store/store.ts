import { configureStore } from '@reduxjs/toolkit'
import { useDispatch, useSelector, useStore } from 'react-redux'
import type { Session } from '../engine/session.ts'
import { gameReducer, initialState } from './game.ts'

export const createStore = (session: Session) =>
  configureStore({
    reducer: { game: gameReducer },
    preloadedState: { game: initialState(session) },
    // These checks walk through every cell of the board on every move.
    middleware: (defaults) => defaults({ serializableCheck: false, immutableCheck: false }),
    devTools: false,
  })

export type AppStore = ReturnType<typeof createStore>
export type RootState = ReturnType<AppStore['getState']>

export const useAppDispatch = useDispatch.withTypes<AppStore['dispatch']>()
export const useAppSelector = useSelector.withTypes<RootState>()
export const useAppStore = useStore.withTypes<AppStore>()
