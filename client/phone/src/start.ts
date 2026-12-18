/**
 * The frame's start: the link, and the client set on its ports (ADR 0202,
 * decision 3). The link fails to start where the phone refuses the
 * device's seed, as a Keychain or a Keystore that cannot be read now: the
 * frame then says so and may try again, and nothing of the client is set.
 */
import { runsOn } from "@banda/contract"

import { type Link, link, type Native } from "./link"

/** The link once started, or why it did not start, in the link's words. */
export type Started = { link: Link } | { failed: string }

/** Starts the link and sets the client on it. Asked again after it
 * failed, it starts anew; one that started is never started twice. */
export function start(native: Native): Started {
  try {
    const made = link(native)
    // Before the first `Engine`: its socket, its checks and its origin
    // are the link's from here on.
    runsOn(made.runs)
    return { link: made }
  } catch (error) {
    return { failed: error instanceof Error ? error.message : String(error) }
  }
}
