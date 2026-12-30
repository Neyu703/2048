import { useLayoutEffect, useRef, useState } from 'react'
import { MAX_EXPONENT, type Game } from '../engine/game.ts'
import { useAppSelector } from '../store/store.ts'
import { EMPTY_CELL, PANEL, tileColours } from '../theme.ts'

/** Smallest cell with a gap around it, in CSS pixels; below, a cell is a pixel of an image. */
const SEPARATE = 2

const PALETTE = Array.from({ length: MAX_EXPONENT + 1 }, (_, exponent) =>
  exponent === 0 ? EMPTY_CELL : tileColours(exponent).fill,
)
/** The same as numbers whose bytes are red, green, blue and alpha. */
const PIXELS = Uint32Array.from(PALETTE, (colour) => {
  const rgb = parseInt(colour.slice(1), 16)
  return ((255 << 24) | ((rgb & 255) << 16) | (rgb & 0xff00) | (rgb >> 16)) >>> 0
})

const paintSquares = (
  context: CanvasRenderingContext2D,
  { side, cells }: Game,
  tile: number,
  gap: number,
): void => {
  // One colour after the other, because changing it is the slow part.
  PALETTE.forEach((colour, exponent) => {
    context.fillStyle = colour
    cells.forEach((cell, at) => {
      if (cell !== exponent) return
      const x = gap + (at % side) * (tile + gap)
      const y = gap + Math.floor(at / side) * (tile + gap)
      context.fillRect(x, y, tile, tile)
    })
  })
}

const paintImage = (
  context: CanvasRenderingContext2D,
  small: HTMLCanvasElement,
  { side, cells }: Game,
  width: number,
): void => {
  if (small.width !== side) small.width = small.height = side
  const image = new ImageData(side, side)
  const pixels = new Uint32Array(image.data.buffer)
  for (let at = 0; at < cells.length; at++) pixels[at] = PIXELS[cells[at]!]!
  small.getContext('2d')?.putImageData(image, 0, 0)
  context.imageSmoothingEnabled = false
  context.drawImage(small, 0, 0, width, width)
}

/** Boards whose tiles are too small for numbers. Elements would be far too many here. */
export const PlainBoard = () => {
  const game = useAppSelector((state) => state.game.session.game)
  const canvas = useRef<HTMLCanvasElement>(null)
  const small = useRef<HTMLCanvasElement>(undefined)
  const [width, setWidth] = useState(0)

  useLayoutEffect(() => {
    const element = canvas.current!
    const observer = new ResizeObserver(() => setWidth(element.clientWidth))
    observer.observe(element)
    setWidth(element.clientWidth)
    return () => observer.disconnect()
  }, [])

  useLayoutEffect(() => {
    const element = canvas.current!
    const density = Math.min(3, Math.max(1, devicePixelRatio))
    const size = Math.round(width * density)
    if (element.width !== size) element.width = element.height = size
    const context = element.getContext('2d')
    if (!context) return
    context.setTransform(density, 0, 0, density, 0, 0)
    context.fillStyle = PANEL
    context.fillRect(0, 0, width, width)
    const gap = width / (game.side * 9.75 + 1)
    const tile = gap * 8.75
    if (tile >= SEPARATE) paintSquares(context, game, tile, gap)
    else paintImage(context, (small.current ??= document.createElement('canvas')), game, width)
  }, [game, width])

  return <canvas ref={canvas} className="plain-board" />
}
