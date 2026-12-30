/**
 * `pnpm solve [SIDE] [SEED] [MOVES]`: lets the solver play one run.
 * The same run in another implementation has to end with the same fingerprint.
 */
import { largest } from '../src/engine/game.ts'
import { fingerprint, solve } from '../src/engine/playout.ts'

const [side = 4, seed = 42, moves = 2000] = process.argv.slice(2).map(Number)
const start = performance.now()
const game = solve(side, seed, moves)
const ms = performance.now() - start
console.log(
  `side ${side} seed ${seed} moves ${game.moves} score ${game.score} largest ${largest(game)}`,
  `fingerprint ${fingerprint(game)} ms/move ${(ms / Math.max(1, game.moves)).toFixed(4)}`,
)
