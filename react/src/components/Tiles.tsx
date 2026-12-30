import { memo } from 'react'
import { useAppSelector } from '../store/store.ts'
import { tileColours, variables } from '../theme.ts'
import { Digits } from './Digits.tsx'

type Look = 'ghost' | 'merged' | 'fresh' | 'resting'

type TileProps = Readonly<{ exponent: number; column: number; row: number; look: Look }>

const Tile = memo(({ exponent, column, row, look }: TileProps) => {
  const { fill, ink, rim } = tileColours(exponent)
  return (
    <div className="tile" style={variables({ '--column': column, '--row': row })}>
      <div
        className={`tile__face tile__face--${look}`}
        style={variables({ '--fill': fill, '--ink': ink, '--rim': rim })}
      >
        {/* One and two digits have width to spare, so they stand taller. */}
        <Digits text={String(2 ** exponent)} width={66} height={exponent < 7 ? 42 : 34} />
      </div>
    </div>
  )
})
Tile.displayName = 'Tile'

/** Real elements for boards with readable numbers; CSS animates them from move to move. */
export const Tiles = () => {
  const { side, cells, ids } = useAppSelector(({ game }) => game.session.game)
  const ghosts = useAppSelector(({ game }) => game.ghosts)
  const newFrom = useAppSelector(({ game }) => game.newFrom)
  const still = useAppSelector(({ game }) => game.auto)

  const merged = new Set(ghosts.map(({ to }) => to))
  const lookOf = (at: number): Look => {
    if (ids[at]! < newFrom) return 'resting'
    return merged.has(at) ? 'merged' : 'fresh'
  }
  const tiles = ghosts.map((ghost) => ({ ...ghost, look: 'ghost' as Look }))
  cells.forEach((exponent, to) => {
    if (exponent > 0) tiles.push({ id: ids[to]!, exponent, to, look: lookOf(to) })
  })
  // Always the same order, because moving an element in the page would restart its animation.
  tiles.sort((a, b) => a.id - b.id)

  return (
    <div className={still ? 'tiles tiles--still' : 'tiles'}>
      {Array.from(cells, (_, at) => (
        <div key={at} className="tiles__hole" />
      ))}
      {tiles.map(({ id, exponent, to, look }) => (
        <Tile
          key={id}
          exponent={exponent}
          column={to % side}
          row={Math.floor(to / side)}
          look={look}
        />
      ))}
    </div>
  )
}
