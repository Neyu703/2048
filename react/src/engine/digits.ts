/** A stroke typeface for the digits, so numbers look the same on every device. */

/** The strokes of each digit as polylines on a grid 4 wide and 6 high, two characters per point. */
const OUTLINES = [
  '103041453616050110',
  '112026 1636',
  '01103041420646',
  '01103041423313 334445361605',
  '300444 3036',
  '400003334445361605',
  '4130100105163645443303',
  '004016',
  '130201103041423313 1304051636454433',
  '0516364541301001021343',
] as const

/** Space between two digits, in grid units. */
const GAP = 2

export type Lettering = Readonly<{
  path: string
  width: number
  height: number
  stroke: number
}>

/** Only the 1 is narrow; trimming it keeps numbers such as 16 optically centred. */
const metrics = (digit: string): readonly [trim: number, columns: number] =>
  digit === '1' ? [1, 2] : [0, 4]

/** The largest lettering for `text` inside `width` by `height`, starting at the origin. */
export const letter = (text: string, width: number, height: number): Lettering => {
  const units = [...text].reduce((sum, digit) => sum + metrics(digit)[1] + GAP, -GAP)
  const x = Math.min(height / 6, width / units)
  // Long numbers get narrow, tall digits rather than tiny ones.
  const y = Math.min(height / 6, x * 1.5)
  const parts: string[] = []
  let pen = 0
  for (const digit of text) {
    const [trim, columns] = metrics(digit)
    for (const line of OUTLINES[Number(digit)]!.split(' ')) {
      const points = line.match(/../g)!.map((point) => {
        const left = (pen - trim + Number(point[0])) * x
        return `${left.toFixed(2)} ${(Number(point[1]) * y).toFixed(2)}`
      })
      parts.push(`M${points.join('L')}`)
    }
    pen += columns + GAP
  }
  return {
    path: parts.join(''),
    width: units * x,
    height: 6 * y,
    // Not too thin to see, not so thick that small digits clot.
    stroke: Math.max(x * 1.05, Math.min(1.6, x * 1.6)),
  }
}
