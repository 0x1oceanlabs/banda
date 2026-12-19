import { type ReactNode, useContext, useEffect, useState } from "react"
import { BandaMark } from "@banda/ui/components/banda-mark"
import { Button } from "@banda/ui/components/button"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@banda/ui/components/empty"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import type { MarkState } from "@banda/ui/lib/mark-state"
import { cn } from "@banda/ui/lib/utils"
import { wakes } from "@banda/ui/lib/words"
import { FolderPlusIcon } from "lucide-react"
import type { Block, EmptyAt, Zero } from "../model/inbox"
import { actionDoing, archiving } from "../../window/items"
import { useOpen } from "./open"
import { ViewContext } from "./view"

/** Someday's head in Later, by the key `inbox.ts` gives it: where inbox
 * zero's Someday line shows Later. */
export const SOMEDAY_HEAD = "later:someday:head"

/** What inbox zero says under its first line (ADR 0098, decision 4): how
 * many work and when the next wakes by its time, what does not apply
 * left out; with neither, that no Agent works. */
export function zeroSays({ working, next }: Zero, now = Date.now()): string {
  const said = [
    ...(working > 0 ? [`${working} at work`] : []),
    ...(next === undefined ? [] : [`next wakes at ${wakes(next, now)}`]),
  ]
  return said.length > 0 ? said.join(" · ") : "No Agent works now"
}

/** What a tab with nothing in it says (decision 25): what goes there,
 * and the key that puts it there, as the keys in force name it. */
export function emptySays(
  tab: EmptyAt,
  key?: string
): { big: string; small?: string } {
  switch (tab) {
    case "working":
      return { big: "No Agent works now" }
    case "later":
      return {
        big: "Nothing for later",
        ...(key ? { small: `${key} on a Task puts it here.` } : {}),
      }
    case "archive":
      return {
        big: "Nothing archived yet",
        ...(key ? { small: `${key} on a Task closes it here.` } : {}),
      }
  }
}

/** A place the list shows with no card in it: inbox zero, or a tab with
 * nothing in it. */
export type EmptyBlock = Extract<Block, { kind: "zero" | "empty" }>

/**
 * An empty place as the list draws it (ADR 0098, decision 25): every one
 * says what goes there, and `Empty.test.tsx` walks each tab and each part
 * of the Inbox, grouped or not, for one that does not. Inbox zero with no
 * Project and no Thread yet is the first run.
 */
export function EmptyPlace({ place }: { place: EmptyBlock }) {
  if (place.kind === "empty") return <EmptyTab tab={place.tab} />
  return place.first ? <FirstRun /> : <InboxZero zero={place} />
}

/**
 * The first run (ADR 0098, decision 25; spec §2.6): no Project and no
 * Thread yet. Add Project… opens the Banda menu at Add Project.
 */
export function FirstRun() {
  const open = useOpen()
  return (
    <Place
      mark={<BandaMark variant="logo" state="rest" playful={0} />}
      big="Add a project to start"
      small="A folder your Agents work in."
    >
      <Button
        variant="outline"
        size="sm"
        onClick={() => open("project.add", {})}
      >
        <FolderPlusIcon />
        Add Project…
      </Button>
    </Place>
  )
}

/** The look each empty place's mark stands in, still. */
const MARKS: Readonly<Record<EmptyAt, MarkState>> = {
  working: "later",
  later: "later",
  archive: "done",
}

/**
 * Inbox zero (ADR 0098, decision 4): that nothing waits, and what comes
 * next. On the week's first, from Monday, it also says how many sleep
 * until Someday, which opens Later at Someday; this device keeps that it
 * told.
 */
export function InboxZero({ zero }: { zero: Zero }) {
  const view = useContext(ViewContext)
  // How many sleep until Someday, as this inbox zero said it: its line
  // stays while it shows, though the view hears at once that it told, so
  // the next inbox zero this week says no more.
  const [someday, setSomeday] = useState(zero.someday)
  if (zero.someday !== undefined && zero.someday !== someday)
    setSomeday(zero.someday)
  useEffect(() => {
    if (someday !== undefined) view?.told(Date.now())
  }, [someday, view])
  return (
    <Place
      mark={<BandaMark variant="logo" state="rest" playful={0} />}
      big="Nothing waits for you"
      small={zeroSays(zero)}
    >
      {someday !== undefined && (
        <button
          type="button"
          className="rounded-control px-1 text-meta text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/50"
          onClick={() => view?.show("later", SOMEDAY_HEAD)}
        >
          {someday} someday ›
        </button>
      )}
    </Place>
  )
}

/**
 * A place with nothing in it (ADR 0098, decision 25): what goes there, and
 * the key that puts it there. Working's starts nothing: a Thread starts in
 * the New Thread Pane, not in the sidebar (Roma, 2026-11-12).
 */
export function EmptyTab({ tab }: { tab: EmptyAt }) {
  const keyFor = useKeyLabel()
  // The key of whatever App puts a Thread off, and the list's Archive's.
  const action =
    tab === "later"
      ? actionDoing("later")
      : tab === "archive"
        ? archiving
        : undefined
  const { big, small } = emptySays(tab, action && keyFor(action.id))
  return (
    <Place
      mark={
        <BandaMark
          variant="agent"
          state={MARKS[tab]}
          playful={0}
          // Done leans, on a pivot left of its middle: back under the
          // words.
          className={cn(MARKS[tab] === "done" && "translate-x-0.5")}
        />
      }
      big={big}
      small={small}
    />
  )
}

/** An empty place's layout, the kit's: its still mark, its line, a
 * quieter one, and at most one way to fill it. */
function Place({
  mark,
  big,
  small,
  children,
}: {
  mark: ReactNode
  big: string
  small?: string
  children?: ReactNode
}) {
  return (
    <Empty>
      <EmptyHeader>
        <EmptyMedia variant="mark">{mark}</EmptyMedia>
        <EmptyTitle>{big}</EmptyTitle>
        {small && <EmptyDescription>{small}</EmptyDescription>}
      </EmptyHeader>
      {children && <EmptyContent>{children}</EmptyContent>}
    </Empty>
  )
}
