import { MAX_SIDE, MIN_SIDE } from './engine/game.ts'

/** Largest board whose tiles have room for a number on a phone. */
export const READABLE_SIDE = 20

/** The slider moves in this many steps. */
export const SLIDER_STEPS = 1000

/**
 * How far along the slider a size is. Equal steps multiply the size, because small boards differ
 * more from each other than large ones.
 */
export const stepOf = (side: number): number =>
  Math.round((SLIDER_STEPS * Math.log(side / MIN_SIDE)) / Math.log(MAX_SIDE / MIN_SIDE))

export const sideAt = (step: number): number =>
  Math.round(MIN_SIDE * (MAX_SIDE / MIN_SIDE) ** (step / SLIDER_STEPS))

export const sizeLabel = (side: number): string => `${side} × ${side}`
