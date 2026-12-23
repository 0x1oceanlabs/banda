/** Where an engine listens, how a client's connection to it stands, and
 * how the client asks whether it still answers. */
import type { DoorKey } from "./door"
import type { App } from "./generated/App"
import type { Channel } from "./generated/Channel"
import type { Fence } from "./generated/Fence"
import type { Named } from "./generated/Named"
import type { ProjectId } from "./generated/ProjectId"
import type { Refusal } from "./generated/Refusal"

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
export const known = (channel: unknown): channel is Channel =>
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
 * How a client asks the engine of another machine whether it still
 * answers (ADR 0082, decision 11), in ms.
 */
export type Ping = {
  /** How often it pings while open: two pings in a row heard nothing
   * after, and the engine is stale and its connection let go. */
  every: number
  /** How long the engine may say nothing before an act, or a page shown
   * again (`Engine.check`), asks it first. */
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
export const MISSED = 2
/** The most doublings of `MISSED` for an open connection (`Engine.#pingEach`). */
export const DOUBLED = 2
/** The most for a read cut off before: enough for 16 MiB, the most one
 * answers, on a slow link (`SLOW`). */
export const READ_DOUBLED = 4
/** A slow link's bytes a ms: a large frame on its way out, as a picture
 * sent, holds the ping behind it that long. */
export const SLOW = 50
