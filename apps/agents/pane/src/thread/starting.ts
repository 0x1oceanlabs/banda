/**
 * What a Person changes of a new Task or Arc before its first message
 * (ADR 0231): which of the two it is, its Project and machine, and
 * whether it works in the folder or a Copy. The words, the files and the
 * account chosen go along with each.
 */
import { newId } from "@banda/contract"
import { useNoArcYet } from "@banda/ui/hooks/use-item"
import { useMachine } from "@banda/ui/hooks/use-status"
import { NO_PROJECT } from "@banda/ui/lib/projects"
import { paneOf, type PaneProps } from "@banda/ui/pane"
import { useEffect, useEffectEvent, useState } from "react"
import { type Asked, CARRY, hasOwn } from "../composer/carries"
import { asBrought, type Brought, isBrought } from "../composer/carry"
import { carriedBy, draftKey, goes, moves, useGoing } from "../composer/drafts"
import { movedArgs, type MovesTo } from "../composer/NewThread"
import { useHarnesses } from "../harnesses"
import { threadPane } from "../ThreadPane"
import { asArc } from "./new-arc"
import type { ThreadArgs, useThreadSession } from "./session"

export function useStarting(
  { engine, project, args, open, update, run }: PaneProps<ThreadArgs>,
  {
    works,
    harness,
    draft,
    sending,
    images,
    keep,
    keepPane,
  }: Pick<
    ReturnType<typeof useThreadSession>,
    "works" | "harness" | "draft" | "sending" | "images" | "keep" | "keepPane"
  >
) {
  const harnesses = useHarnesses(engine)
  const noArc = useNoArcYet(args.thread === null)
  const going = useGoing(draft)
  const machine = useMachine(engine)
  // The files still on their way to its Project: it goes nowhere before
  // they are in the draft.
  const [keeping, setKeeping] = useState(0)
  const joining = images.busy || keeping > 0
  const keeps = useEffectEvent(keepPane)
  useEffect(() => {
    if (joining) keeps()
  }, [joining])

  /** Its args in the Project it moves `to`, as they are now. */
  const argsAt = (to: MovesTo) =>
    movedArgs(
      to.task ? { ...asArc(args, false), scratchCommand: undefined } : args,
      to.same,
      harnesses.find(({ id }) => id === args.harness)
    )

  const asks = (
    to: MovesTo,
    before?: { keeps?: Partial<ThreadArgs>; brought: Brought }
  ) => {
    const asked: Asked = {
      key: draft,
      has: carriedBy(draft),
      project,
      to,
      args: { ...argsAt(to), ...before?.keeps },
      ...(before && { brought: before.brought }),
    }
    goes(draft, { is: "going" })
    run?.(CARRY, asked)
  }

  /** Moves the draft. What its message has of its Project's own is kept
   * there first ({@link CARRY}); while something cannot be, it stays, and
   * says so. */
  const move = (to: MovesTo) => {
    if (going?.is === "going") return
    if (run && hasOwn(draft, project)) return asks(to)
    goes(draft)
    // Where it starts is its Person's choice from here: it is no empty New.
    const next = { ...argsAt(to), kept: true as const }
    open(paneOf(threadPane, next), "instead", to.project)
  }

  // It is there with all it has by then: words written, an account picked
  // and files added while the rest went are its own as any.
  const arrives = useEffectEvent(() => {
    if (going?.is !== "there" || joining) return
    const { to, brought, keeps } = going
    const has = carriedBy(draft)
    if (!isBrought(has, project, brought)) return asks(to, { keeps, brought })
    const id = newId()
    moves(draft, draftKey(null, id), asBrought(has, brought))
    goes(draft)
    const next = { ...argsAt(to), ...keeps, draft: id }
    open(paneOf(threadPane, next), "instead", to.project)
  })
  useEffect(() => arrives(), [going, joining])

  const adds = () => {
    goes(draft, { is: "adding" })
    run?.("project.add", { project, draft })
  }

  const moving = going?.is === "going" || going?.is === "there"
  return {
    /** Where it starts, for its box's row, and how that changes. */
    where: {
      works,
      harness,
      run,
      disabled: sending || moving || joining,
      onMove: move,
      onAdd: run && adds,
      // Once its files are in the draft, as a pick waits for them.
      added: going?.is === "added" && !joining ? going : undefined,
    },
    moving,
    // Till what stayed is out of the message.
    problem:
      going?.is === "stayed" && hasOwn(draft, project) ? going.why : undefined,
    /** Keeps a file for its message, and knows it is on its way. */
    keep: (file: File) => {
      setKeeping((all) => all + 1)
      return keep(file).finally(() => setKeeping((all) => all - 1))
    },
    /** What its switch reads: shown, as no started one is. */
    over: { engine, disabled: sending || moving },
    /** With `none`, no Project is anywhere: its Arc is the first. */
    setArc: (arc: boolean, none: boolean) => {
      if ((args.arc === true) === arc) return
      if (args.first && args.scratch && machine)
        return move({
          project: machine,
          none: true,
          same: true,
          on: NO_PROJECT,
          task: true,
        })
      update(asArc(args, arc, noArc ?? none))
    },
  }
}
