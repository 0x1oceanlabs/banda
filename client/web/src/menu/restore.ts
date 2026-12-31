/**
 * A Project's file, as Add Project restores it (ADR 0184, #4239): what
 * opens it on this device, and what each step says over its rows. The
 * engine says what the file holds and where it may land (`projects.peek`);
 * this device's key is `seal.ts`'s, the window's one cipher.
 */
import { useLayoutEffect, useRef } from "react"
import type { Engine, ProjectSummary } from "@banda/contract"
import { useAct } from "@banda/ui/hooks/use-act"
import { toast } from "@banda/ui/components/sonner"
import { monthDay, problem as problemOf } from "@banda/ui/lib/words"
import { fileKey } from "../devices/seal"
import { useActAt } from "./act-at"
import { endingIn, isRestoreStep, type Restoring } from "./add"
import type { Branch } from "./menu"

/** The steps of Add Project that open a backup and restore it (#4500).
 * A preview belongs to the step that asked for it. A restore already
 * sent belongs to the Project, even after the menu closes. */
export function useRestore(
  engine: Engine,
  path: readonly Branch[],
  restart: (path: Branch[], words?: string) => void,
  landed: (project: ProjectSummary, notYet: boolean) => void
) {
  const opens = useActAt(path)
  const restores = useAct()
  const current = useRef<readonly Branch[] | undefined>(path)
  useLayoutEffect(() => {
    current.current = path
    return () => {
      current.current = undefined
    }
  }, [path])
  // Whether the menu is still at the step that asked.
  const here = () => current.current === path

  // Keep the phrase on its own step if it fails. A device key that
  // cannot open this file leads to that step too, with the refusal.
  const open = (from: string, phrase?: string) => {
    const ask = () => {
      const next: Branch[] = [
        ...path,
        { kind: "phrase", id: "project.add.phrase", from },
      ]
      restart(next)
      return next
    }
    return opens.act(async () => {
      let opening: Restoring["opening"] | undefined
      let peeked: Restoring["peeked"]
      try {
        if (phrase === undefined) {
          const { keys } = await engine.call("projects.sealed_to", { from })
          if (!here()) return
          // A device lookup that fails leaves the phrase, as no key does.
          const key = await fileKey(keys).catch(() => undefined)
          if (!here()) return
          if (key === undefined) return void ask()
          opening = { key }
        } else opening = { phrase }
        peeked = await engine.call("projects.peek", { from, ...opening })
      } catch (error) {
        if (!here()) return
        if (opening && "key" in opening) return opens.refuse(ask(), error)
        throw error
      }
      if (!here()) return
      const how = { from, opening, peeked }
      if (peeked.here)
        restart([...path, { kind: "here", id: "project.add.here", how }])
      else await advance(how)
    })
  }

  // A copy chosen goes on to the folder. Only the answer to the trust
  // question sends a command. A refusal lets the Person edit the folder.
  const advance = async (how: Restoring) => {
    if (!here()) return
    const { from, opening, peeked, folder, trusted } = how
    if (folder === undefined)
      return restart([
        ...path,
        { kind: "landing", id: "project.add.landing", how },
      ])
    if (trusted === undefined)
      return restart([...path, { kind: "vouch", id: "project.add.vouch", how }])
    const project = await restores.act(async () => {
      try {
        return await engine.command("projects.restore", {
          from,
          ...opening,
          folder,
          ...(peeked.here && { copy: true }),
          trusted,
          // Shown on the step that asked.
          ...(trusted &&
            peeked.instructions && { instructions: peeked.instructions }),
        })
      } catch (error) {
        if (!here()) {
          toast.error(
            `${peeked.name} was not restored: ${problemOf(error, "Restore")}`
          )
          return
        }
        restart(path.slice(0, -1), folder)
        throw error
      }
    })
    if (project) landed(project, !trusted)
  }

  const inside = path.at(-1)
  const active =
    inside?.kind === "phrase" ||
    isRestoreStep(inside) ||
    endingIn(inside) !== undefined
  const progress =
    inside?.kind === "vouch" ? "Restoring the Project…" : "Opening the file…"
  const clear = () => {
    opens.clear()
    restores.clear()
  }
  const busy = opens.busy || restores.busy
  const problem = opens.problem ?? restores.problem
  return { here, open, advance, busy, active, clear, problem, progress }
}

/** What a step of a restore says over its rows, on the machine `on`. */
export function restoreLine(
  inside: Branch | undefined,
  on: string
): string | undefined {
  if (inside?.kind === "phrase")
    return "This device's key does not open this file: it was sealed before this device said its key, or to other devices alone. Open it with the recovery phrase, or back the Project up again once Banda opened here."
  if (inside?.kind === "here")
    return `The Project ${inside.how.peeked.name} is on ${on} already. Restore it as a copy: a new Project beside it, with the Tasks the file holds.`
  if (inside?.kind !== "landing" && inside?.kind !== "vouch") return undefined
  const opened = openedLine(inside.how)
  return inside.kind === "landing"
    ? `${opened} The folder its work goes in on ${on}: empty, or not made yet.`
    : opened
}

/** What the file is, and how it opened. */
function openedLine({ peeked, opening }: Restoring): string {
  const by =
    "key" in opening
      ? "Opens on this device: it was sealed to its key."
      : "Opened by the recovery phrase."
  return `${peeked.name}, made ${monthDay(peeked.made_at)}. ${by}`
}

/** The field's words before it is typed into, on a restore's step. */
export function restorePlaceholder(
  inside: Branch | undefined,
  on: string
): string | undefined {
  if (endingIn(inside)) return "Path to a Project's .banda file"
  if (inside?.kind === "here")
    return `${inside.how.peeked.name} is on ${on} already`
  if (inside?.kind === "vouch")
    return `Trust ${inside.how.peeked.name} on ${on}?`
  return undefined
}
