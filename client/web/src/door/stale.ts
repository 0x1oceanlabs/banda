/**
 * A page older than the engine of the machine whose door served it
 * (#3928): the machine was updated while the page stood open, and nothing
 * else loads it again. It loads itself once nothing is being written on
 * it; until then it says so, with a button (Roma, 2026-12-17). A browser's
 * alone: the desktop's window comes with its app.
 */
import type { Engine } from "@banda/contract"
import { above, isReleased } from "@banda/contract/version"
import { toast } from "@banda/ui/components/sonner"

/** How often an old page looks whether it may load itself. */
export const LOOKS = 5000

/** Where the tab notes which engine it loaded itself again for. */
const NOTED = "banda.loaded-for"

type With = {
  /** The page's own version; none in a build no release names. */
  mine: string | undefined
  /** Whether anything is being written on the page now. */
  writing: () => boolean
  /** What the door says in its one line; none where it does not answer. */
  door: () => Promise<string | undefined>
  /** Loads the page again. */
  load: () => void
  /** What this tab keeps over a load of its page. */
  kept: () => Pick<Storage, "getItem" | "setItem">
}

/** Follows `engine`, whose door served the page: where it says a newer
 * release than the page's, the page loads itself, or says why not yet. */
export function followStale(engine: Pick<Engine, "watch">, of: With): void {
  const { mine, writing, door, load } = of
  if (!mine || !isReleased(mine)) return
  /** The engine's release, above the page's, while its session is open. */
  let newer: string | undefined
  let looking: ReturnType<typeof setInterval> | undefined
  /** Whether the door was asked and has not answered yet. */
  let asking = false
  /** Said once: put away by the Person, it stays so. */
  let told = false

  const stop = () => {
    clearInterval(looking)
    looking = undefined
  }
  const say = () => {
    if (told) return
    told = true
    toast("Banda was updated. Reload to go on.", {
      id: NOTED,
      duration: Infinity,
      action: { label: "Reload", onClick: load },
    })
  }
  const look = async () => {
    const to = newer
    // Away, the page stands as it is: nothing would serve it.
    if (!to) return
    if (writing() || !loadsFor(to, of)) return say()
    // A phone may have lost its network with its session still open.
    if (asking) return
    asking = true
    const answers = await door()
    asking = false
    if (!answers) return
    if (newer !== to || writing()) return
    if (!note(to, of)) return say()
    stop()
    load()
  }
  engine.watch((status) => {
    const said = status.state === "open" ? status.version : undefined
    newer = said && isReleased(said) && above(said, mine) ? said : undefined
    if (newer) looking ??= setInterval(() => void look(), LOOKS)
    // The same release again, as after an update was taken back.
    else if (status.state === "open") {
      stop()
      told = false
      toast.dismiss(NOTED)
    }
  })
}

/** Whether the page may load itself for the engine of release `to`: once.
 * Come back old all the same, as from something on the way that keeps
 * pages, it would load itself for ever. */
function loadsFor(to: string, { kept }: With): boolean {
  try {
    return kept().getItem(NOTED) !== to
  } catch {
    return false
  }
}

/** Notes that the page loads itself for release `to`; false where the tab
 * keeps nothing, and could not know it again. */
function note(to: string, { kept }: With): boolean {
  try {
    kept().setItem(NOTED, to)
    return kept().getItem(NOTED) === to
  } catch {
    return false
  }
}
