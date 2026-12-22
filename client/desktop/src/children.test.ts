import { readFileSync } from "node:fs"
import { dirname, join } from "node:path"
import { NodeServices } from "@effect/platform-node"
import { expect, it, vi } from "@effect/vitest"
import {
  Clock,
  Deferred,
  Effect,
  Fiber,
  Layer,
  Option,
  Sink,
  Stream,
} from "effect"
import { ChildProcessSpawner } from "effect/process"
import { TestClock } from "effect/testing"
import { command, keepRunning, letGo, lines } from "./child"
import { Engine } from "@banda/desktop-kit"
import {
  engineLayer,
  EngineStopped,
  NotJoined,
  notLetInBy,
  OwnEngine,
  Stop,
} from "./engine"
import {
  Engine as Client,
  Refused as EngineRefused,
  helloTo,
} from "@banda/contract"
import { windowKey } from "./key"
import { Program } from "./program"
import { script, soon } from "./testing"

/** A spawner whose programs end as `ends` says for their nth run, and
 * which notes when each started. */
function fakeSpawner(
  ends: (run: number) => Effect.Effect<number>,
  first?: (run: number) => string
) {
  const starts: number[] = []
  const spawner = ChildProcessSpawner.make(() =>
    Effect.gen(function* () {
      const run = starts.length
      starts.push(yield* Clock.currentTimeMillis)
      return ChildProcessSpawner.makeHandle({
        pid: ChildProcessSpawner.ProcessId(run + 1),
        exitCode: Effect.map(ends(run), ChildProcessSpawner.ExitCode),
        isRunning: Effect.succeed(true),
        kill: () => Effect.void,
        stdin: Sink.drain,
        stdout: first
          ? Stream.make(Buffer.from(first(run) + "\n"))
          : Stream.empty,
        stderr: Stream.empty,
        all: Stream.empty,
        getInputFd: () => Sink.drain,
        getOutputFd: () => Stream.empty,
        unref: Effect.succeed(Effect.void),
      })
    })
  )
  return { starts, spawner }
}

/** Runs a program that `fake` spawns for `ms` of the test clock. */
const runFor = (
  spawner: ChildProcessSpawner.ChildProcessSpawner["Service"],
  ms: number
) =>
  Effect.gen(function* () {
    yield* keepRunning("fake", command("fake", []), () => Effect.void).pipe(
      Effect.provideService(ChildProcessSpawner.ChildProcessSpawner, spawner),
      Effect.forkScoped
    )
    for (let at = 0; at < ms; at += 100) yield* TestClock.adjust(100)
  })

it.effect(
  "a program that dies starts again, each wait twice the last, up to ten seconds",
  () =>
    Effect.gen(function* () {
      const { starts, spawner } = fakeSpawner(() => Effect.succeed(1))
      yield* runFor(spawner, 36_000)
      expect(starts).toEqual([0, 500, 1500, 3500, 7500, 15_500, 25_500, 35_500])
    })
)

it.effect(
  "a program that ran half a minute starts again after the first wait",
  () =>
    Effect.gen(function* () {
      const { starts, spawner } = fakeSpawner((run) =>
        run === 2 ? Effect.as(Effect.sleep(31_000), 0) : Effect.succeed(1)
      )
      yield* runFor(spawner, 33_500)
      expect(starts).toEqual([0, 500, 1500, 33_000])
    })
)

it.live(
  "Windows' stop: a child's stdin closes, and it is waited for, a while at most",
  () =>
    Effect.gen(function* () {
      const spawner = yield* ChildProcessSpawner.ChildProcessSpawner
      // As `--with-parent` does: it goes once its stdin closes.
      const hears = yield* spawner.spawn(
        command(script("cat > /dev/null\nexit 0"), [])
      )
      yield* letGo(hears)
      expect(yield* hears.isRunning).toBe(false)
      // One that does not hear it is left to be killed after the wait.
      const deaf = yield* spawner.spawn(command(script("exec sleep 60"), []))
      const asked = Date.now()
      yield* letGo(deaf, "300 millis")
      expect(Date.now() - asked).toBeGreaterThanOrEqual(250)
      expect(yield* deaf.isRunning).toBe(true)
    }).pipe(Effect.scoped, Effect.provide(NodeServices.layer))
)

it.live(
  "Windows' stop as a kept run's scope closes: its stdin closes first, before the kill",
  () =>
    Effect.gen(function* () {
      // It says it is up, and notes that it heard its stdin close: a
      // SIGTERM before that would leave no note.
      const program = script(
        `echo up\ncat > /dev/null\necho heard > "$(dirname "$0")/heard"`
      )
      const up = yield* Deferred.make<void>()
      const run = yield* keepRunning(
        "listener",
        command(program, []),
        (child) =>
          lines(child).pipe(
            Stream.runForEach(() => Deferred.succeed(up, undefined))
          ),
        { byStdin: true, last: () => true }
      ).pipe(Effect.forkScoped)
      yield* Deferred.await(up)
      yield* Fiber.interrupt(run)
      expect(readFileSync(join(dirname(program), "heard"), "utf8")).toBe(
        "heard\n"
      )
    }).pipe(Effect.scoped, Effect.provide(NodeServices.layer))
)

it.live(
  "the engine's first line gives its address and its door, and the window's end stops it",
  () =>
    Effect.gen(function* () {
      const program = script(
        `echo $$ > "$(dirname "$0")/pid"\n` +
          `echo '{"protocol":1,"port":4321,"secret":"s3","window":"/run/door"}'\n` +
          "exec sleep 60"
      )
      const [address, door] = yield* Engine.use((engine) =>
        Effect.all([engine.address, engine.door])
      ).pipe(
        Effect.provide(
          engineLayer().pipe(
            Layer.provide(Program.layer({ program })),
            Layer.provide(NodeServices.layer)
          )
        )
      )
      expect(address).toEqual({ url: "ws://127.0.0.1:4321/ws", secret: "s3" })
      expect(door).toBe("/run/door")
      const pid = Number(readFileSync(join(dirname(program), "pid"), "utf8"))
      expect(() => process.kill(pid, 0)).toThrow()
    })
)

it.live(
  "the window follows the engine with banda start; one that stopped as asked quits the window, one that crashed starts again",
  () =>
    Effect.gen(function* () {
      const program = script(
        `echo "$@" >> "$(dirname "$0")/runs"\n` +
          `echo '{"protocol":1,"port":1,"secret":"s","window":"/w"}'\n` +
          `[ "$(wc -l < "$(dirname "$0")/runs")" -ge 2 ] && exit 0\n` +
          "exit 1"
      )
      let quit = () => {}
      const quits = new Promise<void>((done) => {
        quit = done
      })
      yield* Effect.gen(function* () {
        yield* Engine.use((engine) => engine.address)
        yield* Effect.promise(() => quits)
      }).pipe(
        Effect.provide(
          engineLayer(Effect.succeed(Option.none()), {}, quit).pipe(
            Layer.provide(Program.layer({ program })),
            Layer.provide(NodeServices.layer)
          )
        )
      )
      const runs = readFileSync(join(dirname(program), "runs"), "utf8")
      expect(runs.trim().split("\n")).toEqual([
        "start --with-parent",
        "start --with-parent",
      ])
    })
)

it.live(
  "an engine stopped as asked, but not by Quit Banda, leaves the window up: the page hears it is stopped, and it starts again when asked",
  () =>
    Effect.gen(function* () {
      // Its first two runs end as `banda start` does for such a stop.
      const program = script(
        `echo "$@" >> "$(dirname "$0")/runs"\n` +
          `[ "$(wc -l < "$(dirname "$0")/runs")" -ge 3 ] || exit 3\n` +
          `echo '{"protocol":1,"port":4321,"secret":"s3","window":"/w"}'\n` +
          "exec sleep 60"
      )
      const quit = vi.fn()
      const runs = () =>
        readFileSync(join(dirname(program), "runs"), "utf8")
          .trim()
          .split("\n")
      yield* Effect.gen(function* () {
        const own = yield* OwnEngine
        const why = yield* Effect.flip(own.reached)
        expect(why).toBeInstanceOf(EngineStopped)
        expect(why.message).toBe("Banda is stopped on this machine")
        // Stopped, it stays so: asked again, the same, and no new run.
        expect((yield* Effect.flip(own.reached)).message).toBe(why.message)
        expect(runs()).toHaveLength(1)
        expect(quit).not.toHaveBeenCalled()
        // Started, twice over, it runs once; stopped again, it stays so,
        // with no Start left over to start it.
        yield* own.start
        yield* own.start
        expect((yield* Effect.flip(own.reached)).message).toBe(why.message)
        yield* Effect.sleep("300 millis")
        expect(runs()).toHaveLength(2)
        // Started again, the address asked next waits for it: never by
        // the secret, which no page gets, so a window with no key of its
        // own is not let in (#3577).
        yield* own.start
        const unkeyed = yield* Effect.flip(own.reached)
        expect(unkeyed).toBeInstanceOf(NotJoined)
        expect(unkeyed.message).toContain("this window has no key of its own")
        expect(runs()).toHaveLength(3)
        expect(quit).not.toHaveBeenCalled()
      }).pipe(
        Effect.provide(
          engineLayer(Effect.succeed(Option.none()), {}, quit).pipe(
            Layer.provide(Program.layer({ program })),
            Layer.provide(NodeServices.layer)
          )
        )
      )
    })
)

it("this device's key signs only a hello of Banda's page to the door that proves its machine's host key", () => {
  const hello = (hostKey: string, origin: string) =>
    `banda-door/hello/1\ndoor-nonce\n${hostKey}\n${origin}\nmine`
  const own = "app://banda"
  // What is a hello and what is none is `helloTo`'s, with its own test
  // in the contract: here, the origins this window signs from.
  expect(helloTo(hello("H0ST", own), "H0ST", own)).toBe(true)
  expect(helloTo(hello("H0ST", "https://elsewhere.example"), "H0ST", own)).toBe(
    false
  )
  // The page served for development signs from its own origin, and
  // only it: neither Banda's nor another on this machine (#3577).
  const dev = "http://localhost:5173"
  expect(helloTo(hello("H0ST", dev), "H0ST", dev)).toBe(true)
  expect(helloTo(hello("H0ST", "app://banda"), "H0ST", dev)).toBe(false)
  expect(helloTo(hello("H0ST", "http://localhost:5174"), "H0ST", dev)).toBe(
    false
  )
})

it("a try at pairing refused as a conflict says the window's key is taken; anything else says the engine's words", () => {
  const taken = new EngineRefused({
    code: "conflict",
    message:
      "This key is paired already, as Elsewhere. Remove that device first.",
  })
  expect(notLetInBy(taken)).toEqual({
    cause: "taken",
    said: "This key is paired already, as Elsewhere. Remove that device first.",
  })
  const other = new EngineRefused({ code: "forbidden", message: "Not you." })
  expect(notLetInBy(other)).toEqual({ cause: "other", said: "Not you." })
  expect(notLetInBy(new Error("closed"))).toEqual({
    cause: "other",
    said: "closed",
  })
})

/** This machine's engine, as a window with a key reaches one whose
 * first line says `door`, after its port and secret. */
const keyedOwn = (door: string) => {
  const program = script(
    `echo '{"protocol":1,"port":4321,"secret":"s3","window":"/w"${door}}'\n` +
      "exec sleep 60"
  )
  const key = windowKey(dirname(program))
  return engineLayer(Effect.succeed(Option.none()), {}, () => {}, key).pipe(
    Layer.provide(Program.layer({ program })),
    Layer.provide(NodeServices.layer)
  )
}

const openClient = () =>
  vi.spyOn(Client.prototype, "watch").mockImplementation((hear) => {
    hear({ state: "open", boot: "test", engine: "test", modules: [] })
    return () => {}
  })

for (const result of ["success", "refusal"] as const)
  it.live(
    `a late pairing ${result} from a previous run cannot replace the current engine's door or device (#3079)`,
    () =>
      Effect.gen(function* () {
        const stop = yield* Deferred.make<number>()
        const end = yield* Deferred.make<number>()
        const { spawner } = fakeSpawner(
          (run) => Deferred.await(run === 0 ? stop : end),
          (run) =>
            JSON.stringify({
              protocol: 1,
              port: 1,
              secret: "test",
              window: "/w",
              door: 5500 + run,
              host_key: "host-" + run,
            })
        )
        const program = script("")
        const key = windowKey(dirname(program))
        const device = (id: string) => ({
          id,
          name: "Window",
          kind: "desktop" as const,
          key: key.public,
          added_at: 1,
          here: true,
        })
        let answer!: () => void
        const late = new Promise<ReturnType<typeof device>>((done, fail) => {
          answer = () =>
            result === "success"
              ? done(device("old"))
              : fail(new Error("old run"))
        })
        const watch = openClient()
        const command = vi
          .spyOn(Client.prototype, "command")
          .mockReturnValueOnce(late)
          .mockReturnValueOnce(late)
          .mockResolvedValueOnce(device("new"))
        yield* Effect.gen(function* () {
          const own = yield* OwnEngine
          yield* soon(() => expect(command).toHaveBeenCalledTimes(1))
          yield* own.pair
          yield* soon(() => expect(command).toHaveBeenCalledTimes(2))
          yield* Deferred.succeed(stop, 3)
          expect(yield* Effect.flip(own.reached)).toBeInstanceOf(EngineStopped)
          yield* own.start
          const current = {
            url: "ws://127.0.0.1:5501/ws",
            door: { device: "new", hostKey: "host-1" },
          }
          expect(yield* own.reached).toEqual(current)
          // Both answers from the first run, on start and on request,
          // reach main after the next run has paired the window.
          answer()
          yield* Effect.yieldNow
          expect(yield* own.reached).toEqual(current)
          expect((yield* own.here).state).toBe("live")
        }).pipe(
          Effect.ensuring(Deferred.succeed(end, 0)),
          Effect.provide(
            engineLayer(Effect.succeed(Option.none()), {}, () => {}, key).pipe(
              Layer.provide(Program.layer({ program })),
              Layer.provide(
                Layer.succeed(ChildProcessSpawner.ChildProcessSpawner, spawner)
              ),
              Layer.provide(NodeServices.layer)
            )
          ),
          Effect.ensuring(
            Effect.sync(() => {
              watch.mockRestore()
              command.mockRestore()
            })
          )
        )
      })
  )

it.live(
  "the window logs each retry of the same pairing refusal without the engine's secret or key",
  () =>
    Effect.gen(function* () {
      const log: string[] = []
      const said = (line: string) => {
        log.push(line)
      }
      const refused = new EngineRefused({
        code: "forbidden",
        message: "No entry.",
      })
      const spies = [
        vi.spyOn(console, "info").mockImplementation(said),
        vi.spyOn(console, "error").mockImplementation(said),
        openClient(),
        vi.spyOn(Client.prototype, "command").mockRejectedValue(refused),
      ]
      try {
        yield* Effect.gen(function* () {
          const own = yield* OwnEngine
          const why = yield* Effect.flip(own.reached)
          expect(why.message).toContain("No entry.")
          const failures = () =>
            log.filter((one) => one.includes("failed code=forbidden"))
          while (failures().length < 2) yield* Effect.sleep("20 millis")
          const start = "banda: pairing window machine=local device=unknown"
          expect(log.filter((one) => one === `${start} attempt`)).toHaveLength(
            2
          )
          expect(failures()).toEqual(
            Array(2).fill(`${start} failed code=forbidden words="No entry."`)
          )
          expect(log.join("\n")).not.toMatch(/s3|H0ST/)
        }).pipe(
          Effect.provide(keyedOwn(',"door":1,"host_key":"H0ST"')),
          Effect.timeout("8 seconds")
        )
      } finally {
        for (const spy of spies) spy.mockRestore()
      }
    }),
  { timeout: 12_000 }
)

it.live(
  "a window with a key gives its page no secret for an engine with no door: it says it was not let in, why, and what to do, and signs nothing for it",
  () =>
    Effect.gen(function* () {
      const own = yield* OwnEngine
      const why = yield* Effect.flip(own.reached)
      expect(why).toBeInstanceOf(NotJoined)
      expect(why.message).toBe(
        "Banda on this machine has not let this window in: its engine is older than this window. Quit Banda and open it again."
      )
      // The page is told so, why, and in the same words.
      expect(yield* own.here).toEqual({
        name: "",
        state: "refused",
        why: why.message,
        notLetIn: {
          cause: "older",
          said: "its engine is older than this window",
        },
      })
      const refused = yield* Effect.flip(
        own.sign("banda-door/hello/1\nn\nH0ST\napp://banda\nm")
      )
      expect(refused.message).toContain("signs only its hello")
    }).pipe(Effect.provide(keyedOwn("")))
)

it.live(
  "a window with a key gives its page no secret where it cannot pair at the door: after a try's 10 s, it says it was not let in",
  () =>
    Effect.gen(function* () {
      const own = yield* OwnEngine
      const why = yield* Effect.flip(own.reached).pipe(
        Effect.timeout("12 seconds")
      )
      expect(why).toBeInstanceOf(NotJoined)
      expect(why.message).toContain("its engine did not answer.")
      expect(yield* own.here).toEqual({
        name: "",
        state: "refused",
        why: why.message,
        notLetIn: { cause: "silent", said: "its engine did not answer." },
      })
      // What main asks as this device waits for the pairing instead.
      expect(
        yield* own.joined.pipe(Effect.timeoutOption("500 millis"))
      ).toEqual(Option.none())
    }).pipe(Effect.provide(keyedOwn(',"door":1,"host_key":"H0ST"'))),
  { timeout: 20_000 }
)

it.live(
  "the engine is told to the page as this machine with no name: a window with no key of its own is not let in, in words, and never given the secret",
  () =>
    Effect.gen(function* () {
      const own = yield* OwnEngine
      const why = yield* Effect.flip(own.reached)
      const refused = {
        name: "",
        state: "refused",
        why: why.message,
        notLetIn: { cause: "other", said: "this window has no key of its own" },
      }
      expect(why.message).toContain("this window has no key of its own")
      expect(yield* own.here).toEqual(refused)
      expect(yield* own.heres.pipe(Stream.runHead)).toEqual(
        Option.some(refused)
      )
    }).pipe(
      Effect.provide(
        engineLayer().pipe(
          Layer.provide(
            Program.layer({
              program: script(
                `echo '{"protocol":1,"port":4321,"secret":"s3","window":"/w"}'\n` +
                  "exec sleep 60"
              ),
            })
          ),
          Layer.provide(NodeServices.layer)
        )
      )
    )
)

it.live(
  "the engine starts with the PATH it is given, as the login shell's",
  () =>
    Effect.gen(function* () {
      const program = script(
        `printenv PATH > "$(dirname "$0")/path"\n` +
          `echo '{"protocol":1,"port":1,"secret":"s","window":"/w"}'\n` +
          "exec sleep 60"
      )
      const path = `/Users/p/.local/bin:${process.env.PATH}`
      yield* Engine.use((engine) => engine.address).pipe(
        Effect.provide(
          engineLayer(Effect.succeed(Option.some(path))).pipe(
            Layer.provide(Program.layer({ program })),
            Layer.provide(NodeServices.layer)
          )
        )
      )
      expect(readFileSync(join(dirname(program), "path"), "utf8").trim()).toBe(
        path
      )
    })
)

/** Quit Banda's stop of the engine, its `banda` `program`. */
const stopOf = (program: string) =>
  Stop.layer.pipe(
    Layer.provide(Program.layer({ program })),
    Layer.provide(NodeServices.layer)
  )

it.live(
  "Quit Banda runs banda stop --force; macOS's Quit runs banda stop, which says whether Agents work and stopped nothing",
  () =>
    Effect.gen(function* () {
      // Without --force it refuses, as `banda stop` with no terminal to
      // ask in does while Agents work (engine/src/control.rs).
      const working = script(
        `echo "$@" >> "$(dirname "$0")/runs"\n` +
          `[ "$2" = "--force" ] && exit 0\n` +
          `echo '{"error":{"code":"conflict","message":"An Agent works on this computer. Quitting Banda stops it too."}}'\n` +
          "exit 1"
      )
      const asks = yield* Stop.use((stop) =>
        Effect.andThen(stop.engine, stop.unlessWorking)
      ).pipe(Effect.provide(stopOf(working)))
      expect(asks).toBe(true)
      const runs = readFileSync(join(dirname(working), "runs"), "utf8")
      expect(runs.trim().split("\n")).toEqual(["stop --force", "stop"])
      // With none at work it stopped the engine; one that refuses for
      // another reason, breaks, or does not run could not: Banda quits.
      for (const program of [
        script("exit 0"),
        script(`echo '{"error":{"code":"forbidden","message":"No."}}'\nexit 1`),
        script("exit 2"),
        join(dirname(working), "missing"),
      ])
        expect(
          yield* Stop.use((stop) => stop.unlessWorking).pipe(
            Effect.provide(stopOf(program))
          )
        ).toBe(false)
    })
)
