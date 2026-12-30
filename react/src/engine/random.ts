/** SplitMix64 in halves of 32 bits, because BigInt is far too slow for a million cells. */

/** An unsigned 64-bit number. */
export type Word = Readonly<{ hi: number; lo: number }>

const TWO_32 = 4294967296

/** Upper half of the 64-bit product of two unsigned 32-bit numbers, from whole 32-bit steps. */
const upper = (a: number, b: number): number => {
  const aHi = a >>> 16
  const aLo = a & 0xffff
  const bHi = b >>> 16
  const bLo = b & 0xffff
  const middle = (Math.imul(aHi, bLo) + (Math.imul(aLo, bLo) >>> 16)) >>> 0
  const carry = (Math.imul(aLo, bHi) + (middle & 0xffff)) >>> 0
  return (Math.imul(aHi, bHi) + (middle >>> 16) + (carry >>> 16)) >>> 0
}

const add = (a: Word, bHi: number, bLo: number): Word => {
  const lo = a.lo + bLo
  return { hi: (a.hi + bHi + (lo >= TWO_32 ? 1 : 0)) >>> 0, lo: lo >>> 0 }
}

const multiply = (a: Word, bHi: number, bLo: number): Word => ({
  hi: (upper(a.lo, bLo) + Math.imul(a.hi, bLo) + Math.imul(a.lo, bHi)) >>> 0,
  lo: Math.imul(a.lo, bLo) >>> 0,
})

/** `a ^ (a >> by)` for `by` below 32. */
const fold = (a: Word, by: number): Word => ({
  hi: (a.hi ^ (a.hi >>> by)) >>> 0,
  lo: (a.lo ^ ((a.lo >>> by) | (a.hi << (32 - by)))) >>> 0,
})

export const word = (value: number): Word => ({ hi: Math.floor(value / TWO_32), lo: value >>> 0 })

export const xor = (a: Word, b: Word): Word => ({
  hi: (a.hi ^ b.hi) >>> 0,
  lo: (a.lo ^ b.lo) >>> 0,
})

export const mix = (seed: Word): Word => {
  const a = add(seed, 0x9e3779b9, 0x7f4a7c15)
  const b = multiply(fold(a, 30), 0xbf58476d, 0x1ce4e5b9)
  const c = multiply(fold(b, 27), 0x94d049bb, 0x133111eb)
  return fold(c, 31)
}

/**
 * `value % divisor`, many times faster where whole numbers do not fit 32 bits. Exact below 2 ** 52,
 * where a quotient is never close enough to the next whole number to be rounded to it.
 */
const remainder = (value: number, divisor: number): number =>
  value - Math.floor(value / divisor) * divisor

const remainderOf = (hi: number, lo: number, divisor: number): number =>
  remainder((hi % divisor) * remainder(TWO_32, divisor) + (lo % divisor), divisor)

/** Remainder for divisors up to about two million; beyond that doubles lose digits. */
export const modulo = ({ hi, lo }: Word, divisor: number): number => remainderOf(hi, lo, divisor)

/** Rolls numbers below a divisor one after the other, without a new object for each. */
export type Dice = Readonly<{ roll: (below: number) => number; seed: () => Word }>

/** The same numbers as `modulo(mix(...), below)` over and over, for a million tiles at a time. */
export const createDice = (seed: Word): Dice => {
  // An array keeps the halves as plain numbers of 32 bits; variables would become objects.
  const state = Uint32Array.of(seed.hi, seed.lo)
  /** Exclusive or with itself shifted right by `by`, then times a factor. */
  const scramble = (by: number, factorHi: number, factorLo: number): void => {
    const hi = state[0]!
    const foldedHi = hi ^ (hi >>> by)
    const foldedLo = state[1]! ^ ((state[1]! >>> by) | (hi << (32 - by)))
    const mixed = Math.imul(foldedHi, factorLo) + Math.imul(foldedLo, factorHi)
    state[0] = upper(foldedLo, factorLo) + mixed
    state[1] = Math.imul(foldedLo, factorLo)
  }
  const roll = (below: number): number => {
    const lo = state[1]!
    state[1] = lo + 0x7f4a7c15
    state[0] = state[0]! + 0x9e3779b9 + (state[1]! < lo ? 1 : 0)
    scramble(30, 0xbf58476d, 0x1ce4e5b9)
    scramble(27, 0x94d049bb, 0x133111eb)
    const hi = state[0]!
    state[1] = state[1]! ^ ((state[1]! >>> 31) | (hi << 1))
    state[0] = hi ^ (hi >>> 31)
    return remainderOf(state[0]!, state[1]!, below)
  }
  return { roll, seed: () => ({ hi: state[0]!, lo: state[1]! }) }
}

export const toBigInt = (a: Word): bigint => (BigInt(a.hi) << 32n) | BigInt(a.lo)

export const fromBigInt = (value: bigint): Word => ({
  hi: Number(value >> 32n),
  lo: Number(value & 0xffffffffn),
})
