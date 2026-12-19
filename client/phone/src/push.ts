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

import type { Native } from "./link"
import { taskOf } from "./screens"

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
  /** This phone's token at the system's push service. */
  pushToken?: () => Promise<string>
  /** What a machine is told of the device's keys for pushes, as JSON: a
   * `Subscription` but for its endpoint. The keys are made on first use. */
  pushSays?: () => string
  /** Where the tap that brought the app up goes, once: a push's `to`. */
  pushTapped?: () => string | null
  addListener: Native["addListener"] &
    ((
      event: "onPushTapped",
      listener: (tapped: { to: string }) => void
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
}

/** What the phone keeps of its pushes: what the Person said, and the
 * address the gateway gave for a token and a push key. No secret. */
type Kept = {
  said?: "on" | "later"
  token?: string
  key?: string
  endpoint?: string
}

const KEPT = "push.json"

const posted = async (url: string, body: unknown): Promise<unknown> => {
  const answer = await fetch(url, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  })
  if (!answer.ok) throw new Error(`the gateway answered ${answer.status}`)
  return answer.json()
}

const text = (value: unknown): value is string =>
  typeof value === "string" && value !== ""

export type Pushes = {
  stand: () => Promise<Stand>
  /** From the Person's tap: the system asks them, then `engine`'s
   * machine is told where a push finds this phone. Says how pushes stand
   * after; a machine not told now is told as the link next opens. */
  turnOn: (engine: Engine) => Promise<Stand>
  /** The Person put it off: they are not asked again. */
  later: () => void
  /** Tells `engine`'s machine where a push finds this phone, which has
   * them on: as its link opens, each machine once. The token and the
   * address are asked for again, so one the system changed is said. */
  keep: (engine: Engine) => Promise<void>
}

export function pushes({ native, leave, post = posted }: Ports): Pushes {
  const gateway = (): string | undefined => {
    const said = native.pushGateway?.()
    return text(said) && native.pushToken && native.pushSays
      ? said.replace(/\/+$/, "")
      : undefined
  }
  const kept = (): Kept => {
    try {
      const read: unknown = JSON.parse(native.read(KEPT) ?? "null")
      return read && typeof read === "object" ? (read as Kept) : {}
    } catch {
      return {}
    }
  }
  const keep = (next: Kept) => native.write(KEPT, JSON.stringify(next))

  const stand = async (): Promise<Stand> => {
    if (!gateway()) return "none"
    const { said } = kept()
    if (said === "later") return "later"
    if (said !== "on") return "ask"
    return (await leave.has()) ? "on" : "denied"
  }

  /** Where a push finds this phone: the address the gateway gave for
   * its token and its push key, asked for anew as either changes. */
  const subscription = async (at: string): Promise<Subscription> => {
    const token = await native.pushToken!()
    const says = JSON.parse(native.pushSays!()) as Partial<Subscription>
    const { p256dh, auth, key, signs } = says
    if (![p256dh, auth, key, signs].every(text))
      throw new Error("the link gave no keys for pushes")
    const had = kept()
    const same = had.token === token && had.key === key && text(had.endpoint)
    let endpoint = same ? had.endpoint! : undefined
    if (!endpoint) {
      const given = await post(`${at}/subscriptions`, { token, key })
      const said = (given as { endpoint?: unknown } | null)?.endpoint
      if (!text(said) || !said.startsWith("https://"))
        throw new Error("the gateway gave no address")
      endpoint = said
      keep({ ...had, token, key, endpoint })
    }
    return { endpoint, p256dh: p256dh!, auth: auth!, key: key!, signs: signs! }
  }

  /** The machines told, since the app started or pushes were turned on. */
  let told = new WeakSet<Engine>()
  const tell = async (engine: Engine): Promise<void> => {
    const at = gateway()
    if (!at || told.has(engine)) return
    await engine.command("network.push_to", {
      subscription: await subscription(at),
    })
    told.add(engine)
  }

  return {
    stand,
    turnOn: async (engine) => {
      if (!gateway()) return "none"
      keep({ ...kept(), said: "on" })
      // First, while the tap still counts.
      if (!(await leave.ask())) return "denied"
      told = new WeakSet()
      await tell(engine).catch(() => undefined)
      return "on"
    },
    later: () => keep({ ...kept(), said: "later" }),
    keep: async (engine) => {
      if ((await stand()) === "on") await tell(engine)
    },
  }
}

/**
 * The Task a push's tap goes to: its `to`, `./#go/<what>`, names what the
 * machine's App opens, in base64url, as the page reads it
 * (`client/web`'s `PushTap`). None for a push that names no Task.
 */
export function tapped(
  to: unknown
): { project: ProjectId; task: string } | undefined {
  const said = typeof to === "string" && /#go\/([\w-]{1,4096})$/.exec(to)?.[1]
  if (!said) return undefined
  try {
    const opens = JSON.parse(new TextDecoder().decode(bytesOf(said))) as {
      project?: unknown
      pane?: { kind?: unknown; args?: unknown }
    } | null
    const { project, pane } = opens ?? {}
    if (!text(project) || !pane || typeof pane.kind !== "string")
      return undefined
    const args = pane.args && typeof pane.args === "object" ? pane.args : {}
    const task = taskOf({
      kind: pane.kind,
      args: args as { [key: string]: unknown },
    })
    return task ? { project: project as ProjectId, task } : undefined
  } catch {
    return undefined
  }
}
