/** Tile colours: from pale ice over deep water to embers and at last snow. The rest of the palette is in SCSS. */
import type { CSSProperties } from 'react'

export type TileColours = Readonly<{
  fill: string
  ink: string
  /** Edge of the dark tiles, which would otherwise melt into the board. */
  rim: string
}>

export const EMPTY_CELL = '#2a333c'
export const PANEL = '#1c232a'
const DARK = '#08131a'
const LIGHT = '#f4fbff'

const colours = (fill: string, ink: string, rim = fill): TileColours => ({ fill, ink, rim })

/** By exponent, from 2 upwards. */
export const TILES: readonly TileColours[] = [
  colours('#e6edf1', DARK),
  colours('#c8dde8', DARK),
  colours('#9dcde4', DARK),
  colours('#6cbbdd', DARK),
  colours('#3fa3cd', DARK),
  colours('#1a7096', LIGHT, '#2f8cb4'),
  colours('#175b80', LIGHT, '#3c88b0'),
  colours('#154a6c', LIGHT, '#3b7da8'),
  colours('#153b58', LIGHT, '#3f77a0'),
  colours('#172d45', LIGHT, '#446f98'),
  colours('#f2b632', DARK, '#ffdc8c'),
  colours('#f8d273', DARK, '#fff0c8'),
  colours('#ee8f4e', DARK, '#ffc298'),
  colours('#e06a4c', DARK, '#ffa58d'),
  colours('#a83a4c', LIGHT, '#e07a8a'),
  colours('#8a3470', LIGHT, '#cc74b0'),
  colours('#653a8c', LIGHT, '#a67ed0'),
  colours('#46418f', LIGHT, '#8883d2'),
  colours('#7fd6b4', DARK, '#c6f2e0'),
  colours('#ffffff', DARK, '#7fd6b4'),
]

export const tileColours = (exponent: number): TileColours =>
  TILES[Math.min(exponent, TILES.length) - 1]!

/** Custom properties for a style attribute. */
export const variables = (
  values: Readonly<Record<`--${string}`, string | number>>,
): CSSProperties => values as CSSProperties
