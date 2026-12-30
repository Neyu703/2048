/** SplitMix64 in halves of 32 bits, because BigInt is far too slow for a million cells. */

/** An unsigned 64-bit number. */
export type Word = Readonly<{ hi: number; lo: number }>

const TWO_32 = 4294967296

/** Upper half of the 64-bit product of two unsigned 32-bit numbers. */
const upper = (a: number, b: number): number => {
  const aHi = a >>> 16
  const aLo = a & 0xffff
  const bHi = b >>> 16
  const bLo = b & 0xffff
  const middle = aHi * bLo + ((aLo * bLo) >>> 16)
  const carry = aLo * bHi + (middle % 0x10000)
  return (aHi * bHi + Math.floor(middle / 0x10000) + Math.floor(carry / 0x10000)) >>> 0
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

/** Remainder for divisors up to about two million; beyond that doubles lose digits. */
export const modulo = (a: Word, divisor: number): number =>
  ((a.hi % divisor) * (TWO_32 % divisor) + (a.lo % divisor)) % divisor

export const toBigInt = (a: Word): bigint => (BigInt(a.hi) << 32n) | BigInt(a.lo)

export const fromBigInt = (value: bigint): Word => ({
  hi: Number(value >> 32n),
  lo: Number(value & 0xffffffffn),
})
