/**
 * Frame rate and drawing time over the last frames. Only gaps between consecutive frames count, so
 * a pause is never a dip.
 */
const WINDOW = 600
/** Fewer frames than this say nothing yet. */
const ENOUGH = 10
/** "Now" is the last half second. */
const RECENT_MS = 500
/** A gap this long means the page was suspended, not that a frame was slow. */
const SUSPENDED_MS = 1000
const REFRESH_MS = 250

export type Figures = Readonly<{
  fps: string
  average: string
  low: string
  worst: string
  draw: string
}>

export const NO_FIGURES: Figures = { fps: '–', average: '–', low: '–', worst: '–', draw: '–' }

type Frame = Readonly<{ gap: number; draw: number | undefined }>

export type Meter = Readonly<{
  /** Takes one frame and the time it took to draw, if it drew anything; returns figures when due. */
  frame: (vsync: number, draw: number | undefined) => Figures | undefined
}>

const rate = (frames: number, ms: number): string => ((frames * 1000) / ms).toFixed(0)

/** 950, 12k or 3.4M. */
export const compact = (value: number): string => {
  if (value >= 1e6) return `${(value / 1e6).toFixed(1)}M`
  return value >= 1e3 ? `${(value / 1e3).toFixed(0)}k` : value.toFixed(0)
}

/** 812/s or 12k/s. */
export const perSecond = (value: number): string =>
  `${value < 10_000 ? value.toFixed(0) : compact(value)}/s`

const read = (frames: readonly Frame[]): Figures => {
  const count = frames.length
  if (count < ENOUGH) return NO_FIGURES
  let recent = 0
  let ms = 0
  while (recent < count && ms < RECENT_MS) ms += frames[count - ++recent]!.gap
  const gaps = frames.map(({ gap }) => gap).sort((a, b) => a - b)
  const total = gaps.reduce((sum, gap) => sum + gap, 0)
  // Browsers round their clock, so only the average of many frames is meaningful.
  const drawn = frames.map(({ draw }) => draw).filter((draw) => draw !== undefined)
  const draw = drawn.reduce((sum, ms) => sum + ms, 0) / drawn.length
  return {
    fps: rate(recent, ms),
    average: rate(count, total),
    low: rate(1, gaps[Math.ceil((count * 99) / 100) - 1]!),
    worst: `${gaps[count - 1]!.toFixed(0)} ms`,
    draw: drawn.length > 0 ? `${draw.toFixed(1)} ms` : NO_FIGURES.draw,
  }
}

export const createMeter = (): Meter => {
  const frames: Frame[] = []
  let previous: number | undefined
  let refreshed = -Infinity
  return {
    frame: (vsync, draw) => {
      const gap = previous === undefined ? 0 : vsync - previous
      previous = vsync
      if (gap > 0 && gap < SUSPENDED_MS) {
        frames.push({ gap, draw })
        if (frames.length > WINDOW) frames.shift()
      }
      if (vsync - refreshed < REFRESH_MS) return undefined
      refreshed = vsync
      return read(frames)
    },
  }
}
