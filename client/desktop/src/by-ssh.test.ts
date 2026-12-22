import { Refused } from "@banda/desktop-kit"
import { expect, it } from "@effect/vitest"
import { Effect, Stream } from "effect"
import { type Asks, bySshOf } from "./by-ssh"

it.effect(
  "an engine that restarted knows of no Install, so the stream ends",
  () =>
    Effect.gen(function* () {
      const restarted: Asks = {
        asks: () => Effect.succeed(null as never),
        hears: () =>
          Stream.fail(new Refused({ message: "none is being installed" })),
      }
      const install = bySshOf(restarted).install("devbox")
      expect(yield* Stream.runCollect(install)).toEqual([])
    })
)

it.effect(
  "a refusal to begin an Install reaches the window without asking for progress",
  () =>
    Effect.gen(function* () {
      const refusal = new Refused({ message: "already installing" })
      const refused: Asks = {
        asks: () => Effect.fail(refusal),
        hears: () => Stream.die("no Install to follow"),
      }
      const install = bySshOf(refused).install("devbox")
      expect(yield* Effect.flip(Stream.runDrain(install))).toBe(refusal)
    })
)
