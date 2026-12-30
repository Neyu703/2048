# 2048 in React

React and TypeScript, with Redux and SCSS. What the game can do is in the
[main README](../README.md).

## What is where

| Path              | Content                                                           |
| ----------------- | ----------------------------------------------------------------- |
| `src/engine/`     | Rules, chance, solver, saves and frame rate, all without React    |
| `src/store/`      | The state in Redux, loading and saving                            |
| `src/components/` | The interface: elements up to 20 × 20, a canvas for larger boards |
| `src/controls.ts` | Keyboard, swipes and the loop that runs once per frame            |
| `sw.template.js`  | The offline cache; the build fills in its files                   |

## Build and test

```sh
pnpm install
pnpm check && pnpm test
pnpm dev
```
