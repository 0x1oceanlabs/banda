import type { Engine as Client, Status } from "@banda/contract"
import type { Machine } from "@banda/contract/network"
import { Engine } from "@banda/desktop-kit"
import { expect, it } from "@effect/vitest"
import { Effect, Layer } from "effect"
import { EngineStopped, OwnEngine } from "./engine"
import { handedLayer } from "./handed"
import { Hosts } from "./hosts"
import { soon } from "./testing"

const machine = (name: string) =>
  ({
    name,
    host_key: `${name}-key`,
    door: `https://${name}.example.ts.net`,
    device: `${name}-device`,
  }) as Machine

/** This machine's engine as main follows its machines, faked: main's
 * client, which opens on a boot and says the machines handed to whoever
 * hears them, until it ends the stream; and the hosts that take them. */
function fake(paired = true) {
  let status: Status = { state: "connecting" }
  const watchers = new Set<(status: Status) => void>()
  type Hearing = { piece: (now: Machine[]) => void; end: () => void }
  const hearing = new Set<Hearing>()
  const asked: [method: string, params: object][] = []
  const handed: (readonly Machine[])[] = []
  const client = {
    watch: (watcher: (status: Status) => void) => {
      watchers.add(watcher)
      watcher(status)
      return () => void watchers.delete(watcher)
    },
    stream: (
      _: undefined,
      method: string,
      params: object,
      piece: Hearing["piece"],
      end: Hearing["end"]
    ) => {
      asked.push([method, params])
      const one = { piece, end }
      hearing.add(one)
      return () => void hearing.delete(one)
    },
  }
  return {
    layer: handedLayer.pipe(
      Layer.provide(
        Layer.mergeAll(
          Layer.succeed(Engine)({
            address: Effect.die("unused"),
            client: Effect.succeed(client as unknown as Client),
            door: Effect.die("unused"),
          }),
          Layer.succeed(OwnEngine)({
            // Not paired: the engine stopped before this window was.
            joined: paired
              ? Effect.succeed({
                  url: "ws://127.0.0.1:1/ws",
                  door: { device: "this-device", hostKey: "this-key" },
                })
              : Effect.fail(
                  new EngineStopped({ message: "Banda is stopped here" })
                ),
          } as unknown as OwnEngine["Service"]),
          Layer.succeed(Hosts)({
            hand: (machines: readonly Machine[]) =>
              Effect.sync(() => void handed.push(machines)),
          } as unknown as Hosts["Service"])
        )
      )
    ),
    open: (boot: string) => {
      status = { state: "open", engine: "banda test", modules: [], boot }
      for (const watcher of watchers) watcher(status)
    },
    say: (...now: Machine[]) => {
      for (const one of hearing) one.piece(now)
    },
    end: () => {
      for (const one of [...hearing]) {
        hearing.delete(one)
        one.end()
      }
    },
    asked,
    handed,
    hearing: () => hearing.size,
  }
}

/** Lets what the engine said be heard, where nothing is to come of it. */
const settle = Effect.sleep("20 millis")

it.live(
  "main takes the machines its own engine says the device was handed, with no page between, and hears them again from the engine's next boot (ADR 0164, decision 8)",
  () => {
    const engine = fake()
    return Effect.gen(function* () {
      // The engine starts: nothing is asked of it yet.
      expect(engine.asked).toEqual([])
      engine.open("boot-1")
      // By the name an engine from before `network` answers too, for the
      // device the window is: main's client is a program on the machine.
      yield* soon(() =>
        expect(engine.asked).toEqual([
          ["network.machines", { device: "this-device" }],
        ])
      )
      engine.say(machine("arc"))
      engine.say(machine("arc"), machine("mac"))
      engine.say()
      yield* soon(() =>
        expect(engine.handed).toEqual([
          [machine("arc")],
          [machine("arc"), machine("mac")],
          [],
        ])
      )
      // The same engine opened again is heard once, not twice.
      engine.open("boot-1")
      yield* settle
      expect(engine.hearing()).toBe(1)
      // One that ends the stream, as an engine from before it said them
      // does, is asked again by its next boot, and no sooner.
      engine.end()
      // Handed none meanwhile, so what it reached goes.
      yield* soon(() => expect(engine.handed).toHaveLength(4))
      expect(engine.handed.at(-1)).toEqual([])
      yield* settle
      expect(engine.hearing()).toBe(0)
      engine.open("boot-2")
      yield* soon(() => expect(engine.hearing()).toBe(1))
      engine.say(machine("mac"))
      yield* soon(() => expect(engine.handed.at(-1)).toEqual([machine("mac")]))
    }).pipe(Effect.provide(engine.layer))
  }
)

it.live("a window that was not paired is no device, and asks for none", () => {
  const engine = fake(false)
  return Effect.gen(function* () {
    engine.open("boot-1")
    yield* soon(() => expect(engine.handed).toEqual([[]]))
    expect(engine.asked).toEqual([])
  }).pipe(Effect.provide(engine.layer))
})

it.live("main stops hearing the machines as it stops", () => {
  const engine = fake()
  return Effect.gen(function* () {
    yield* Effect.gen(function* () {
      engine.open("boot-1")
      yield* soon(() => expect(engine.hearing()).toBe(1))
    }).pipe(Effect.provide(engine.layer))
    expect(engine.hearing()).toBe(0)
  })
})
