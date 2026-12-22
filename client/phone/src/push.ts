/**
 * Pushes to this phone (ADR 0081, decision 6; ADR 0202; #4462): a machine
 * tells the phone that a Task needs its Person while the app is behind.
 *
 * A machine pushes as to a browser: sealed to keys the device made, to an
 * address a push service gave it (`network.push_to`, the contract's
 * `Subscription`). A phone's push service is the system's, reached
 * through Banda's gateway: the phone says its token there and its push
 * key, and is given the address. The keys are the link's to make and the
 * system's to keep (`modules/banda-link`): of them the frame has only
 * what a machine is told.
 *
 * The frame only subscribes. Who is told, and the words, are the
 * machine's; a push is opened and shown by the system's own handler, with
 * the app not running.
 */
import { bytesOf, type Engine, type ProjectId } from "@banda/contract"
import type { Subscription } from "@banda/contract/network"
import { isProject, NEW } from "@banda/contract/one"

import type { Native } from "./link"
import { taskOf } from "./screens"
import type { Listed } from "./tasks"

/**
 * How pushes stand on this phone: this build takes `none`; the Person was
 * not asked yet (`ask`), put it off (`later`), turned them on and the
 * system shows them (`on`), or turned them on and the system does not
 * (`denied`).
 */
export type Stand = "none" | "ask" | "later" | "denied" | "on"

/** What the link's native module has for pushes, where the system and
 * the build have a push service: none of it elsewhere. */
export type PushNative = Pick<Native, "read" | "write"> & {
  /** The gateway's origin, `https://…`; none where this build has no
   * push service or names no gateway. */
  pushGateway?: () => string | null
  /** Opaque identity of the installed pairing. Android also checks it
   * while the frame is asleep and a notification arrives. */
  pushScope?: () => string | null
  /** Android's system settings include the app's own switch. */
  pushAllowed?: () => boolean
  /** VAPID header for handing the endpoint back to this gateway only. */
  pushRelease?: (scope: string) => Promise<string>
  /** This phone's token at the system's push service. */
  pushToken?: () => Promise<string>
  /** What a machine is told of the device's keys for pushes, as JSON: a
   * `Subscription` but for its endpoint. The keys are made on first use. */
  pushSays?: (scope: string) => Promise<string>
  /** Where the tap that brought the app up goes, once: a push's `to`. */
  pushTapped?: () => string | null
  addListener: Native["addListener"] &
    ((
      event: "onPushTapped" | "onPushToken",
      listener: () => void
    ) => { remove: () => void })
}

/** What pushes take from where they run. */
export type Ports = {
  native: PushNative
  /** The system's leave to show a notice: whether the app has it, and
   * the Person asked for it, which the system does from a tap alone. */
  leave: { has: () => Promise<boolean>; ask: () => Promise<boolean> }
  /** Sends `body` as JSON and gives the answer's; fails on a refusal. */
  post?: (url: string, body: unknown) => Promise<unknown>
  remove?: (url: string, authorization: string) => Promise<void>
}

/** What the phone keeps of its pushes: what the Person said, and the
 * address the gateway gave for a token and a push key. No secret. */
type Kept = {
  scope?: string
  /** Addresses of replaced pairings, until their return succeeds. */
  retired?: Retired[]
  said?: "on" | "later"
  endpoint?: string
  /** A machine may still have the subscription even after the endpoint
   * went back. An absent field is a phone that never subscribed. */
  subscribed?: true
}
type Retired = { scope: string; endpoint: string }

const KEPT = "push.json"
/** Recheck on launch and once a day in a long-lived app. A service
 * lets go of endpoints that haven't been used in a long time. */
const DAY = 86_400_000

async function request(url: string, options: RequestInit) {
  const stop = new AbortController()
  const late = setTimeout(() => stop.abort(), 30_000)
  try {
    const answer = await fetch(url, {
      ...options,
      signal: stop.signal,
      redirect: "error",
    })
    if (options.method === "DELETE" && [404, 410].includes(answer.status))
      return
    if (!answer.ok) throw new Error(`the gateway answered ${answer.status}`)
    if (options.method === "POST") return (await answer.json()) as unknown
  } finally {
    clearTimeout(late)
  }
}
const posted = (url: string, body: unknown) =>
  request(url, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  })
const removed = async (url: string, authorization: string) => {
  await request(url, { method: "DELETE", headers: { authorization } })
}

const text = (value: unknown): value is string =>
  typeof value === "string" && value !== ""

export type Pushes = {
  stand: () => Promise<Stand>
  /** Ask the system from the Person's tap. Opening the list does not
   * wait for a token, the gateway or a machine. */
  turnOn: () => Promise<Stand>
  /** The Person put it off: they are not asked again. */
  later: () => void
  /** Tells `engine`'s machine where a push finds this phone, which has
   * them on: as its link opens, once per address. The token and the
   * address are asked for again, so one the system changed is said.
   * Without a live machine the phone can still release its address. */
  keep: (engine?: Engine) => Promise<void>
}

export function pushes({
  native,
  leave,
  post = posted,
  remove = removed,
}: Ports): Pushes {
  // The build names a single HTTPS origin. A subscription, including
  // one kept by a previous build, belongs to that gateway alone.
  const at = native.pushGateway?.()?.replace(/\/+$/, "")
  const scope = (at && native.pushScope?.()) ?? ""
  const active = () => !!scope && native.pushScope?.() === scope
  const gateway =
    at &&
    scope &&
    /^https:\/\/[a-zA-Z0-9.-]+(?::[0-9]{1,5})?$/.test(at) &&
    native.pushToken &&
    native.pushRelease &&
    native.pushSays
      ? at
      : undefined
  const address = (value: unknown): value is string =>
    gateway !== undefined &&
    text(value) &&
    value.startsWith(`${gateway}/p/`) &&
    /^[\w-]{1,256}$/.test(value.slice(gateway.length + 3))
  const read = (): Kept & { retired: Retired[] } => {
    try {
      const value = JSON.parse(native.read(KEPT) ?? "{}") as Kept
      const retired = Array.isArray(value.retired)
        ? value.retired.filter(
            (one) => typeof one?.scope === "string" && address(one.endpoint)
          )
        : []
      return { ...value, retired }
    } catch {
      return { retired: [] }
    }
  }
  const write = (value: Kept) => native.write(KEPT, JSON.stringify(value))
  const kept = (): Kept => {
    const last = read()
    if (last.scope === scope) return last
    // Pair again can change the Person even on the same machine.
    // The new pairing inherits neither the choice nor the keys.
    const { retired } = last
    if (address(last.endpoint))
      retired.push({ scope: last.scope ?? "", endpoint: last.endpoint })
    return { retired }
  }
  const keep = (next: Kept) => {
    if (active()) write({ retired: kept().retired, ...next, scope })
  }
  const returning = new Set<string>()
  const giveBack = async (old: Retired) => {
    if (returning.has(old.endpoint)) return
    returning.add(old.endpoint)
    try {
      await remove(old.endpoint, await native.pushRelease!(old.scope))
      const last = read()
      write({
        ...last,
        retired: last.retired.filter((one) => one.endpoint !== old.endpoint),
      })
    } catch {
      // Another wake tries again. Old keys can sign a return but cannot
      // open messages for the new pairing.
    } finally {
      returning.delete(old.endpoint)
    }
  }
  const retire = () => {
    if (!gateway || !active()) return
    const last = kept()
    if (!last.retired?.length) return
    if (last.scope !== scope) keep(last)
    for (const old of last.retired) void giveBack(old)
  }

  const stand = async (): Promise<Stand> => {
    if (!gateway || !active()) return "none"
    const { said } = kept()
    if (said === "later") return "later"
    if (said !== "on") return "ask"
    return (await leave.has()) ? "on" : "denied"
  }

  // The token never goes to disk. A new process asks the gateway
  // again, which returns the same address while it still has it.
  let current: { token: string; at: number; sub: Subscription } | undefined
  const subscribe = async (): Promise<Subscription | undefined> => {
    const token = await native.pushToken!()
    if (
      current &&
      current.token === token &&
      Math.abs(Date.now() - current.at) < DAY
    )
      return current.sub
    const { p256dh, auth, key, signs } = JSON.parse(
      await native.pushSays!(scope)
    ) as Partial<Subscription>
    if (
      !text(token) ||
      !text(p256dh) ||
      !text(auth) ||
      !text(key) ||
      !text(signs)
    )
      throw new Error("the link gave no keys for pushes")
    // The system can take time to issue a token. Permission may already
    // have been withdrawn before the first registration leaves the phone.
    if ((await stand()) !== "on") return
    const given = await post(`${gateway}/subscriptions`, { token, key })
    const endpoint = (given as { endpoint?: unknown } | null)?.endpoint
    if (!address(endpoint)) throw new Error("the gateway gave no address")
    if (!active()) {
      // The old request completed after Pair again. Its answer cannot
      // overwrite the new choice, even if the gateway is now offline.
      const last = read()
      const old = { scope, endpoint }
      write({ ...last, retired: [...last.retired, old] })
      void giveBack(old)
      return
    }
    keep({ said: kept().said, endpoint, subscribed: true })
    const sub = { endpoint, p256dh, auth, key, signs }
    current = { token, at: Date.now(), sub }
    return sub
  }

  // Returning the address and withdrawing a machine's subscription are
  // independent. A later registration must wait for the return, since the
  // service can issue the same address for the same token again.
  let releasing: Promise<void> | undefined
  const release = async (endpoint: string) => {
    try {
      await remove(endpoint, await native.pushRelease!(scope))
      keep({ said: kept().said, subscribed: true })
    } catch {
      // The address stays on disk for the next wake.
    } finally {
      releasing = undefined
    }
  }

  // A permission can change while a request is away. Recheck before
  // handing a new address to a machine, including after a failed POST.
  const sync = async (): Promise<Subscription | null | undefined> => {
    retire()
    let state = await stand()
    if (state === "on" && releasing) {
      await releasing
      state = await stand()
    }
    if (state === "on") {
      try {
        const sub = await subscribe()
        state = await stand()
        if (state === "on") return sub
      } catch (error) {
        state = await stand()
        if (state !== "denied") throw error
      }
    }
    if (state !== "denied") return
    const had = kept()
    if (!(had.subscribed || had.endpoint)) return
    current = undefined
    if (address(had.endpoint)) releasing ??= release(had.endpoint)
    return null
  }

  // Several links may open together. Share only the pending request.
  let reading: ReturnType<typeof sync> | undefined
  const told = new WeakMap<Engine, Subscription | null>()
  const tell = async (engine?: Engine) => {
    if (!engine && (await stand()) !== "denied") return retire()
    reading ??= sync().finally(() => {
      reading = undefined
    })
    const subscription = await reading
    if (subscription === undefined || !active()) return
    if (engine && told.get(engine) !== subscription) {
      // The machine may act even when its reply is lost. No earlier
      // confirmation can then stand in for the next command.
      told.delete(engine)
      await engine.command(
        "network.push_to",
        subscription ? { subscription } : {}
      )
      told.set(engine, subscription)
    }
    if (subscription === null) await releasing
  }
  // An overlapping wake can carry a newer permission, including while
  // this machine's previous command is still on its way.
  const pending = new Map<
    Engine | undefined,
    { again: boolean; done: Promise<void> }
  >()
  return {
    stand,
    turnOn: async () => {
      if (!gateway || !active()) return "none"
      const granted = await leave.ask()
      keep({ ...kept(), said: "on" })
      return granted ? "on" : "denied"
    },
    later: () => {
      try {
        keep({ ...kept(), said: "later" })
      } catch {
        // The list still opens. The next launch may ask again.
      }
    },
    keep: (engine) => {
      const was = pending.get(engine)
      if (was) {
        was.again = true
        return was.done
      }
      const job = { again: false, done: Promise.resolve() }
      const run = async () => {
        try {
          do {
            job.again = false
            try {
              await tell(engine)
            } catch (error) {
              if (!job.again) throw error
            }
          } while (job.again)
        } finally {
          pending.delete(engine)
        }
      }
      job.done = run()
      pending.set(engine, job)
      return job.done
    },
  }
}

/** Link a granted permission to every machine, including one which
 * answers after the others. The gateway also needs to hear a withdrawal
 * when no machine is open. */
export function notifyMachines(pushes: Pick<Pushes, "keep">, visible = true) {
  const open = new Set<Engine>()
  const keep = (engine?: Engine) =>
    void pushes.keep(engine).catch(() => undefined)
  // The frame sees every machine in the Inbox. The single Pane shown
  // inside it does not hold the window's network.front (ADR 0196).
  const held = new Map<Engine, () => void>()
  const show = (engine: Engine) => {
    if (visible && !held.has(engine))
      held.set(
        engine,
        engine.stream(
          undefined,
          "network.front",
          {},
          () => {},
          () => {}
        )
      )
  }
  const hide = (engine: Engine) => {
    held.get(engine)?.()
    held.delete(engine)
  }
  // Even a single reconnect can discover a new token. All machines
  // need its address, including the ones that stayed connected.
  const refresh = () => {
    if (!open.size) keep()
    else for (const engine of open) keep(engine)
  }
  return {
    follow(engine: Engine) {
      const stop = engine.watch(({ state }) => {
        if (state !== "open") {
          hide(engine)
          open.delete(engine)
        } else if (!open.has(engine)) {
          open.add(engine)
          show(engine)
          refresh()
        }
      })
      return () => {
        stop()
        hide(engine)
        open.delete(engine)
      }
    },
    front(now: boolean) {
      visible = now
      for (const engine of open) (visible ? show : hide)(engine)
    },
    refresh,
  }
}

export type Tap = { project: ProjectId; task: string }

/** Wait for the lists (undefined), or discard an ambiguous tap (null).
 * A later removal of one match cannot tell us which one sent it. */
export function rowForTap(
  { rows, complete }: Pick<Listed, "rows" | "complete">,
  tap: Tap
) {
  const matches = rows?.filter(
    ({ project, task }) => project === tap.project && task.id === tap.task
  )
  if (matches && matches.length > 1) return null
  return complete ? matches?.[0] : undefined
}

/**
 * The Task a push's tap goes to: its `to`, `./#go/<what>`, names what the
 * machine's App opens, in base64url, as the page reads it
 * (`client/web`'s `PushTap`). None for a push that names no Task.
 */
export function tapped(to: unknown): Tap | undefined {
  const said =
    typeof to === "string" && /^\.\/#go\/([\w-]{1,4096})$/.exec(to)?.[1]
  if (!said) return undefined
  try {
    const opens = JSON.parse(new TextDecoder().decode(bytesOf(said))) as {
      project?: unknown
      pane?: { kind?: unknown; args?: unknown }
    } | null
    const { project, pane } = opens ?? {}
    if (!isProject(project) || !pane || typeof pane.kind !== "string")
      return undefined
    const args = pane.args && typeof pane.args === "object" ? pane.args : {}
    const task = taskOf({
      kind: pane.kind,
      args: args as { [key: string]: unknown },
    })
    return task && task !== NEW && /^[\w-]{1,256}$/.test(task)
      ? { project: project as ProjectId, task }
      : undefined
  } catch {
    return undefined
  }
}

/** The native side keeps the latest tap until consumed. Listen first so
 * a tap arriving as the screen opens is heard once on either path. */
export function hearTaps(native: PushNative, go: (to: Tap) => void) {
  if (!native.pushTapped) return
  const take = () => {
    const at = tapped(native.pushTapped?.())
    if (at) go(at)
  }
  const heard = native.addListener("onPushTapped", take)
  take()
  return () => heard.remove()
}
