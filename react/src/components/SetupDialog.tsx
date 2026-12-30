import { useEffect, useRef, type FormEvent } from 'react'
import { MAX_SIDE, MIN_SIDE } from '../engine/game.ts'
import { sideAt, sizeLabel, SLIDER_STEPS, stepOf } from '../size.ts'
import { cancelled, seedTyped, sideChosen, started, type Setup } from '../store/game.ts'
import { useAppDispatch, useAppSelector } from '../store/store.ts'
import { variables } from '../theme.ts'
import { BUILD } from '../version.ts'
import { Button } from './Button.tsx'

/** Size and seed of the next game; it covers the board. */
export const SetupDialog = ({ side, seed }: Setup) => {
  const dispatch = useAppDispatch()
  const current = useAppSelector(({ game }) => game.session.game.seed)
  const slider = useRef<HTMLInputElement>(null)
  useEffect(() => slider.current?.focus(), [])

  const onSubmit = (event: FormEvent): void => {
    event.preventDefault()
    dispatch(started())
  }

  return (
    <form className="setup" aria-label="New game" onSubmit={onSubmit} noValidate>
      <output className="setup__size" htmlFor="size">
        {sizeLabel(side)}
      </output>
      <div className="setup__row setup__row--size">
        <Button
          name="Smaller board"
          look="solid"
          disabled={side === MIN_SIDE}
          onPress={() => dispatch(sideChosen(side - 1))}
        >
          −
        </Button>
        <input
          ref={slider}
          id="size"
          type="range"
          max={SLIDER_STEPS}
          aria-label="Cells per side"
          aria-valuetext={`${side} by ${side}`}
          style={variables({ '--share': stepOf(side) / SLIDER_STEPS })}
          value={stepOf(side)}
          onChange={({ target }) => dispatch(sideChosen(sideAt(target.valueAsNumber)))}
          onKeyDown={(event) => {
            // One step of the slider is less than one size on small boards.
            const change = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1 }[event.key]
            if (!change) return
            event.preventDefault()
            dispatch(sideChosen(side + change))
          }}
        />
        <Button
          name="Larger board"
          look="solid"
          disabled={side === MAX_SIDE}
          onPress={() => dispatch(sideChosen(side + 1))}
        >
          +
        </Button>
      </div>
      <label className="setup__label" htmlFor="seed">
        Seed
      </label>
      <div className="setup__row">
        <input
          id="seed"
          type="text"
          inputMode="numeric"
          maxLength={9}
          autoComplete="off"
          enterKeyHint="go"
          placeholder="Random"
          value={seed}
          onChange={({ target }) => dispatch(seedTyped(target.value))}
        />
        <Button
          name="Use the seed of this game"
          look="solid"
          onPress={() => dispatch(seedTyped(String(current)))}
        >
          Same seed
        </Button>
      </div>
      <div className="setup__row setup__row--choices">
        <Button name="Start new game" look="loud">
          Start
        </Button>
        <Button look="solid" onPress={() => dispatch(cancelled())}>
          Cancel
        </Button>
      </div>
      <p className="setup__build">Build {BUILD}</p>
    </form>
  )
}
