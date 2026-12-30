import { useEffect, useRef } from 'react'
import { toggleSpeed, useFrames, useKeyboard, useSwipes } from '../controls.ts'
import { DIRECTIONS, statusOf } from '../engine/game.ts'
import { bestOf } from '../engine/session.ts'
import { sizeLabel } from '../size.ts'
import { autoToggled, moved, restarted, setupToggled, turboToggled, undone } from '../store/game.ts'
import { useAppDispatch, useAppSelector, useAppStore } from '../store/store.ts'
import { variables } from '../theme.ts'
import { Board } from './Board.tsx'
import { Button } from './Button.tsx'
import { Digits } from './Digits.tsx'
import { HEADLINES } from './EndScreen.tsx'
import { Figures } from './Figures.tsx'

const Title = () => {
  const store = useAppStore()
  const shown = useAppSelector(({ game }) => game.speed !== undefined)
  return (
    <h1 className="title">
      <button
        type="button"
        aria-label="2048. Performance figures"
        aria-pressed={shown}
        onClick={() => toggleSpeed(store)}
      >
        <Digits text="2048" />
      </button>
    </h1>
  )
}

const Score = ({ label, value }: Readonly<{ label: string; value: number }>) => (
  <div className="score">
    <dt>{label}</dt>
    <dd>
      <span className="spoken">{value}</span>
      <Digits text={String(value)} />
    </dd>
  </div>
)

const Actions = () => {
  const dispatch = useAppDispatch()
  const { game, previous } = useAppSelector((state) => state.game.session)
  const auto = useAppSelector((state) => state.game.auto)
  const turbo = useAppSelector((state) => state.game.turbo)
  const setup = useAppSelector((state) => state.game.setup !== undefined)
  const status = statusOf(game)
  const sizeButton = useRef<HTMLButtonElement>(null)
  const wasOpen = useRef(false)
  // The dialog took the focus and has just disappeared.
  useEffect(() => {
    if (wasOpen.current && !setup) sizeButton.current?.focus()
    wasOpen.current = setup
  }, [setup])

  return (
    <div className="actions">
      {!setup && status === 'playing' && (
        <>
          <Button name="New game" onPress={() => dispatch(restarted())}>
            New
          </Button>
          {/* The solver has nothing to undo while it plays. */}
          {auto ? (
            <Button
              look={turbo ? 'loud' : 'quiet'}
              pressed={turbo}
              onPress={() => dispatch(turboToggled())}
            >
              Turbo
            </Button>
          ) : (
            <Button disabled={!previous} onPress={() => dispatch(undone())}>
              Undo
            </Button>
          )}
        </>
      )}
      {!setup && status !== 'over' && (
        <div className="actions__auto">
          <Button
            name="Let the solver play"
            look={auto ? 'loud' : 'quiet'}
            pressed={auto}
            onPress={() => dispatch(autoToggled())}
          >
            {auto ? 'Stop' : 'Auto'}
          </Button>
        </div>
      )}
      {!setup && (
        <div
          className="actions__size"
          style={variables({ '--length': sizeLabel(game.side).length })}
        >
          <Button
            ref={sizeButton}
            name="Board size and seed"
            onPress={() => dispatch(setupToggled())}
          >
            {sizeLabel(game.side)}
          </Button>
        </div>
      )}
    </div>
  )
}

const Note = () => {
  const speed = useAppSelector(({ game }) => game.speed)
  const untouched = useAppSelector(
    ({ game }) => game.session.game.score === 0 && !game.session.previous && !game.setup,
  )
  return (
    <div className="note">
      {speed ? <Figures {...speed} /> : untouched && <p className="note__hint">Swipe to move</p>}
    </div>
  )
}

/** Says what a move did, and offers moves as buttons: swipes do not reach the page in VoiceOver. */
const Spoken = () => {
  const dispatch = useAppDispatch()
  const { game, previous } = useAppSelector((state) => state.game.session)
  const auto = useAppSelector((state) => state.game.auto)
  const status = statusOf(game)
  const headline = status === 'playing' ? '' : `${HEADLINES[status]}. `
  return (
    <div className="spoken">
      <p id="status" role="status">
        {!auto && previous && `${headline}Score ${game.score}`}
      </p>
      {DIRECTIONS.map((direction) => (
        <button
          key={direction}
          type="button"
          tabIndex={-1}
          onClick={() => dispatch(moved(direction))}
        >
          Move {direction}
        </button>
      ))}
    </div>
  )
}

export const App = () => {
  useKeyboard()
  useSwipes()
  useFrames()
  const session = useAppSelector(({ game }) => game.session)
  return (
    <main className="game">
      <Title />
      <dl className="scores">
        <Score label="Score" value={session.game.score} />
        <Score label="Best" value={bestOf(session)} />
      </dl>
      <Board />
      <Actions />
      <Note />
      <Spoken />
    </main>
  )
}
