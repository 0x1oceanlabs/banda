import type { App } from "./generated/App"
import type { Channel } from "./generated/Channel"
import type { ClientFrame } from "./generated/ClientFrame"
import type { CommandId } from "./generated/CommandId"
import { DOES, type Does } from "./generated/does"
import type { EngineFrame } from "./generated/EngineFrame"
import type { Event } from "./generated/Event"
import type { EventFilter } from "./generated/EventFilter"
import type { Fence } from "./generated/Fence"
import type { Named } from "./generated/Named"
import { NO_COPY } from "./generated/NO_COPY"
import type { Refusal } from "./generated/Refusal"
import type { ProjectId } from "./generated/ProjectId"
import { PROTOCOL } from "./generated/PROTOCOL"
import { PROTOCOL_RANGE } from "./generated/PROTOCOL_RANGE"
import type { JsonValue } from "./generated/serde_json/JsonValue"
import { AtDoor, type DoorKey } from "./door"
import { asked, type Hearing } from "./hearing"
import { newId } from "./ids"
import { Needs, versionSaid } from "./needs"
import { here, type Socket } from "./runs"
import { LOST, Lost, perhaps, Refused, Unreachable } from "./outcome"
import type {
  Answer,
  CommandCall,
  MethodOf,
  Params,
  ReadMethod,
} from "./methods"

export { PROTOCOL }
export type { DoorKey }

/**
 * Where the engine listens, and how this client proves who it is there:
 * at the API, by the secret that names the machine's owner, as a program
 * on that machine holds it; at the door, by its device's key (`door`).
 */
export type Address = ({ secret: string } | { door: DoorKey }) & {
  url: string
  /**
   * For tests only: how many ms later than it comes the client hears
   * what the engine says, its answers, events and stream pieces, in
   * order, as from a host far away. The desktop gives one only in a
   * development build, as `BANDA_TEST_LATENCY` says (ADR 0088, decision
   * 11).
   */
  latency?: number
}

/** The channels this build knows, so the compiler says when the contract
 * gains one. */
const CHANNELS: Readonly<Record<Channel, true>> = {
  stable: true,
  dev: true,
  local: true,
}

/** Whether `channel` is one this build knows: a newer engine's other word
 * reads as none, as the engine's own reader has it (`Channel::lenient`). */
const known = (channel: unknown): channel is Channel =>
  typeof channel === "string" && Object.hasOwn(CHANNELS, channel)

export type Status =
  | { state: "connecting" }
  | {
      state: "open"
      engine: string
      modules: string[]
      /** The ID this machine's modules are followed by, as a Project's
       * (ADR 0025, decision 1); none when no module is the machine's. */
      machine?: ProjectId
      /** This boot of the engine: another once it restarted, which ended
       * every session of the last. */
      boot: string
      /** Whether the fence around its Harnesses' programs holds (ADR 0083,
       * decision 1): what a new Thread's mode follows. None from an engine
       * that has none. */
      fence?: Fence
      /** What this machine is called and drawn by, as every window shows
       * it (ADR 0095); the stream `MACHINE_NAMED` says it again as it
       * changes. None from an engine that names it nothing. The page
       * cleans it before it draws it (ADR 0095, decision 2). */
      named?: Named
      /** Banda's version this engine was built as, and its build id (ADR
       * 0119, decision 6). None from an engine older than both. */
      version?: string
      build?: string
      /** Which Banda the engine is: the window wears its sign (ADR 0141,
       * decision 5). None from an engine older than the word. */
      channel?: Channel
      /** Each App the engine runs, and each part of the platform, with its
       * version and the major of the App API it is written to (ADR 0082,
       * decision 14); `apps.describe` says their methods. None from an
       * engine older than the list. */
      apps?: App[]
    }
  /** The connection broke; the client tries again after `retryIn` ms. */
  | { state: "lost"; retryIn: number }
  /** The machine the engine is on is out of reach (`Engine.away`): an
   * act fails at once, and the client tries nothing until it is woken
   * (`Engine.wake`). */
  | { state: "away" }
  /** The engine said goodbye, for example to an older window. */
  /** `signed`: at the door, the machine's own word, by the host key the
   * device paired with over this connection's nonce (ADR 0124). Only on
   * that does a device forget its key or pair again by itself: a pipe on
   * the way can say an unsigned one. `another`: the door proved a host
   * key, and not the paired one (#2057). */
  | { state: "refused"; refusal: Refusal; signed?: true; another?: true }

/**
 * Whether `method` acts, as the contract says of each of its methods (ADR
 * 0106, law 4): an act goes at most once, and fails at once while its
 * machine is away; a read may wait for the connection and go again. A
 * stream the contract does not list, the kernel's own `machine.named` and
 * `machine.power`, reads: it is the machine's, heard again on each
 * connection.
 */
function acts(method: string): boolean {
  return (DOES as Readonly<Record<string, Does>>)[method] === "act"
}

/** The engine's answer to one call, whole: its `ok`, a command's `at`,
 * and when it was so, `as_of`. */
type Result = Extract<EngineFrame, { type: "result" }>

/**
 * A read's answer, and when it was so (ADR 0082, decision 3; #1226): in
 * ms since the epoch by this machine's clock, from the engine's `as_of`
 * less how far its clock is ahead, or as it came, from an engine that
 * says none. A Pane shows a value from a machine away "as of" then.
 */
export type Read<T> = { value: T; as_of: number }

type Pending = {
  /** The method called, which a refusal may say the engine has not. */
  method: string
  resolve: (result: Result) => void
  reject: (error: Error) => void
  /** A command's, which may have run once it went. */
  command: boolean
  /** A call that acts, which may have run once it went. */
  act: boolean
  /** A call that fails as the connection breaks in its machine's words:
   * one that acts, or a read sent `once` as part of an act. */
  once: boolean
  /** A read's that waits for the engine to answer: asks it again, for the
   * same caller, as its connection is let go (`#letGo`). An act has none,
   * nor a read asked as part of one. */
  again?: () => void
  /** How often it was asked again so. */
  cut: number
}

/** How an ask waits for the engine to be open (`#opened`): a read waits,
 * while its machine is away too; an act, or a read asked as part of one,
 * waits while its machine is in reach and fails at once while it is away;
 * a command sent `once` goes now or fails. */
type Going = "read" | "act" | "now"

/**
 * A command's answer, and its place in the log of its scope (ADR 0082,
 * decision 4): the seq of the last fact it wrote, the same as the
 * `Event.seq` a client follows there. A view current at `at` shows what
 * the command did. `null` when it wrote no fact, as when it changed
 * nothing: there is nothing to wait to hear, and a read sent after the
 * answer shows what it did (#880). The fact at `at` is the command's
 * module's own, and a follow whose filter leaves out its kind or its
 * subject does not hear it.
 */
export type Answered<M extends MethodOf<"command">> = {
  answer: Answer<M>
  at: number | null
}

/**
 * How a command goes, beside what it says (`Engine.commandAt`). Each is
 * left out by default, and a caller names only what it needs.
 */
export type CommandOptions = {
  /** A Copy of the command's Project, by its name (ADR 0145): it acts in
   * the Copy's folder. `Engine.in` gives it to every call of a Pane. */
  copy?: string
  /**
   * Sent now, once at most: while the engine is not open it fails at
   * once, and when the connection breaks after it went, it fails then
   * and is not sent again once the engine is back. It fails with `Lost`,
   * or with `Unreachable` for an engine on another machine: while that
   * machine is away, or where the engine names it (`unreachable`), with
   * `may_have_run` once it went. For what must not land later than its caller said it failed,
   * as a Person's mark (ADR 0096, decision 8). One that reached the
   * engine before the break may still run, even after commands sent once
   * the engine is back, so it keeps no place in their order (ADR 0082,
   * decision 4): its fact then says so.
   */
  once?: boolean
  /**
   * The time past which it must not run, in ms since the epoch by this
   * machine's clock, as for a message that waited for its machine (ADR
   * 0105). It goes on the frame as `not_after`, in the host's time: plus
   * how far the host's clock is ahead, as its last `pong` said (`offset`),
   * else as the caller knew it (`ahead`), else as it is. The host refuses
   * it `expired` after, unless it ran: then it answers as it did. An older
   * host ignores it, so the caller drops it in time itself.
   */
  notAfter?: number
  /** How far the host's clock is ahead, in ms, as the caller knew it
   * before, for `notAfter` while this engine heard no `pong`: as for a
   * message kept across a restart. Read as the frame goes, so a `pong`
   * heard on the way wins. */
  ahead?: number
}

type Following = {
  project: ProjectId
  last: number
  filter: EventFilter
  onEvent: (event: Event) => void
  onEnd: (refusal?: Refusal) => void
  view: boolean
}

/** A command breaks off at most this often before its caller hears why;
 * one sent `once`, at the first break. */
const ATTEMPTS = 3
const FIRST_WAIT = 250
/** A parameter a method does not take is refused, never dropped (ADR
 * 0183, decision 9). */
// It reads all along, so its WebSocket answers the engine's pings (P2-4).
// Its version is read as it is made, as a client with no page says it as
// it starts (`runsOn`).
const hello = () =>
  ({
    type: "hello",
    protocol: PROTOCOL_RANGE.min,
    protocols: PROTOCOL_RANGE,
    ...versionSaid(),
    strict: true,
    pongs: true,
  }) as const
const LONGEST_WAIT = 5000

/**
 * How a client asks the engine of another machine whether it still
 * answers (ADR 0082, decision 11), in ms.
 */
export type Ping = {
  /** How often it pings while open: two pings in a row heard nothing
   * after, and the engine is stale and its connection let go. */
  every: number
  /** How long the engine may say nothing before an act asks it first. */
  quiet: number
  /** How long that asking waits for any answer before the engine is
   * stale. */
  within: number
}

/** As a window asks another machine's engine: a ping every 15 s; an act
 * after 5 s of quiet asks first, and hears an answer in 3 s or fails. */
export const PING: Ping = { every: 15_000, quiet: 5_000, within: 3_000 }

/** Pings in a row that heard nothing after them, and the engine is stale
 * and its connection let go. */
const MISSED = 2
/** The most doublings of `MISSED` for an open connection (`#pingEach`). */
const DOUBLED = 2
/** The most for a read cut off before: enough for 16 MiB, the most one
 * answers, on a slow link (`SLOW`). */
const READ_DOUBLED = 4
/** A slow link's bytes a ms: a large frame on its way out, as a picture
 * sent, holds the ping behind it that long. */
const SLOW = 50

/** `at`, by this machine's clock, by the host's that is `offset` ms ahead;
 * as it is while none was heard. */
const hostTime = (at: number | undefined, offset: number | undefined) =>
  at === undefined ? undefined : Math.round(at + (offset ?? 0))

/**
 * A window's connection to the engine: JSON frames over one WebSocket.
 *
 * - It connects at once, and again whenever the connection breaks, asking
 *   `address` each time: a restarted engine listens elsewhere. Each try
 *   waits longer than the last, up to 5 s; `wake` tries at once.
 * - A read made while the connection is down waits for it, while its
 *   machine is away too.
 * - An act is a command, or a call or a stream the contract says acts
 *   (`acts`; ADR 0106, law 4). While its machine is out of reach (`away`,
 *   ADR 0082, decision 16) it fails at once, in that machine's words
 *   (`Unreachable`), and is never sent later by itself. While its machine
 *   is in reach and the connection is only down, as a window starts or a
 *   live machine's link comes back, it waits for the connection and goes
 *   then, as a read does: it would go then had it been asked a moment
 *   later.
 * - An act on its way as the connection breaks fails then, as one that
 *   may have run, and is never asked again; a stream that acts ends with
 *   `may_have_run`. A command alone goes again with its ID, which keeps it
 *   from running twice, once the engine is back, while its machine is in
 *   reach; one sent `once` does not.
 * - A command sent `once` fails at once while the connection is down,
 *   and as it breaks; on another machine, in that machine's words.
 * - A subscription goes on after a reconnect from the last event it
 *   delivered, or the place the engine said it passed (`passed`), so a
 *   Pane sees no gap and no repeat.
 * - A stream that reads is heard again after a reconnect: from its start,
 *   or from where its caller says it was (its `params` as a function);
 *   one that acts, or is heard `once`, ends instead.
 * - An engine may be pinged (`ping`): one that answers nothing, its
 *   connection open or not, is stale until it is heard again, and an act
 *   to it fails as one to a machine away does. A connection silent for two
 *   pings is let go of and another made, as after a lost one: a dead road
 *   may never say it closed. A read on its way goes again on the new one,
 *   and the engine stays stale until it is heard. An engine no one else
 *   says is away is stale too once its connection ended and it is not
 *   heard again in a while (`staleOnLoss`), so an act asked as it stays
 *   down fails at once.
 */
export class Engine {
  readonly #address: () => Promise<Address>
  #socket: Socket | null = null
  /** Its `hello` went on this connection: what it follows and hears from
   * then on goes at once, before the engine's `welcome`. */
  #helloed = false
  /** The secret this connection said hello with, and the last one the
   * engine welcomed: one it welcomed and now refuses is an engine that
   * started again under another, whose address the client asks again. */
  #secret: string | undefined
  #welcomed: string | undefined
  // Part of the act that needs it: it is not asked again without it.
  readonly #needs = new Needs((method) =>
    this.#ask(method, null, { part: true })
  )
  #status: Status = { state: "connecting" }
  readonly #watchers = new Set<(status: Status) => void>()
  #nextId = 1
  readonly #pending = new Map<number, Pending>()
  readonly #following = new Map<number, Following>()
  readonly #hearing = new Map<number, Hearing>()
  #wait = FIRST_WAIT
  /** The next try, while the connection is lost. */
  #next: ReturnType<typeof setTimeout> | undefined
  #closed = false
  /** Why the machine is out of reach, while the status is `away`. */
  #why: Unreachable | undefined
  /** Each connect's number: one that `away` or a later one overtook
   * connects nothing. */
  #go = 0
  readonly #unreachable: (() => Unreachable) | undefined
  readonly #ping: Ping | undefined
  readonly #staleOnLoss: boolean
  /** One never heard is still starting, not lost (`staleOnLoss`). */
  readonly #starts: boolean
  /** Counts down from a connection's end to stale (`staleOnLoss`). */
  #losing: ReturnType<typeof setTimeout> | undefined
  /** Who hears it go stale, and answer again (`watchStale`). */
  readonly #staleWatchers = new Set<(stale: boolean) => void>()
  /** When it last heard the engine say anything, by this machine's clock. */
  #heard: number | undefined
  /** Whether it heard anything since its last ping. */
  #answered = true
  /** Pings in a row that heard nothing after them. */
  #missed = 0
  /** What this connection was given to send, and how much of that a ping
   * answered went after, in characters. */
  #given = 0
  #taken = 0
  /** Open connections let go in a row: none again once a ping is answered
   * later after the welcome than the last was silent, `#silence` ms. */
  #cuts = 0
  #silence = 0
  /** When this connection was welcomed. */
  #openedAt = 0
  #pinging: ReturnType<typeof setInterval> | undefined
  /** Each ping on its way, by its ID: when it went, and after how much
   * (`#given`). */
  readonly #pings = new Map<number, { at: number; after: number }>()
  #roundTrip: number | undefined
  #stale = false
  /** Each ask waiting for the connection to open, by how to fail it: an
   * act as the engine is stale, any as the client closes. */
  readonly #waiting = new Map<(why: Error) => void, Going>()
  /** An act's asking whether the engine answers, while it waits: heard,
   * or not as the connection ended first. */
  #probe:
    | {
        heard: Promise<boolean>
        answered: (heard: boolean) => void
        failed: (error: Error) => void
        timer: ReturnType<typeof setTimeout>
      }
    | undefined
  #offset: number | undefined

  /**
   * `address` says where the engine listens now. It may throw
   * `Unreachable` while the engine's machine is out of reach: the engine
   * is then `away` until woken. `unreachable` names the machine of an
   * engine on another one: an act, or a read sent `once`, that the
   * connection lost fails with it, not `Lost`, as that machine may be gone
   * before the client is told so, and so does one while it is stale. With
   * `ping`, the engine is asked whether it still answers (ADR 0082,
   * decision 11). `staleOnLoss` is for an engine no one else says is
   * away, as a device's own machine's (ADR 0124): its connection says
   * it. Once it was heard, a connection that ends, and is not heard again
   * within `ping.within` (`PING`'s where it has no ping), leaves it stale
   * while it tries again, until it is heard again: an act fails at once,
   * in its machine's words, and never waits for the engine to be back.
   * Back sooner, it was never out of reach, and a command cut off goes
   * again, as on any connection that breaks. One never heard is still
   * starting, as the device itself starts its own machine's; `"unheard"`
   * is for a machine no one starts, as a browser's others: never heard,
   * it is lost as any.
   */
  constructor(
    address: () => Promise<Address>,
    {
      unreachable,
      ping,
      staleOnLoss = false,
    }: {
      unreachable?: () => Unreachable
      ping?: Ping
      staleOnLoss?: boolean | "unheard"
    } = {}
  ) {
    this.#address = address
    this.#unreachable = unreachable
    this.#ping = ping
    this.#staleOnLoss = staleOnLoss !== false
    this.#starts = staleOnLoss === true
    void this.#connect()
  }

  get status(): Status {
    return this.#status
  }

  /**
   * Whether the engine answers nothing (ADR 0082, decision 11): two pings
   * in a row heard nothing after them, an act asked first and heard
   * nothing in time, or its connection ended where that says so
   * (`staleOnLoss`). Its connection may still be open, or another on its
   * way: an act fails at once, one on its way fails as one that may have
   * run, and a read waits. It is no more as soon as the engine says
   * anything, or is away.
   */
  get stale(): boolean {
    return this.#stale
  }

  /** Hears the engine go stale (`stale`), and answer again; returns how
   * to stop. Not as it is told away (`away`), which whoever tells it
   * knows. */
  watchStale(watcher: (stale: boolean) => void): () => void {
    this.#staleWatchers.add(watcher)
    return () => this.#staleWatchers.delete(watcher)
  }

  #sayStale(): void {
    for (const watcher of this.#staleWatchers) watcher(this.#stale)
  }

  /** When the client last heard the engine say anything, in ms since the
   * epoch by this machine's clock; none before it first did. */
  get heard(): number | undefined {
    return this.#heard
  }

  /** How far the engine's clock is ahead of this machine's, in ms, as its
   * last `pong` said, with half the way there and back taken off; none
   * before one. */
  get offset(): number | undefined {
    return this.#offset
  }

  /** How long the engine's last `pong` took to come after its ping, in
   * ms; none before one. */
  get roundTrip(): number | undefined {
    return this.#roundTrip
  }

  /** Hears every change of status, starting with the current one. */
  watch(watcher: (status: Status) => void): () => void {
    this.#watchers.add(watcher)
    watcher(this.#status)
    return () => this.#watchers.delete(watcher)
  }

  /**
   * Calls a method that is not a command; see {@link command} for one. A
   * call that acts fails at once while its machine is away, and as one
   * that may have run where the connection breaks on its way (`Engine`).
   * One that reads waits for the connection, unless it is sent `once`, as
   * part of an act, as a gesture's reads before its act are (ADR 0106, law
   * 4): then it fails as that act would, at once while its machine is away
   * and as the connection breaks, as not done, so the gesture is refused
   * whole and never completes later by itself.
   */
  call<M extends MethodOf<"call">>(
    method: M,
    params: Params<M>,
    options: { project?: ProjectId; once?: boolean; copy?: string } = {}
  ): Promise<Answer<M>> {
    return this.#call(method, params, options)
  }

  /**
   * Reads, as {@link call} does a method that reads, and gives its answer
   * with when it was so (`Read`).
   */
  async read<M extends ReadMethod>(
    method: M,
    params: Params<M>,
    options: { project?: ProjectId; once?: boolean; copy?: string } = {}
  ): Promise<Read<Answer<M>>> {
    const result = await this.#ask(method, params, options)
    const said = result.as_of?.at
    return {
      value: (result.ok ?? null) as Answer<M>,
      as_of:
        said === undefined
          ? Date.now()
          : Math.round(said - (this.#offset ?? 0)),
    }
  }

  async #call<T>(
    method: string,
    params: unknown,
    options: { project?: ProjectId; once?: boolean; copy?: string }
  ): Promise<T> {
    const result = await this.#ask(method, params, options)
    return (result.ok ?? null) as T
  }

  /** Calls `method`, and gives the engine's answer whole. A command's
   * `sent` hears that it went. */
  async #ask(
    method: string,
    params: unknown,
    options: {
      project?: ProjectId
      copy?: string
      command?: CommandId
      once?: boolean
      notAfter?: number
      ahead?: number
      sent?: () => void
      /** Asked before an act, as part of it. */
      part?: boolean
      /** How often it was asked again, as its connection was let go. */
      cut?: number
    }
  ): Promise<Result> {
    const command = options.command !== undefined
    const once = options.once ?? false
    const act = !command && acts(method)
    const cut = options.cut ?? 0
    const going = command
      ? once
        ? "now"
        : "act"
      : act || once
        ? "act"
        : "read"
    await this.#ready(going)
    const lacking = await this.#needs.of(method, params)
    if (lacking) throw new Refused(lacking, { unsent: true })
    // Its connection ended as it was about to go, as one asked by who
    // hears the engine go stale: it waits again, or fails, as any.
    if (this.#status.state !== "open") return this.#ask(method, params, options)
    const id = this.#nextId++
    const answer = new Promise<Result>((resolve, reject) =>
      this.#pending.set(id, {
        method,
        resolve,
        reject,
        command,
        act,
        once: act || once,
        cut,
        ...(going === "read" &&
          !options.part && {
            again: () =>
              void this.#ask(method, params, {
                ...options,
                cut: Math.min(cut + 1, READ_DOUBLED),
              }).then(resolve, reject),
          }),
      })
    )
    this.#send({
      type: "call",
      id,
      method,
      project: options.project,
      ...(options.copy !== undefined && { copy: options.copy }),
      command: options.command,
      not_after: hostTime(options.notAfter, this.#offset ?? options.ahead),
      params: params as JsonValue,
    })
    options.sent?.()
    return answer
  }

  /**
   * Runs a command once. It carries one ID, and goes again with that ID
   * when the connection breaks, so the engine runs it at most once. An ID
   * chosen earlier, as a Pane's args keep one, keeps it once across
   * windows and reloads.
   */
  async command<M extends MethodOf<"command">>(
    method: M,
    params: Params<M>,
    project?: ProjectId,
    command: CommandId = newId()
  ): Promise<Answer<M>> {
    const { answer } = await this.commandAt(method, params, project, command)
    return answer
  }

  /**
   * Runs a command as {@link command} does, and gives its answer with its
   * place in the log, `at`: a client that has heard its scope's log up to
   * `at` has heard what the command did, and a command answered with none
   * wrote nothing there to hear (ADR 0082, decision 4). A session's
   * commands to one scope commit in the order sent, and one sent again
   * after the connection broke goes in that order too, before any sent
   * since, so the `at`s of those that have one rise in the order sent.
   * One sent `once` is not sent again, so it keeps no place in that
   * order: one that reached the engine before the break may run after
   * those sent since.
   *
   * It goes again only while its machine is in reach: once that machine
   * is out of reach (`away`) it fails with `Unreachable` and goes no
   * more. Cut off a few times it gives up, as an act sent `once` does;
   * and it goes no more to an engine that says goodbye, as one back as
   * another version. Each says `may_have_run` once it went.
   */
  async commandAt<M extends MethodOf<"command">>(
    method: M,
    params: Params<M>,
    project?: ProjectId,
    command: CommandId = newId(),
    { once = false, notAfter, ahead, copy }: CommandOptions = {}
  ): Promise<Answered<M>> {
    let went = false
    const sent = () => void (went = true)
    for (let attempt = 1; ; attempt++) {
      try {
        const result = await this.#ask(method, params, {
          project,
          copy,
          command,
          once,
          notAfter,
          ahead,
          sent,
        })
        return {
          answer: (result.ok ?? null) as Answer<M>,
          at: result.at ?? null,
        }
      } catch (error) {
        // Refused as the try after a break waited: the one before went.
        if (error instanceof Unreachable && went && !error.may_have_run)
          throw error.sent()
        if (error instanceof Refused && went && error.unsent)
          throw new Refused(perhaps(error.refusal))
        if (!(error instanceof Lost)) throw error
        // Stale, it does not wait to go again: an act never does.
        if (once || this.#stale || attempt === ATTEMPTS) throw this.#gone(went)
      }
    }
  }

  /**
   * This engine as a Pane that works in `copy`, a Copy of its Project's
   * folder, reaches it (ADR 0145, decision 10): the same connection, and
   * every call, command and stream of a Project's names the Copy, so
   * what a module does there, as git's status or a folder's files, is
   * the Copy's with no word of it from the Pane. What is no Project's
   * goes as it is: the methods the kernel's `NO_COPY` lists, its own and
   * the window's, and a call that names no Project. With no Copy it is this engine itself,
   * and one Copy's view is one object, so what is kept by its engine is
   * kept once.
   */
  in(copy: string | undefined): Engine {
    if (copy === undefined) return this
    const kept = this.#views.get(copy)
    if (kept) return kept
    // Whether `method`, asked of `project`, acts in a Project's folder,
    // as the kernel's one list says (`NO_COPY`).
    const placed = (method: string, project: ProjectId | undefined) =>
      project !== undefined &&
      !NO_COPY.some((prefix) => method.startsWith(prefix))
    const named = <T extends object>(
      method: string,
      project: ProjectId | undefined,
      options: T | undefined
    ): T & { copy?: string } => ({
      ...(options as T),
      ...(placed(method, project) && { copy }),
    })
    const over: Partial<Record<keyof Engine, unknown>> = {
      in: (other: string | undefined) => this.in(other),
      call: (method: never, params: never, options: { project?: ProjectId }) =>
        this.call(method, params, named(method, options?.project, options)),
      read: (method: never, params: never, options: { project?: ProjectId }) =>
        this.read(method, params, named(method, options?.project, options)),
      command: (
        method: never,
        params: never,
        project?: ProjectId,
        command?: CommandId
      ) =>
        this.commandAt(
          method,
          params,
          project,
          command,
          named(method, project, {})
        ).then(({ answer }) => answer),
      commandAt: (
        method: never,
        params: never,
        project?: ProjectId,
        command?: CommandId,
        options?: CommandOptions
      ) =>
        this.commandAt(
          method,
          params,
          project,
          command,
          named(method, project, options)
        ),
      run: (call: CommandCall, project?: ProjectId) =>
        this.commandAt(
          call.method,
          call.params as never,
          project,
          call.command,
          named(call.method, project, {})
        ).then(({ answer }) => answer),
      stream: (
        project: ProjectId | undefined,
        method: never,
        params: never,
        onPiece: never,
        onEnd: never,
        options?: { once?: boolean }
      ) =>
        this.stream(
          project,
          method,
          params,
          onPiece,
          onEnd,
          named(method, project, options)
        ),
    }
    // The rest is the engine's own, asked of the engine itself: its
    // private parts are its alone.
    // Each of the engine's own methods bound once, so a view's is one
    // function however often it is read.
    const bound = new Map<PropertyKey, unknown>()
    const view = new Proxy(this, {
      get(target, key) {
        if (Object.hasOwn(over, key)) return over[key as keyof Engine]
        const value: unknown = Reflect.get(target, key, target)
        if (typeof value !== "function") return value
        if (!bound.has(key)) bound.set(key, value.bind(target))
        return bound.get(key)
      },
    })
    this.#views.set(copy, view)
    return view
  }

  /** Each Copy's view of this engine, made once ({@link in}). */
  readonly #views = new Map<string, Engine>()

  /** Runs a command made elsewhere, as a Pane's args carry one. */
  run(call: CommandCall, project?: ProjectId): Promise<unknown> {
    // TypeScript cannot tell that a union's method and params belong together.
    return this.command(
      call.method,
      call.params as never,
      project,
      call.command
    )
  }

  /**
   * Follows a Project's events after `after`. `onEnd` hears when the engine
   * ends the subscription: with a refusal, or without one when the Pane
   * should read its view again. With `view`, its caller follows a view it
   * reads again on that `onEnd`, and far behind the log's head the engine
   * ends it so rather than send each event it missed (#4826); one with the
   * events alone hears them all. Returns how to stop.
   */
  follow(
    project: ProjectId,
    after: number,
    filter: EventFilter,
    onEvent: (event: Event) => void,
    onEnd: (refusal?: Refusal) => void,
    { view = false }: { view?: boolean } = {}
  ): () => void {
    const id = this.#nextId++
    const following = { project, last: after, filter, onEvent, onEnd, view }
    this.#following.set(id, following)
    if (this.#helloed) this.#subscribe(id, following)
    return () => {
      if (this.#following.delete(id) && this.#helloed) {
        this.#send({
          type: "unsubscribe",
          id: this.#nextId++,
          subscription: id,
        })
      }
    }
  }

  /**
   * Hears a module's stream, such as a terminal's output: what it says now
   * and keeps nowhere. After a reconnect the engine says it again from its
   * start; given `params` as a function, it is asked each time with what
   * the function says then, so a stream whose module can go on from a
   * place, as `terminal.watch {after}`, goes on from what its caller
   * heard. `onEnd` hears when the module ends it, or refuses it, and why
   * the engine ends it later, as the Person's role no more reaches it.
   * One refused as `forbidden` is heard again, with no more asked, once
   * the Person's role reaches it: until then it is the caller's to stop,
   * as one that goes on is. Returns how to stop. A stream of this
   * machine's, `window.requests`, has no Project.
   *
   * A stream that does something, as a commit, is heard `once`, whether it
   * is asked so or the contract says it acts: asked again it would do it
   * again. It goes as an act call does: asked while its machine is out of
   * reach, or its engine is stale, it is not sent and ends at once,
   * refused, as it does when that machine goes before it was sent; when
   * the connection breaks after it was asked, or the engine goes stale, it
   * ends with `may_have_run`, and the caller checks. Either way `onEnd`
   * hears the client's error too, in its machine's words (`Unreachable`),
   * or `Lost`, for the caller to say what was not done. One the engine
   * ends after it opened it ends with `may_have_run` and why, and no error.
   */
  stream<M extends MethodOf<"stream">>(
    project: ProjectId | undefined,
    method: M,
    params: Params<M> | (() => Params<M>),
    onPiece: (piece: Answer<M>) => void,
    onEnd: (refusal?: Refusal, error?: Error) => void,
    { once = false, copy }: { once?: boolean; copy?: string } = {}
  ): () => void {
    const id = this.#nextId++
    const hearing: Hearing = {
      project,
      ...(copy !== undefined && { copy }),
      method,
      params: params as JsonValue | (() => JsonValue),
      onPiece: onPiece as (piece: unknown) => void,
      onEnd,
      once: once || acts(method),
      sent: false,
      opened: false,
      refused: false,
    }
    let stopped = false
    if (!hearing.once) {
      this.#hearing.set(id, hearing)
      if (this.#helloed) this.#hear(id, hearing)
    } else {
      // It goes as an act call does, and nothing keeps it to go later by
      // itself: refused, it ends unsent, unless its caller stopped it first.
      void this.#ready("act").then(
        () => {
          if (stopped) return
          this.#hearing.set(id, hearing)
          this.#hear(id, hearing)
        },
        (error: Error) => {
          if (!stopped) this.#ended(hearing, error)
        }
      )
    }
    return () => {
      stopped = true
      if (this.#hearing.delete(id) && this.#helloed) {
        this.#send({
          type: "unsubscribe",
          id: this.#nextId++,
          subscription: id,
        })
      }
    }
  }

  /**
   * Tries again at once, as when the machine it is on is back: a lost
   * connection does not wait out its try, nor does one away, and the
   * next waits from the first wait again. Open, connecting or refused,
   * only the wait changes.
   */
  wake(): void {
    this.#wait = FIRST_WAIT
    const { state } = this.#status
    if (this.#closed || (state !== "lost" && state !== "away")) return
    clearTimeout(this.#next)
    void this.#connect()
  }

  /**
   * Connects again at once, by the address asked anew: open, as the road
   * to its machine moved (from its relay to its door on the tailnet);
   * refused as revoked, as the device it is is known by another id there
   * now (a machine that joined a network). What was on its way ends as
   * on a lost connection, and what it hears goes on on the new one. Else
   * it is on its way to a new connection already.
   */
  anew(): void {
    const status = this.#status
    const revoked =
      status.state === "refused" && status.refusal.code === "revoked"
    if (this.#closed || (status.state !== "open" && !revoked)) return
    this.#cuts = 0
    this.#cut()
    this.#wait = FIRST_WAIT
    void this.#connect()
  }

  /** Why it is away, while it is: the words it was sent away with. */
  get why(): Unreachable | undefined {
    return this.#status.state === "away" ? this.#why : undefined
  }

  /**
   * The machine the engine is on is out of reach now, `why`, as the
   * client that reaches it says (ADR 0082, decision 16). Each act on its
   * way fails with `why`, as one that may have run there, and goes no
   * more; each waiting to go, and each made from now on, fails with it at
   * once, as not sent, until the engine is woken (`wake`) as the machine
   * is back (ADR 0106, law 4). A read waits for that. The connection
   * ends, and none is tried meanwhile. Away already, it only says `why`
   * from now on.
   */
  away(why: Unreachable): void {
    // One that said goodbye tries no more: it stays refused.
    if (this.#closed || this.#status.state === "refused") return
    const was = this.#why?.message
    this.#why = why
    // Away, it is no more stale: the client that reaches it says why.
    this.#stale = false
    this.#found()
    // Away already, only its watchers hear the new words.
    if (this.#status.state === "away") {
      if (why.message !== was) this.#set(this.#status)
      return
    }
    this.#go++
    clearTimeout(this.#next)
    this.#cuts = 0
    this.#cut(why)
    this.#set({ state: "away" })
  }

  /** Ends the connection as this side lets it go, and what was on its
   * way with it, as on a lost one (`#lose`). */
  #cut(why?: Unreachable): void {
    const socket = this.#socket
    this.#socket = null
    this.#helloed = false
    socket?.close()
    this.#lose(why)
  }

  /** Closes the connection for good. */
  close(): void {
    this.#closed = true
    this.#found()
    this.#socket?.close()
    this.#quiet(new Lost())
    this.#fail(new Lost())
    for (const fail of [...this.#waiting.keys()]) fail(new Lost())
  }

  #set(status: Status): void {
    this.#status = status
    for (const watcher of this.#watchers) watcher(status)
  }

  /**
   * Waits for the engine to be open, as an ask is `going`: an act fails
   * at once while its machine is out of reach, and a command sent `once`
   * while the engine is not open. An act to a pinged engine fails,
   * unsent, as it is stale; and one that finds it connecting after a
   * quiet while waits `ping.within` at most, as one asking first does,
   * before it is stale.
   */
  #opened(going: Going): Promise<void> {
    return new Promise((resolve, reject) => {
      let settled = false
      let timer: ReturnType<typeof setTimeout> | undefined
      const done = (error?: Error) => {
        if (settled) return
        settled = true
        clearTimeout(timer)
        this.#waiting.delete(done)
        queueMicrotask(() => stop())
        if (error) reject(error)
        else resolve()
      }
      // Failed as the engine goes stale, by its pings or its connection.
      this.#waiting.set(done, going)
      const ping = going === "read" ? undefined : this.#ping
      // One whose connection says it, never heard, is still starting.
      const starting = this.#starts && this.#heard === undefined
      if (
        ping &&
        !starting &&
        this.#status.state === "connecting" &&
        this.#quietFor(ping)
      )
        timer = setTimeout(() => this.#hush(), ping.within)
      const stop = this.watch((status) => {
        if (status.state === "open") done()
        else if (status.state === "refused" || this.#closed)
          done(this.#unopened())
        else if (going === "act" && status.state === "away")
          done(this.#unopened())
        else if (going === "now") done(this.#unopened())
      })
    })
  }

  /**
   * Waits until an ask may go, as it is `going` (`#opened`). An act to a
   * pinged engine fails at once, unsent, while it is stale, and asks it
   * first after a quiet while (`#answering`); where the connection ends
   * before it answers, the act waits again as its machine's status says.
   * A read only waits for the connection. Closed, nothing else goes.
   */
  async #ready(going: Going): Promise<void> {
    if (going === "read") return this.#opened(going)
    if (this.#closed) throw new Lost()
    if (this.#stale) throw this.#gone(false)
    do {
      await this.#opened(going)
    } while (!(await this.#answering()))
  }

  /** Why what is asked now cannot go, as the engine is not open: it said
   * goodbye; it is closed; or its machine is away, or the connection is
   * down for a command sent `once`, in its machine's words (`#gone`). */
  #unopened(): Error {
    const { status } = this
    if (status.state === "refused")
      return new Refused(status.refusal, { unsent: true })
    if (this.#closed) return new Lost()
    return this.#gone(false)
  }

  /**
   * Why an act, or what is asked `once`, fails as its machine is away or
   * its connection ends: in the words of the machine the engine is on, as
   * it went away (`why`), as it is away, or as the client that reaches it
   * says now; `Lost` for an engine that names no machine, or is closed. As
   * one that may have run, where it `went`.
   */
  #gone(went: boolean, why?: Unreachable): Error {
    const away = this.why
    const words =
      why ?? away ?? (this.#closed ? undefined : this.#unreachable?.())
    if (!words) return new Lost({ may_have_run: went })
    return went ? words.sent() : words
  }

  /** Ends `hearing`, heard `once`, as the client: one that `went` may
   * have run, and ends with `may_have_run`; one never sent is refused. */
  #ended(hearing: Hearing, error: Error, went = false): void {
    const refusal: Refusal =
      error instanceof Refused
        ? error.refusal
        : went
          ? { code: "may_have_run", message: LOST }
          : { code: "conflict", message: error.message }
    hearing.onEnd(refusal, error)
  }

  /** Ends stream `id` as the engine refused it. One heard `once` that the
   * engine had opened may have run by then, as `banda call` says too. One
   * its caller may not hear is kept, as the engine keeps it, and says so
   * once; cut while it was heard, it is asked again from what it heard. */
  #refused(id: number, hearing: Hearing, refusal: Refusal): void {
    const { once, opened, refused } = hearing
    if (once || refusal.code !== "forbidden") this.#hearing.delete(id)
    else {
      hearing.refused = true
      if (opened) this.#hear(id, hearing)
      if (refused) return
    }
    hearing.onEnd(once && opened ? perhaps(refusal) : refusal)
  }

  /** Whether the engine said nothing for `ping.quiet` ms, or never did. */
  #quietFor(ping: Ping): boolean {
    return this.#heard === undefined || Date.now() - this.#heard >= ping.quiet
  }

  async #connect(): Promise<void> {
    if (this.#closed) return
    const go = ++this.#go
    this.#set({ state: "connecting" })
    let address: Address
    try {
      address = await this.#address()
    } catch (error) {
      if (go !== this.#go) return
      if (error instanceof Unreachable) this.away(error)
      else this.#retry()
      return
    }
    // Overtaken while it asked: by `away`, or by a later connect.
    if (go !== this.#go || this.#closed) return
    const socket = here().socket(address.url)
    this.#socket = socket
    this.#helloed = false
    this.#pingEach()
    // What the engine says comes `latency` ms late, its close too, each
    // in the order it came: timers of one delay run in the order set. A
    // connection let go of meanwhile is heard no more.
    const latency = address.latency ?? 0
    const later = (heard: () => void) => {
      const now = () => void (this.#socket === socket && heard())
      if (latency > 0) setTimeout(now, latency)
      else now()
    }
    if ("door" in address) {
      this.#secret = undefined
      // The door speaks first. Until its `welcome` proved the host key,
      // what it says is taken one frame at a time (`AtDoor`), as proving
      // takes a moment and nothing said meanwhile counts before it.
      const at = new AtDoor(address.door)
      // Its session's frames, once it has one: a `goodbye` among them is
      // weighed by the same key.
      const session = (message: { data: unknown }) =>
        later(() => this.#receive(String(message.data), at))
      let turn = Promise.resolve()
      socket.onmessage = (message) =>
        later(() => {
          const text = String(message.data)
          turn = turn
            .then(() => this.#atDoor(socket, at, text, session))
            .catch(() => socket.close())
        })
      // A door closes right after its `goodbye`: the close is taken after
      // what was said before it, however long that takes to weigh.
      socket.onclose = () =>
        later(() => {
          turn = turn.then(() => {
            if (this.#socket === socket) this.#drop()
          })
        })
    } else {
      const { secret } = address
      this.#secret = secret
      socket.onopen = () => {
        this.#send({ ...hello(), token: secret })
        this.#said()
      }
      socket.onmessage = (message) =>
        later(() => this.#receive(String(message.data)))
      socket.onclose = () => later(() => this.#drop())
    }
  }

  /**
   * Takes one frame of the door's on `socket`, before its session
   * (`AtDoor`). Its `welcome` proved, what it says from then on is heard
   * as any session's, `session`. A door that is not the machine this
   * device paired with, or that says `goodbye`, is refused, as trying
   * again would meet the same door; nothing it says after is heard.
   */
  async #atDoor(
    socket: Socket,
    at: AtDoor,
    text: string,
    session: (message: { data: unknown }) => void
  ): Promise<void> {
    if (this.#socket !== socket) return
    // One that came while the `welcome` was proved is the session's.
    if (at.proved) return this.#receive(text, at)
    const said = await at.take(text)
    if (this.#socket !== socket || said === undefined) return
    this.#heardNow()
    if (said === "proved") {
      socket.onmessage = session
      return this.#receive(text, at)
    }
    if (said === "lost") return socket.close()
    if ("hello" in said) {
      socket.send(JSON.stringify(said.hello))
      return this.#said()
    }
    socket.onmessage = null
    this.#set({
      state: "refused",
      refusal: said.refused,
      ...(said.signed && { signed: true }),
      ...(said.another && { another: true }),
    })
    socket.close()
  }

  /**
   * Says what the client follows and hears, right after its `hello` and
   * before the engine's `welcome`: the engine reads them once it welcomed,
   * so a connection costs one round trip less. A `hello` refused, they go
   * unread.
   */
  #said(): void {
    this.#helloed = true
    for (const [id, following] of this.#following) {
      this.#subscribe(id, following)
    }
    for (const [id, hearing] of this.#hearing) this.#hear(id, hearing)
  }

  #send(frame: ClientFrame): void {
    const text = JSON.stringify(frame)
    this.#given += text.length
    this.#socket?.send(text)
  }

  #subscribe(id: number, following: Following): void {
    this.#send({
      type: "subscribe",
      id,
      project: following.project,
      after: following.last,
      filter: following.filter,
      ...(following.view && { view: true }),
      passed: true,
    })
  }

  #hear(id: number, hearing: Hearing): void {
    hearing.sent = true
    hearing.opened = false
    this.#send(asked(id, hearing))
  }

  /** Takes a session's frame; `door` where it came in at one. */
  #receive(text: string, door?: AtDoor): void {
    this.#heardNow()
    let frame: EngineFrame
    try {
      frame = JSON.parse(text)
    } catch {
      return
    }
    switch (frame.type) {
      case "welcome":
        this.#wait = FIRST_WAIT
        this.#openedAt = Date.now()
        this.#welcomed = this.#secret
        this.#needs.welcomed(frame, door !== undefined)
        this.#set({
          state: "open",
          engine: frame.engine,
          modules: frame.modules,
          ...(frame.machine && { machine: frame.machine }),
          boot: frame.boot,
          ...(frame.fence && { fence: frame.fence }),
          ...(frame.named && { named: frame.named }),
          ...(frame.version && { version: frame.version }),
          ...(frame.build && { build: frame.build }),
          ...(known(frame.channel) && { channel: frame.channel }),
          ...(frame.apps && { apps: frame.apps }),
        })
        break
      case "goodbye": {
        const socket = this.#socket
        if (!door || !socket) {
          // Refused the secret it welcomed before (`forbidden`, its
          // answer to a hello it does not know): the engine started
          // again under another, as after a crash, and the address may
          // not name the new one yet. The connection is lost, not
          // refused: the client asks for the address again, and waits
          // longer each time it still names the old one.
          if (
            frame.reason.code === "forbidden" &&
            this.#secret !== undefined &&
            this.#secret === this.#welcomed
          ) {
            socket?.close()
            break
          }
          this.#set({ state: "refused", refusal: frame.reason })
          socket?.close()
          break
        }
        // Whoever said it, nothing said after counts; and its close,
        // which comes right after, waits until it is weighed, or the
        // client would only see a lost connection and try again.
        socket.onmessage = null
        socket.onclose = null
        void door.farewell(frame).then((signed) => {
          if (this.#socket !== socket) return
          this.#set({
            state: "refused",
            refusal: frame.reason,
            ...(signed && { signed: true }),
          })
          socket.close()
          this.#drop()
        })
        break
      }
      case "pong": {
        const went = this.#pinged(frame.id)
        if (went !== undefined) {
          this.#roundTrip = Date.now() - went
          this.#offset = frame.time - (went + Date.now()) / 2
        }
        break
      }
      case "result": {
        // An engine from before the ping answers one as a frame that does
        // not fit: it answers all the same.
        if (this.#pinged(frame.id) !== undefined) break
        const pending = this.#pending.get(frame.id)
        if (pending) {
          this.#pending.delete(frame.id)
          if (frame.error)
            pending.reject(
              new Refused(this.#needs.said(frame.error, pending.method))
            )
          else pending.resolve(frame)
          break
        }
        const following = this.#following.get(frame.id)
        if (following && frame.error) {
          this.#following.delete(frame.id)
          following.onEnd(frame.error)
        }
        const hearing = this.#hearing.get(frame.id)
        if (hearing && frame.error)
          this.#refused(frame.id, hearing, frame.error)
        else if (hearing) {
          hearing.opened = true
          hearing.refused = false
        }
        break
      }
      case "piece":
        this.#hearing.get(frame.stream)?.onPiece(frame.data)
        break
      case "ended": {
        const hearing = this.#hearing.get(frame.stream)
        if (hearing) {
          this.#hearing.delete(frame.stream)
          hearing.onEnd()
        }
        break
      }
      case "event": {
        const following = this.#following.get(frame.subscription)
        if (following && frame.event.seq > following.last) {
          following.last = frame.event.seq
          following.onEvent(frame.event)
        }
        break
      }
      case "passed": {
        // Every event up to `at` it hears was said: a reconnect goes on
        // from there (#4865). An older engine says none.
        const following = this.#following.get(frame.subscription)
        if (following && frame.at > following.last) following.last = frame.at
        break
      }
      case "resync": {
        const following = this.#following.get(frame.subscription)
        if (following) {
          this.#following.delete(frame.subscription)
          following.onEnd()
        }
        break
      }
      default:
      // A newer engine's frame: this window does not know it.
    }
  }

  /** Pings the engine every `ping.every` ms from now, while the
   * connection is open: two pings in a row that hear nothing after them,
   * and it is stale, and the connection let go (`#letGo`). Counted from
   * the connection's start, so one whose engine never says welcome ends
   * in as long.
   *
   * A large piece on a slow link holds every pong behind it, and would be
   * cut off and asked again with no end. So an open connection is let go
   * after twice as many pings each time, as those before it were
   * (`#cuts`) or a read on its way was cut off, and later by what is on
   * its way out. Stale it is as soon. */
  #pingEach(): void {
    const ping = this.#ping
    if (!ping) return
    clearInterval(this.#pinging)
    this.#answered = true
    this.#missed = 0
    this.#given = this.#taken = 0
    this.#pinging = setInterval(() => {
      this.#missed = this.#answered ? 0 : this.#missed + 1
      if (this.#missed >= MISSED) this.#hush()
      const open = this.#status.state === "open"
      const cuts = Math.max(
        this.#cuts,
        ...[...this.#pending.values()].map(({ cut }) => cut)
      )
      const longer = open ? 2 ** cuts : 1
      const out = (this.#given - this.#taken) / SLOW / ping.every
      if (this.#missed >= MISSED * longer + Math.floor(out)) {
        if (open) {
          this.#cuts = Math.min(this.#cuts + 1, DOUBLED)
          // By its pings: a clock goes on while the machine sleeps.
          this.#silence = this.#missed * ping.every
        }
        return this.#letGo()
      }
      this.#answered = false
      if (open) this.#sendPing()
    }, ping.every)
  }

  /**
   * Lets a silent connection go, and tries another, as after a lost one:
   * on a dead road its own close may take minutes, or never come. Unlike
   * there, a read on its way goes again, as one to a stale engine waits
   * for it to answer (ADR 0082, decision 11). One that said goodbye stays
   * refused.
   */
  #letGo(): void {
    if (this.#status.state === "refused") return
    const reads = [...this.#pending].filter(([, pending]) => pending.again)
    for (const [id] of reads) this.#pending.delete(id)
    this.#cut()
    this.#retry()
    for (const [, read] of reads) read.again?.()
  }

  #sendPing(): void {
    const id = this.#nextId++
    this.#pings.set(id, { at: Date.now(), after: this.#given })
    this.#send({ type: "ping", id })
  }

  /**
   * Waits until the engine of another machine answers, before an act goes
   * to it (ADR 0082, decision 11): at once when it was heard within
   * `ping.quiet`; else it is pinged, and with nothing heard in
   * `ping.within` it is stale, and the act fails unsent. False where the
   * connection ended before it answered.
   */
  #answering(): Promise<boolean> {
    const ping = this.#ping
    if (!ping) return Promise.resolve(true)
    if (this.#stale) return Promise.reject(this.#gone(false))
    if (!this.#quietFor(ping)) return Promise.resolve(true)
    if (!this.#probe) {
      let answered: (heard: boolean) => void = () => {}
      let failed: (error: Error) => void = () => {}
      const heard = new Promise<boolean>((resolve, reject) => {
        answered = resolve
        failed = reject
      })
      const timer = setTimeout(() => this.#hush(), ping.within)
      this.#probe = { heard, answered, failed, timer }
      this.#sendPing()
    }
    return this.#probe.heard
  }

  /** Ping `id` was answered: when it went, where it was one. All given
   * before it went out. */
  #pinged(id: number): number | undefined {
    const ping = this.#pings.get(id)
    if (!ping) return undefined
    this.#pings.delete(id)
    this.#taken = ping.after
    if (Date.now() - this.#openedAt > this.#silence) this.#cuts = 0
    return ping.at
  }

  /** The engine said something: it answers, and is stale no more. */
  #heardNow(): void {
    this.#found()
    this.#heard = Date.now()
    this.#answered = true
    this.#missed = 0
    const probe = this.#probe
    this.#probe = undefined
    if (probe) {
      clearTimeout(probe.timer)
      probe.answered(true)
    }
    if (!this.#stale) return
    this.#stale = false
    this.#sayStale()
  }

  /**
   * The engine answers nothing: it is stale, and its machine shows away
   * first, so what fails says so in that machine's words. Each act on its
   * way, and each read sent `once` as part of one, fails as the connection
   * ending fails it (`#broken`), and is not sent again; a stream that acts
   * ends with `may_have_run`. An act waiting for the connection, or asking
   * first, fails unsent, with what it asked first; a read waits for the
   * engine to answer, on this connection or the next (`#letGo`).
   */
  #hush(): void {
    if (this.#stale || this.#closed) return
    this.#stale = true
    this.#sayStale()
    const why = this.#unreachable?.()
    const unsent = this.#gone(false, why)
    const probe = this.#probe
    this.#probe = undefined
    if (probe) {
      clearTimeout(probe.timer)
      probe.failed(unsent)
    }
    for (const [fail, going] of [...this.#waiting])
      if (going !== "read") fail(unsent)
    for (const [id, pending] of this.#pending) {
      if (pending.again) continue
      this.#pending.delete(id)
      pending.reject(this.#broken(pending, why))
    }
    for (const [id, hearing] of this.#hearing) {
      if (!hearing.once) continue
      this.#hearing.delete(id)
      this.#ended(hearing, this.#gone(hearing.sent, why), hearing.sent)
    }
  }

  /** The connection ended: no more pings. An act that asked whether the
   * engine answers waits again as its machine's status says (`#ready`),
   * or fails with `why`, unsent, as the client closes. */
  #quiet(why?: Error): void {
    clearInterval(this.#pinging)
    this.#pinging = undefined
    this.#pings.clear()
    const probe = this.#probe
    this.#probe = undefined
    if (!probe) return
    clearTimeout(probe.timer)
    if (why) probe.failed(why)
    else probe.answered(false)
  }

  #fail(error: Error): void {
    for (const pending of this.#pending.values()) pending.reject(error)
    this.#pending.clear()
  }

  /**
   * What was on its way as the connection ended, `why` where its machine
   * went out of reach. Each call fails (`#broken`). What is heard once and
   * was asked ends, as one that may have run, not to be asked again. An
   * act not asked yet waits for the next connection while its machine is
   * in reach, and is refused once it is out of reach (`#ready`).
   */
  #lose(why?: Unreachable): void {
    this.#quiet()
    for (const pending of this.#pending.values())
      pending.reject(this.#broken(pending, why))
    this.#pending.clear()
    for (const [id, hearing] of this.#hearing) {
      if (!hearing.once) continue
      this.#hearing.delete(id)
      this.#ended(hearing, this.#gone(hearing.sent, why), hearing.sent)
    }
  }

  /** Why a call on its way fails as the connection ends, or as the engine
   * is stale: one that acts, as one that may have run, and a read sent
   * `once`, in its machine's words (`why` where it went out of reach); a
   * command, for `commandAt` to send again or not. */
  #broken(pending: Pending, why?: Unreachable): Error {
    if (pending.command) return why?.sent() ?? new Lost()
    return pending.once ? this.#gone(pending.act, why) : new Lost()
  }

  #drop(): void {
    this.#socket = null
    this.#helloed = false
    const again = !this.#closed && this.#status.state !== "refused"
    // Its own connection says whether it answers: ended, and not heard
    // again in as long as an asked engine has to answer, it does not. One
    // never heard is still starting, where it starts; one back sooner, as after a blip or
    // a quick restart, was never out of reach, and what was cut off goes
    // again.
    if (
      again &&
      this.#staleOnLoss &&
      (this.#heard !== undefined || !this.#starts) &&
      !this.#stale &&
      this.#losing === undefined
    )
      this.#losing = setTimeout(
        () => {
          this.#losing = undefined
          this.#hush()
        },
        (this.#ping ?? PING).within
      )
    this.#lose()
    if (again) this.#retry()
  }

  /** Heard, away or closed, its lost connection counts no more. */
  #found(): void {
    clearTimeout(this.#losing)
    this.#losing = undefined
  }

  #retry(): void {
    if (this.#closed) return
    const wait = this.#wait
    this.#wait = Math.min(wait * 2, LONGEST_WAIT)
    this.#set({ state: "lost", retryIn: wait })
    this.#next = setTimeout(() => void this.#connect(), wait)
  }
}
