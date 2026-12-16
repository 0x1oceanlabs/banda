/**
 * The window's end of the kernel's road (ADR 0029, decision 2): main
 * holds `window.requests` as one of the engine's clients, from when it
 * starts, saying it can act for the Person and drive Banda's browser, and
 * answers each request with the handler of the module it names
 * (modules.ts), by `window.answer`. The page has no part in it: a
 * module's engine part asks main, which holds the module's pages. As its
 * Person touches it, focus or input in its pages but the browser's tabs,
 * main says so by `window.touched`, at most once in `TOUCH`: the engine
 * then asks this window before another device's.
 */
import type { JsonValue, Refusal, WindowRequest } from "@banda/contract"
import { type Asked, Engine, type Refused } from "@banda/desktop-kit"
import { app, type WebContents, webContents } from "electron"
import { Cause, Effect, FiberSet, Layer, Option, Queue, Stream } from "effect"

/** At most one touch is said in this many ms: the engine keeps only the
 * last, and a Person who types says none of it. */
export const TOUCH = 5000

/** The input that is the Person's touch; a pointer passing over is not. */
const TOUCHES = new Set([
  "rawKeyDown",
  "keyDown",
  "mouseDown",
  "mouseWheel",
  "touchStart",
])

/** Why a handler gave no answer: what it refused, that it took too
 * long, or that it broke. */
const refusalOf = (cause: Cause.Cause<Refused | Cause.TimeoutError>): Refusal =>
  Option.match(Cause.findErrorOption(cause), {
    onSome: (error) =>
      Cause.isTimeoutError(error)
        ? { code: "conflict", message: "Banda's window took too long." }
        : { code: error.code ?? "conflict", message: error.message },
    onNone: () => ({
      code: "internal",
      message: "Banda's window broke while it answered.",
    }),
  })

/** Holds the road while main runs; `asked` is each module's answers,
 * under its name. */
export const roadLayer = <R>(asked: Readonly<Record<string, Asked<R>>>) =>
  Layer.effectDiscard(
    Effect.gen(function* () {
      const client = yield* Engine.use((engine) => engine.client)
      const run = yield* FiberSet.makeRuntimePromise()
      // An engine from before knows no touch, and says so: nothing to do.
      const touched = Effect.ignore(
        Effect.tryPromise(() => client.call("window.touched", {}))
      )
      // The first is said at once, and one in the `TOUCH` after it once
      // that has passed, so the last touch is never lost.
      let timing = false
      let again = false
      const touch = (): void => {
        if (timing) {
          again = true
          return
        }
        timing = true
        void run(
          touched.pipe(
            Effect.andThen(Effect.sleep(TOUCH)),
            Effect.andThen(
              Effect.sync(() => {
                timing = false
                if (again) {
                  again = false
                  touch()
                }
              })
            )
          )
        )
      }
      const heard = (_event: unknown, input: Electron.InputEvent) => {
        if (TOUCHES.has(input.type)) touch()
      }
      const watched = new Set<WebContents>()
      // A tab of the browser is left out: an Agent's hands type there too.
      const watch = (contents: WebContents) => {
        if (contents.getType() === "webview") return
        watched.add(contents)
        contents.on("input-event", heard)
        contents.once("destroyed", () => watched.delete(contents))
      }
      const created = (_event: unknown, contents: WebContents) =>
        watch(contents)
      webContents.getAllWebContents().forEach(watch)
      app.on("web-contents-created", created)
      app.on("browser-window-focus", touch)
      yield* Effect.addFinalizer(() =>
        Effect.sync(() => {
          app.off("web-contents-created", created)
          app.off("browser-window-focus", touch)
          for (const contents of watched) contents.off("input-event", heard)
        })
      )
      // The client hears the stream again after the engine restarts; it
      // ends only when this session takes the road again, or its Person's
      // role no more gives it, which the owner's always does.
      const requests = Stream.callback<WindowRequest>((queue) =>
        Effect.acquireRelease(
          Effect.sync(() =>
            client.stream(
              undefined,
              "window.requests",
              { can: ["act", "browser"] },
              (request) => Queue.offerUnsafe(queue, request),
              (refusal) => {
                if (refusal)
                  console.error(`The window's road: ${refusal.message}`)
                Queue.endUnsafe(queue)
              }
            )
          ),
          (stop) => Effect.sync(stop)
        )
      )
      const answer = (request: WindowRequest) =>
        Effect.gen(function* () {
          const dot = request.method.indexOf(".")
          const handler =
            asked[request.method.slice(0, dot)]?.[request.method.slice(dot + 1)]
          const answered = yield* handler
            ? handler(request).pipe(
                // Past the engine's time no one hears the answer: the
                // handler stops, and what it holds goes.
                Effect.timeout(request.within),
                Effect.matchCause({
                  onSuccess: (ok) => ({ ok: ok as JsonValue }),
                  onFailure: (cause) => ({ error: refusalOf(cause) }),
                })
              )
            : Effect.succeed({
                error: {
                  code: "not_found",
                  message: `Banda's window answers no "${request.method}".`,
                } satisfies Refusal,
              })
          // The engine may have gone since: the asking call hears that.
          yield* Effect.ignore(
            Effect.tryPromise(() =>
              client.call("window.answer", { request: request.id, ...answered })
            )
          )
        })
      yield* Effect.forkScoped(
        requests.pipe(
          Stream.mapEffect(answer, { concurrency: "unbounded" }),
          Stream.runDrain
        )
      )
    })
  )
