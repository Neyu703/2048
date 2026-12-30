import { useLayoutEffect, useRef, useState } from 'react'
import { painting } from '../controls.ts'
import { MAX_EXPONENT, trips, type Game } from '../engine/game.ts'
import type { Slide } from '../store/game.ts'
import { useAppSelector } from '../store/store.ts'
import { EMPTY_CELL, PANEL, tileColours } from '../theme.ts'

/** Smallest cell with a gap around it, in CSS pixels; below, a cell is a pixel of an image. */
const SEPARATE = 2

/** How long the tiles slide. */
const CROSSING_MS = 180

const PALETTE = Array.from({ length: MAX_EXPONENT + 1 }, (_, exponent) =>
  exponent === 0 ? EMPTY_CELL : tileColours(exponent).fill,
)
/** The same as numbers whose bytes are red, green, blue and alpha. */
const PIXELS = Uint32Array.from(PALETTE, (colour) => {
  const rgb = parseInt(colour.slice(1), 16)
  return ((255 << 24) | ((rgb & 255) << 16) | (rgb & 0xff00) | (rgb >> 16)) >>> 0
})

/** Exponent, start and end of every tile, and how far they have come from 0 to 1. */
type Crossing = Readonly<{ trips: Uint32Array; share: number }>

/** Calls `see` with exponent, column and row of every tile, wherever it is right now. */
const eachTile = (
  { side, cells }: Game,
  crossing: Crossing | undefined,
  see: (exponent: number, column: number, row: number) => void,
): void => {
  if (!crossing) {
    for (let at = 0; at < cells.length; at++) {
      if (cells[at] !== 0) see(cells[at]!, at % side, Math.floor(at / side))
    }
    return
  }
  const { trips, share } = crossing
  for (let at = 0; at < trips.length; at += 3) {
    const from = trips[at + 1]!
    const to = trips[at + 2]!
    const x = from % side
    const y = Math.floor(from / side)
    see(trips[at]!, x + ((to % side) - x) * share, y + (Math.floor(to / side) - y) * share)
  }
}

const paintSquares = (
  context: CanvasRenderingContext2D,
  game: Game,
  crossing: Crossing | undefined,
  tile: number,
  gap: number,
): void => {
  const square = (column: number, row: number): void =>
    context.fillRect(gap + column * (tile + gap), gap + row * (tile + gap), tile, tile)
  context.fillStyle = EMPTY_CELL
  for (let at = 0; at < game.cells.length; at++) square(at % game.side, Math.floor(at / game.side))
  // One colour after the other, because changing it is the slow part.
  const places: number[][] = PALETTE.map(() => [])
  eachTile(game, crossing, (exponent, column, row) => places[exponent]!.push(column, row))
  places.forEach((colour, exponent) => {
    context.fillStyle = PALETTE[exponent]!
    for (let at = 0; at < colour.length; at += 2) square(colour[at]!, colour[at + 1]!)
  })
}

/** An image with one pixel for each cell. */
type Small = { canvas: HTMLCanvasElement; image: ImageData | undefined; pixels: Uint32Array }

const createSmall = (): Small => ({
  canvas: document.createElement('canvas'),
  image: undefined,
  pixels: new Uint32Array(0),
})

const fitSmall = (small: Small, side: number): ImageData => {
  if (small.image?.width === side) return small.image
  small.canvas.width = small.canvas.height = side
  small.image = new ImageData(side, side)
  small.pixels = new Uint32Array(small.image.data.buffer)
  return small.image
}

const paintImage = (
  context: CanvasRenderingContext2D,
  small: Small,
  game: Game,
  crossing: Crossing | undefined,
  width: number,
): void => {
  const { side, cells } = game
  const image = fitSmall(small, side)
  const { pixels } = small
  if (crossing) {
    const { trips, share } = crossing
    pixels.fill(PIXELS[0]!)
    for (let at = 0; at < trips.length; at += 3) {
      const from = trips[at + 1]!
      const way = trips[at + 2]! - from
      const step = Math.abs(way) < side ? 1 : side
      pixels[from + Math.floor((way / step) * share + 0.5) * step] = PIXELS[trips[at]!]!
    }
  } else {
    for (let at = 0; at < cells.length; at++) pixels[at] = PIXELS[cells[at]!]!
  }
  small.canvas.getContext('2d')?.putImageData(image, 0, 0)
  context.imageSmoothingEnabled = false
  context.drawImage(small.canvas, 0, 0, width, width)
}

const paint = (
  element: HTMLCanvasElement,
  small: Small,
  game: Game,
  width: number,
  crossing?: Crossing,
): void => {
  const context = element.getContext('2d')
  if (!context) return
  const started = performance.now()
  const density = Math.min(3, Math.max(1, devicePixelRatio))
  const size = Math.round(width * density)
  if (element.width !== size) element.width = element.height = size
  const gap = width / (game.side * 9.75 + 1)
  const tile = gap * 8.75
  context.setTransform(density, 0, 0, density, 0, 0)
  context.fillStyle = PANEL
  context.fillRect(0, 0, width, width)
  if (tile >= SEPARATE) paintSquares(context, game, crossing, tile, gap)
  else paintImage(context, small, game, crossing, width)
  painting.ms = performance.now() - started
}

/** Shows `game`; a slide starts with its first frame and ends by itself. */
type Show = (game: Game, width: number, slide: Slide | undefined, auto: boolean) => void

const createPainter = (element: HTMLCanvasElement): Readonly<{ show: Show; stop: () => void }> => {
  const small = createSmall()
  /** Paints the latest board; missing until there is one. */
  let draw: ((crossing?: Crossing) => void) | undefined
  /** The last slide that has been started, so that turning the phone does not repeat it. */
  let last: Slide | undefined
  let ways: Uint32Array | undefined
  let start: number | undefined
  let request = 0

  const onFrame = (vsync: number): void => {
    request = 0
    start ??= vsync
    const left = 1 - (vsync - start) / CROSSING_MS
    if (left <= 0) ways = undefined
    draw?.(ways && { trips: ways, share: 1 - left ** 3 })
    if (ways) request = requestAnimationFrame(onFrame)
  }
  const show: Show = (game, width, slide, auto) => {
    const calm = matchMedia('(prefers-reduced-motion: reduce)').matches
    const first = !draw
    draw = (crossing) => paint(element, small, game, width, crossing)
    if (!slide || calm) ways = undefined
    // The solver plays on during a slide; the next one shows the move that is then the latest.
    else if (!first && slide !== last && !(auto && ways)) {
      ways = trips(slide.from, slide.direction)
      start = undefined
    }
    last = slide
    if (!ways) draw()
    else if (!request) request = requestAnimationFrame(onFrame)
  }
  return { show, stop: () => cancelAnimationFrame(request) }
}

/** Boards whose tiles are too small for numbers. Elements would be far too many here. */
export const PlainBoard = () => {
  const game = useAppSelector((state) => state.game.session.game)
  const slide = useAppSelector((state) => state.game.slide)
  const auto = useAppSelector((state) => state.game.auto)
  const canvas = useRef<HTMLCanvasElement>(null)
  const painter = useRef<ReturnType<typeof createPainter>>(undefined)
  const [width, setWidth] = useState(0)

  useLayoutEffect(() => {
    const element = canvas.current!
    const observer = new ResizeObserver(() => setWidth(element.clientWidth))
    observer.observe(element)
    setWidth(element.clientWidth)
    painter.current = createPainter(element)
    return () => {
      observer.disconnect()
      painter.current?.stop()
    }
  }, [])

  useLayoutEffect(() => painter.current?.show(game, width, slide, auto), [game, slide, width, auto])

  return <canvas ref={canvas} className="plain-board" />
}
