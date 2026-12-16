import type { Look as LookValue } from "@banda/contract/look"
import { Look } from "@banda/desktop-kit"
import { expect, it, vi } from "@effect/vitest"
import { Effect, Layer, Stream } from "effect"
import { firstLook, lookLayer } from "./look"
import { fakeLookEngine, soon } from "./testing"

/** A look told from another by its mode alone. */
const look = (mode: string) => ({ mode }) as unknown as LookValue

/** An engine whose look reads as each of `looks` in turn, the last one
 * from then on; a rejection in its place fails that read. */
function engine(...looks: Array<LookValue | Error>) {
  let reads = 0
  const fake = fakeLookEngine(() => {
    const now = looks[Math.min(reads++, looks.length - 1)]
    return now instanceof Error ? Promise.reject(now) : Promise.resolve(now!)
  })
  return { ...fake, reads: () => reads }
}

/** The look's layer, over the engine `fake`. */
const provided = (fake: {
  layer: ReturnType<typeof fakeLookEngine>["layer"]
}) => lookLayer.pipe(Layer.provide(fake.layer))

/** The look kept and those after it, `count` in all, by their modes. */
const modes = (count: number) =>
  Look.use((kept) =>
    kept.changes.pipe(
      Stream.map((each) => each.mode),
      Stream.take(count),
      Stream.runCollect
    )
  )

/** Lets what the engine said be heard, where nothing is to come of it. */
const settle = Effect.sleep("20 millis")

/** What main says on stderr, until it is restored. */
const saidOf = () => {
  const said: string[] = []
  const spy = vi
    .spyOn(console, "error")
    .mockImplementation(
      (...words: unknown[]) => void said.push(words.join(" "))
    )
  return { said, restore: () => spy.mockRestore() }
}

it.live(
  "the first look is the engine's, read once it is up (ADR 0146, decision 3)",
  () => {
    const fake = engine(look("dark"))
    return Effect.gen(function* () {
      // The engine starts: nothing is known yet, and nothing was asked.
      expect(yield* Look.use((kept) => kept.current)).toBeNull()
      expect(fake.reads()).toBe(0)
      fake.open("boot-1")
      fake.say("r1")
      expect(yield* firstLook(5000)).toEqual(look("dark"))
      expect(yield* Look.use((kept) => kept.current)).toEqual(look("dark"))
      expect(fake.reads()).toBe(1)
    }).pipe(Effect.provide(provided(fake)))
  }
)

it.live("the window opens without its look when none came in time", () => {
  const fake = engine(look("dark"))
  return Effect.gen(function* () {
    expect(yield* firstLook(50)).toBeNull()
  }).pipe(Effect.provide(provided(fake)))
})

it.live("a new rev is read, and the same one said again reads nothing", () => {
  const fake = engine(look("dark"), look("light"), look("system"))
  return Effect.gen(function* () {
    fake.open("boot-1")
    fake.say("r1")
    expect(yield* modes(1)).toEqual(["dark"])
    // Said again, as after the connection came back: the look is kept.
    fake.say("r1")
    fake.say("r2")
    expect(yield* modes(2)).toEqual(["dark", "light"])
    expect(fake.reads()).toBe(2)
  }).pipe(Effect.provide(provided(fake)))
})

it.live(
  "a read that fails keeps the look, and is asked again the next time its rev is said",
  () => {
    const fake = engine(look("dark"), new Error("away"), look("light"))
    const { said, restore } = saidOf()
    return Effect.gen(function* () {
      fake.open("boot-1")
      fake.say("r1")
      expect(yield* modes(1)).toEqual(["dark"])
      fake.say("r2")
      yield* soon(() => expect(said).toHaveLength(1))
      expect(fake.reads()).toBe(2)
      expect(yield* Look.use((kept) => kept.current)).toEqual(look("dark"))
      fake.say("r2")
      yield* Look.use((kept) =>
        kept.changes.pipe(
          Stream.takeUntil((each) => each.mode === "light"),
          Stream.runDrain
        )
      )
      expect(fake.reads()).toBe(3)
    }).pipe(
      Effect.provide(provided(fake)),
      Effect.ensuring(Effect.sync(restore))
    )
  }
)

it.live(
  "a stream the engine ends is heard again from the engine's next boot, and no sooner; the look stays meanwhile",
  () => {
    const fake = engine(look("dark"), look("light"))
    const { said, restore } = saidOf()
    return Effect.gen(function* () {
      fake.open("boot-1")
      fake.say("r1")
      expect(yield* modes(1)).toEqual(["dark"])
      expect(fake.hearing()).toBe(1)
      // The engine stops for an update.
      fake.end()
      yield* settle
      expect(fake.hearing()).toBe(0)
      // The same boot said again asks nothing: no loop.
      fake.open("boot-1")
      yield* settle
      expect(fake.hearing()).toBe(0)
      expect(yield* Look.use((kept) => kept.current)).toEqual(look("dark"))
      // The engine is back: the stream is heard again, and a look that
      // is the same one reads nothing.
      fake.open("boot-2")
      yield* soon(() => expect(fake.hearing()).toBe(1))
      yield* settle
      expect(fake.reads()).toBe(1)
      fake.say("r2")
      expect(yield* modes(2)).toEqual(["dark", "light"])
      expect(said).toHaveLength(0)
    }).pipe(
      Effect.provide(provided(fake)),
      Effect.ensuring(Effect.sync(restore))
    )
  }
)

it.live(
  "an engine from before it served a look is asked once a boot: the window shows what it has, and follows the next engine",
  () => {
    const fake = engine(look("dark"))
    fake.serves(false)
    const { said, restore } = saidOf()
    return Effect.gen(function* () {
      fake.open("boot-1")
      yield* soon(() => expect(said).toHaveLength(1))
      yield* settle
      expect(said).toHaveLength(1)
      expect(said[0]).toContain("No look.changed.")
      expect(fake.reads()).toBe(0)
      expect(yield* Look.use((kept) => kept.current)).toBeNull()
      // The update's engine serves it.
      fake.serves(true)
      fake.say("r1")
      fake.open("boot-2")
      expect(yield* modes(1)).toEqual(["dark"])
      expect(said).toHaveLength(1)
    }).pipe(
      Effect.provide(provided(fake)),
      Effect.ensuring(Effect.sync(restore))
    )
  }
)

it.live("it hears the engine only while main runs", () => {
  const fake = engine(look("dark"))
  return Effect.gen(function* () {
    yield* Effect.gen(function* () {
      fake.open("boot-1")
      fake.say("r1")
      expect(yield* modes(1)).toEqual(["dark"])
      expect(fake.hearing()).toBe(1)
    }).pipe(Effect.provide(provided(fake)))
    expect(fake.hearing()).toBe(0)
  })
})
