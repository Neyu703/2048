import type { Status } from '../engine/game.ts'
import { keptGoing, restarted, undone } from '../store/game.ts'
import { useAppDispatch, useAppSelector } from '../store/store.ts'
import { Button } from './Button.tsx'

export const HEADLINES: Readonly<Record<Exclude<Status, 'playing'>, string>> = {
  won: 'You made 2048',
  over: 'No moves left',
}

type Props = Readonly<{ status: keyof typeof HEADLINES }>

export const EndScreen = ({ status }: Props) => {
  const dispatch = useAppDispatch()
  const { score, moves, seed } = useAppSelector(({ game }) => game.session.game)
  const undoable = useAppSelector(({ game }) => game.session.previous !== undefined)
  const won = status === 'won'
  return (
    <div className="end">
      <h2 className="end__title">{HEADLINES[status]}</h2>
      <p className="end__run">
        Score {score} in {moves} moves
        <br />
        Seed {seed}
      </p>
      <div className="end__choices">
        {won && (
          <Button look="loud" onPress={() => dispatch(keptGoing())}>
            Keep going
          </Button>
        )}
        <Button name="New game" look={won ? 'solid' : 'loud'} onPress={() => dispatch(restarted())}>
          New
        </Button>
        {!won && (
          <Button look="solid" disabled={!undoable} onPress={() => dispatch(undone())}>
            Undo
          </Button>
        )}
      </div>
    </div>
  )
}
