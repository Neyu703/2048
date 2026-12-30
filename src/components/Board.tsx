import { countEmpty, largest, statusOf, type Game } from '../engine/game.ts'
import { useAppSelector } from '../store/store.ts'
import { variables } from '../theme.ts'
import { EndScreen } from './EndScreen.tsx'
import { PlainBoard } from './PlainBoard.tsx'
import { SetupDialog } from './SetupDialog.tsx'
import { Tiles } from './Tiles.tsx'

/** Largest board whose tiles have room for a number on a phone. */
const READABLE_SIDE = 20
/** Boards larger than this are described in one sentence instead of cell by cell. */
const SPOKEN_SIDE = 6

/** The board in words, row by row, or its key facts when that would take minutes to read. */
export const describe = (game: Game): string => {
  const { side, cells } = game
  if (side > SPOKEN_SIDE) {
    const tiles = `Largest tile ${largest(game)}, ${countEmpty(game)} cells empty.`
    return `Board, ${side} by ${side}. ${tiles}`
  }
  const rows = Array.from({ length: side }, (_, row) =>
    Array.from(cells.subarray(row * side, (row + 1) * side), (cell) =>
      cell === 0 ? 'empty' : String(2 ** cell),
    ).join(', '),
  )
  return `Board. ${rows.join('; ')}.`
}

export const Board = () => {
  const game = useAppSelector((state) => state.game.session.game)
  const auto = useAppSelector((state) => state.game.auto)
  const setup = useAppSelector((state) => state.game.setup)
  const status = statusOf(game)
  return (
    <div className="board" style={variables({ '--side': game.side })}>
      {/* While the solver plays, describing every move would only cost time. */}
      <div
        className="board__cells"
        role="img"
        aria-label={auto ? 'Board. The solver is playing.' : describe(game)}
      >
        {game.side <= READABLE_SIDE ? <Tiles /> : <PlainBoard />}
      </div>
      {!setup && status !== 'playing' && <EndScreen status={status} />}
      {setup && <SetupDialog {...setup} />}
    </div>
  )
}
