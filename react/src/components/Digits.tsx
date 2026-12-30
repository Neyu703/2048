import { memo } from 'react'
import { letter } from '../engine/digits.ts'

type Props = Readonly<{
  text: string
  /** The box the digits have to fit into, in any unit. Without a width it is as wide as they are. */
  width?: number
  height?: number
}>

export const Digits = memo(({ text, width: limit = Infinity, height = 30 }: Props) => {
  const { path, stroke, ...size } = letter(text, limit, height)
  const width = Number.isFinite(limit) ? limit : size.width
  const box = [
    (size.width - width - stroke) / 2,
    (size.height - height - stroke) / 2,
    width + stroke,
    height + stroke,
  ]
  return (
    <svg className="digits" viewBox={box.join(' ')} aria-hidden="true">
      <path d={path} strokeWidth={stroke} />
    </svg>
  )
})
Digits.displayName = 'Digits'
