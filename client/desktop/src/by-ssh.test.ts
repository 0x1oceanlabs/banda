import { existsSync, mkdtempSync, readFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { NodeServices } from "@effect/platform-node"
import type { Held } from "@banda/contract/network"
import { expect, it } from "@effect/vitest"
import { Deferred, Effect, Fiber, Queue, Stream } from "effect"
import { TestClock } from "effect/testing"
import { away, beside, besideOlder, childThatBrings, Older } from "./by-ssh"
import { script, soon } from "./testing"

const WAS = { host_key: "h".repeat(43), device: "device-1" }
const live = (port: number, road: "door" | "ssh" = "ssh"): Held => ({
  reach:
    road === "ssh"
      ? { state: "live", road: "relay", ssh: true }
      : { state: "live", road },
  address: `ws://127.0.0.1:${port}/ws`,
})

it.live(
  "beside an engine from before network.bring, one child of main brings every machine: it is asked each by a line with this device's key, says each one's own words, and ends as none is heard",
  () =>
    Effect.gen(function* () {
      const asked = join(mkdtempSync(join(tmpdir(), "banda-test-")), "asked")
      const said = (id: number, port: number) =>
        JSON.stringify({ id, held: live(port) })
      // It notes its runs, what it is asked and its end.
      const program = script(`
echo "run $1" >> ${asked}; test -d "$2" && echo "$2" > ${asked}.kept
while read -r line; do
  echo "$line" >> ${asked}
  case "$line" in
    '{"id":1,"bring"'*) echo 'not a word of it'; echo '${said(1, 1)}' ;;
    '{"id":2,"bring"'*) echo '${said(2, 2)}'; echo '{"id":2,"refused":{"message":"no such row"}}' ;;
  esac
done
echo end >> ${asked}`)
      const lines = () => readFileSync(asked, "utf8").trim().split("\n")
      yield* Effect.gen(function* () {
        const bring = yield* childThatBrings(
          Effect.succeed(program),
          {},
          "S33D"
        )
        const first = yield* Deferred.make<Held>()
        const one = yield* bring({ name: "arc", start: true, was: WAS }).pipe(
          Stream.runForEach((held) => Deferred.succeed(first, held)),
          Effect.forkScoped
        )
        expect(yield* Deferred.await(first)).toEqual(live(1))
        // Refused, it is away in the refusal's words, and heard no more.
        const two = yield* Stream.runCollect(
          bring({ name: "box", start: false })
        )
        expect(two).toEqual([live(2), away("no such row")])
        yield* soon(() =>
          expect(lines().at(-1)).toBe(JSON.stringify({ id: 2 }))
        )
        // The last let go of, it ends with its stdin.
        yield* Fiber.interrupt(one)
        yield* soon(() => expect(lines().at(-1)).toBe("end"))
        const kept = readFileSync(`${asked}.kept`, "utf8").trim()
        yield* soon(() => expect(existsSync(kept)).toBe(false))
        yield* soon(() =>
          expect(lines().slice(0, 4)).toEqual([
            "run by-ssh",
            JSON.stringify({
              id: 1,
              bring: { name: "arc", start: true, was: WAS, seed: "S33D" },
            }),
            JSON.stringify({
              id: 2,
              bring: { name: "box", start: false, seed: "S33D" },
            }),
            JSON.stringify({ id: 2 }),
          ])
        )
      }).pipe(Effect.scoped, Effect.provide(NodeServices.layer))
    }),
  20_000
)

it.live("a child that ends, or does not start, brings no machine", () =>
  Effect.gen(function* () {
    const ends = yield* childThatBrings(
      Effect.succeed(script("exit 2")),
      {},
      "S33D"
    )
    expect(
      yield* Stream.runCollect(ends({ name: "arc", start: false }))
    ).toEqual([])
    const none = yield* childThatBrings(
      Effect.succeed("/nowhere/banda"),
      {},
      "S33D"
    )
    const [said] = yield* Stream.runCollect(none({ name: "arc", start: false }))
    expect(said!.reach).toMatchObject({
      state: "away",
      why: expect.stringContaining("did not start"),
    })
  }).pipe(Effect.scoped, Effect.provide(NodeServices.layer))
)

it.effect(
  "beside an older engine, a machine it holds live is that engine's, with no ssh; not live, its roads have three seconds before ssh brings it, and live again, ssh lets it go",
  () =>
    Effect.gen(function* () {
      const held = yield* Queue.unbounded<Held>()
      const heard: Held[] = []
      const starts: boolean[] = []
      let brings = 0
      let ends = () => {}
      const brought = (start: boolean) =>
        Stream.callback<Held>((queue) =>
          Effect.acquireRelease(
            Effect.sync(() => {
              brings += 1
              starts.push(start)
              ends = () => Queue.endUnsafe(queue)
              Queue.offerUnsafe(queue, live(22))
            }),
            () => Effect.sync(() => (brings -= 1))
          )
        )
      const last = () => heard.at(-1)
      const holds = () => Stream.fromQueue(held)
      const over = yield* besideOlder(
        { was: WAS, start: true },
        holds,
        brought
      ).pipe(
        Stream.runForEach((one) => Effect.sync(() => heard.push(one))),
        Effect.forkScoped
      )
      const settles = Effect.repeat(Effect.yieldNow, { times: 20 })
      yield* Queue.offer(held, { reach: { state: "connecting" } })
      yield* settles
      yield* Queue.offer(held, live(1, "door"))
      yield* settles
      yield* TestClock.adjust("1 minute")
      expect(last()).toEqual({ ...live(1, "door"), host_key: WAS.host_key })
      expect(brings).toBe(0)
      yield* Queue.offer(held, away("its door stopped answering"))
      yield* settles
      expect(last()).toEqual({ reach: { state: "connecting" } })
      yield* TestClock.adjust("2 seconds")
      expect(brings).toBe(0)
      yield* TestClock.adjust("1 second")
      yield* settles
      expect([last(), brings]).toEqual([live(22), 1])
      // What else that engine says meanwhile leaves the line as it is.
      yield* Queue.offer(held, { reach: { state: "connecting" } })
      yield* settles
      expect([last(), brings]).toEqual([live(22), 1])
      yield* Queue.offer(held, live(1, "door"))
      yield* settles
      expect(last()).toMatchObject(live(1, "door"))
      expect(brings).toBe(0)
      // It was live: one stopped there since is not started again.
      expect(starts).toEqual([false])
      // What brings it ended, as the child did: so does this, to be asked
      // again, though that engine's hold goes on.
      yield* Queue.offer(held, away("its door stopped answering"))
      yield* settles
      yield* TestClock.adjust("3 seconds")
      yield* settles
      expect(brings).toBe(1)
      ends()
      yield* Fiber.join(over)
      expect(brings).toBe(0)
    }).pipe(Effect.scoped)
)

it.effect(
  "the engine that has the method is the one that brings; beside one from before it the child does, until that engine's next boot",
  () =>
    Effect.gen(function* () {
      const boots = yield* Queue.unbounded<string>()
      yield* Queue.offer(boots, "one")
      const older = Stream.concat(Stream.make(live(22)), Stream.never)
      const asks = beside(older, Stream.fromQueue(boots))
      const heard: Held[] = []
      const ran = yield* asks(
        Stream.fail(new Older({ message: "no such method" }))
      ).pipe(
        Stream.runForEach((one) => Effect.sync(() => heard.push(one))),
        Effect.forkScoped
      )
      const settles = Effect.repeat(Effect.yieldNow, { times: 20 })
      yield* settles
      expect(heard).toEqual([live(22)])
      expect(ran.pollUnsafe()).toBeUndefined()
      // It ends there, and main asks again (`keep`).
      yield* Queue.offer(boots, "two")
      yield* Fiber.join(ran)
      expect(yield* Stream.runCollect(asks(Stream.make(live(7))))).toEqual([
        live(7),
      ])
    }).pipe(Effect.scoped)
)
