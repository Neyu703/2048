/** Runs without a screen, for measuring speed and for comparing implementations. */
import { DIRECTIONS, MAX_SEED, newGame, SIDE, turn, type Game } from './game.ts'
import { fromBigInt, mix, modulo, toBigInt, word, xor } from './random.ts'
import { createSolver } from './solver.ts'

/** Plays `moves` random moves, starting a new game whenever one ends, and returns a checksum. */
export const playout = (seed: number, moves: number): bigint => {
  let choice = word(seed)
  let game = newGame(SIDE, seed)
  let checksum = word(0)
  let played = 0
  while (played < moves) {
    choice = mix(choice)
    const first = modulo(choice, 4)
    let next: Game | undefined
    for (let tried = 0; tried < 4 && !next; tried++) {
      next = turn(game, DIRECTIONS[(first + tried) % 4]!)?.game
    }
    if (next) {
      game = next
      played++
    } else {
      checksum = mix(xor(checksum, word(game.score)))
      game = newGame(SIDE, Number(toBigInt(choice) % BigInt(MAX_SEED)))
    }
  }
  return toBigInt(mix(xor(xor(checksum, word(game.score)), game.random)))
}

/** Lets the solver play a game from `seed` for at most `moves` moves. */
export const solve = (side: number, seed: number, moves: number): Game => {
  const best = createSolver()
  let game = newGame(side, seed)
  while (game.moves < moves) {
    const direction = best(game)
    const moved = direction && turn(game, direction)
    if (!moved) break
    game = moved.game
  }
  return game
}

/** One number for the whole position. Equal runs end with equal fingerprints. */
export const fingerprint = (game: Game): bigint => {
  let hash = word(0)
  for (const cell of game.cells) hash = mix(xor(hash, word(cell)))
  return toBigInt(mix(xor(xor(hash, fromBigInt(BigInt(game.score))), game.random)))
}
