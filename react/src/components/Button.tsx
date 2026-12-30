import type { Ref } from 'react'

type Props = Readonly<{
  /** Name for screen readers where the visible text is short. */
  name?: string
  look?: 'quiet' | 'solid' | 'loud'
  disabled?: boolean
  pressed?: boolean
  onPress?: () => void
  ref?: Ref<HTMLButtonElement>
  children: string
}>

/** Without `onPress` it submits its form. */
export const Button = ({
  name,
  look = 'quiet',
  disabled = false,
  pressed,
  onPress,
  ref,
  children,
}: Props) => (
  <button
    ref={ref}
    type={onPress ? 'button' : 'submit'}
    className={`button button--${look}`}
    aria-label={name}
    aria-pressed={pressed}
    // Not `disabled`: that would throw the keyboard focus away.
    aria-disabled={disabled}
    onClick={disabled ? undefined : onPress}
  >
    {children}
  </button>
)
