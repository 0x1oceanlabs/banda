/**
 * Arrange by Project as the Person asks for it, from the Banda menu or the
 * Flow's menu on the bar, and its Undo (ADR 0102, decision 9). A toast says
 * it, and its Undo, or `workspaces.unarrange`'s key (Ctrl+Z, ⌘Z on a
 * Mac) while it shows, puts the workspaces back as they stood; once they
 * changed since, the engine refuses, and its words show. The Arrange a
 * Thread made a Project's asks for (`window/made.ts`) says nothing.
 */
import { sameData } from "@banda/core"
import { toast } from "@banda/ui/components/sonner"
import { FIELDS } from "@banda/ui/lib/keys"
import { problem } from "@banda/ui/lib/words"
import { IN_PROGRAM } from "@banda/ui/pane"
import type { Tiling } from "./actions"
import { keptOf, type Plan } from "./arrange"
import { apply } from "./engine"
import { focused, type Workspaces } from "./model"

/** Where Ctrl+Z is the focus's own: a field, or a program, as in a
 * terminal. */
const OWN_UNDO = `${FIELDS},${IN_PROGRAM}`

/** Arrange updates the toast on screen. Once it leaves, Sonner can still
 * dismiss its ID on a later frame, so the next toast needs a fresh ID. */
let shown: { id: string | number; moved: boolean } | undefined

/** The seed of a run that is only tried: what it makes is never kept, so
 * it takes no ID of its own (ADR 0088, decision 11). */
const TRIED = "00000000-0000-4000-8000-000000000000"

/** Whether `plan` moves anything of `workspaces`, as the engine's model
 * works it out. */
function moves(workspaces: Workspaces, plan: Plan): boolean {
  const list = keptOf(workspaces)
  const applied = apply(list, plan.command, TRIED)
  // As the model read it: through JSON, which keeps no key that holds
  // nothing.
  const asked = JSON.parse(JSON.stringify(list)) as typeof list
  return "list" in applied && !sameData(applied.list, asked)
}

/** Says `plan`, an Arrange by Project the Person asked for, of
 * `workspaces`: one that moves something offers Undo; one that moves
 * nothing says so. Gives the plan, to send. */
export function sayArranged(
  tiling: Pick<Tiling, "change">,
  workspaces: Workspaces,
  plan: Plan
): Plan {
  const moved = moves(workspaces, plan)
  const undo = () => {
    if (shown === current) unarrange(tiling)
  }
  const gone = () => {
    if (shown === current) shown = undefined
  }
  const id = toast(
    moved ? "Arranged by Project" : "Already arranged by Project",
    {
      id: shown?.id,
      action: moved ? { label: "Undo", onClick: undo } : undefined,
      onDismiss: gone,
      onAutoClose: gone,
    }
  )
  const current = { id, moved }
  shown = current
  return plan
}

/** Puts the workspaces back as they stood before the last Arrange by
 * Project, the Pane in front still in front, as Arrange brings it along;
 * a refusal, as they changed since, shows the engine's words. */
export function unarrange(tiling: Pick<Tiling, "change">): void {
  if (shown) toast.dismiss(shown.id)
  shown = undefined
  tiling.change((workspaces) => ({
    command: { method: "workspaces.unarrange", params: {} },
    want: focused(workspaces)?.id,
    refused: (error) => toast.error(problem(error, "Undo")),
  }))
}

/** Whether Undo's key is its own now: while the toast offers Undo, and
 * the focus is in no field or program, which have Ctrl+Z of their own. A
 * dialog keeps it as it keeps every key but the menu's own. */
export function undoesNow(): boolean {
  const at = document.activeElement
  const editing = at instanceof HTMLElement && at.isContentEditable
  return shown?.moved === true && !editing && !at?.closest(OWN_UNDO)
}
