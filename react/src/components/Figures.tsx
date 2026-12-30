import { compact, perSecond } from '../engine/meter.ts'
import type { Speed } from '../store/game.ts'

export const Figures = ({ engine, solver, pace, figures }: Speed) => {
  const solving = (): readonly [string, string] => {
    if (pace !== undefined) return ['Turbo', perSecond(pace)]
    return solver === undefined
      ? ['Moves/s', compact(engine)]
      : ['Solver', `${solver.toFixed(2)} ms`]
  }
  const rows: ReadonlyArray<readonly [string, string]> = [
    ['FPS', figures.fps],
    ['Average', figures.average],
    ['1% low', figures.low],
    ['Worst', figures.worst],
    ['Draw', figures.draw],
    solving(),
  ]
  return (
    <dl className="figures">
      {rows.map(([label, value]) => (
        <div key={label}>
          <dt>{label}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  )
}
