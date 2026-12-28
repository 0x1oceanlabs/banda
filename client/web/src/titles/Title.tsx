import {
  type ReactNode,
  useCallback,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
} from "react"
import type { ProjectId } from "@banda/contract"
import {
  DropdownMenu,
  DropdownMenuContent,
} from "@banda/ui/components/dropdown-menu"
import { Button } from "@banda/ui/components/button"
import { useKeyReturn } from "@banda/ui/hooks/use-key-return"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { useRun } from "@banda/core/react"
import {
  type Naming,
  namingNow,
  stopNaming,
  THINKING,
  useNaming,
  useThinking,
} from "@banda/ui/lib/naming"
import { cn } from "@banda/ui/lib/utils"
import type { Listed, Lists } from "@banda/ui/pane"
import { mayChange } from "@banda/ui/status"
import { ChevronDownIcon, SparklesIcon } from "lucide-react"
import { itemIn, useItems } from "../calls/stores"
import { itemActionOf } from "../window/items"
import { ThreadRows } from "./ThreadMenu"

/** The tab of the Item `thing`, `children`, where the row of tabs is the
 * card's one head (#5716): while its title is written, the field stands in
 * its place. */
export function TabTitle({
  project,
  thing,
  children,
}: {
  project: ProjectId
  thing: string
  children: ReactNode
}) {
  const listed = useItems(
    useCallback(
      (lists: Lists) => itemIn(lists, project, thing),
      [project, thing]
    )
  )
  const naming = useNaming(project, thing, "head")
  return listed && naming ? (
    <TitleField project={project} listed={listed} naming={naming} />
  ) : (
    children
  )
}

/** Why a menu closed, as Base UI says it. */
type Reason = string | undefined

/** A title's colour in a Pane's header: quiet, bright where its tile is
 * selected, and bright in a card's head, which names its Task. */
const TITLE_TONE =
  "text-muted-foreground tile-selected:text-foreground in-data-[form=lead]:text-foreground"

/** The plain title's classes: this one's, and a Pane's frame's where its
 * Pane shows no Item. */
export const PLAIN_TITLE = `min-w-0 truncate font-medium ${TITLE_TONE}`

/**
 * A listed thing's title in its Pane's header (ADR 0077): on a focused
 * Pane, a click opens the Thread menu under it, and the pointer over it
 * shows a quiet fill and a ▾; the first click on a Pane that is not
 * focused only focuses it, as anywhere on the header. A double click
 * opens the field in its place, as its App's Rename does (ADR 0087,
 * decision 12). The rest of the header keeps its own gestures (ADR 0066,
 * decision 4): the Pane is carried by its title too.
 *
 * The Tiling says only that its Pane shows an Item: the title finds the
 * Item itself among what the Apps list, by selector, so it is drawn again
 * as that Item changes, not the Pane's frame. Where no App lists it, or
 * its App cannot rename it, it is the plain title a Pane's frame draws.
 */
export function Title({
  project,
  thing,
  title,
  focused,
}: {
  project: ProjectId
  /** What the Pane shows, as its kind names it (`PaneKind.shows`). */
  thing: string
  /** The title as the Pane says it now. */
  title: string
  focused: boolean
}) {
  const listed = useItems(
    useCallback(
      (lists: Lists) => itemIn(lists, project, thing),
      [project, thing]
    )
  )
  const naming = useNaming(project, thing, "head")
  const thinking = useThinking(project, thing)
  const [open, setOpen] = useState(false)
  const anchor = useRef<HTMLHeadingElement>(null)
  // What a press found, before it focused the Pane or closed the menu.
  const pressed = useRef({ at: -1, open: false })
  // When the Pane took the focus: a press that gave it the focus may have
  // drawn it focused already, before its click.
  const focusedAt = useRef(Infinity)
  useLayoutEffect(() => {
    focusedAt.current = focused ? performance.now() : Infinity
  }, [focused])
  const before = useRef<HTMLElement | null>(null)
  const reason = useRef<Reason>(undefined)
  const next = useRef<() => void>(undefined)
  const run = useRun()
  const rename = listed && mayChange(listed) && itemActionOf(listed, "rename")
  const words = thinking ? THINKING : title
  if (!listed || !rename) return <h2 className={PLAIN_TITLE}>{title}</h2>
  // On a focused Pane only: a field that is open in another Pane's header
  // stays that one's.
  if (naming && focused)
    return (
      <TitleField
        project={project}
        listed={listed}
        naming={naming}
        className="max-w-md"
      />
    )
  return (
    <>
      <h2
        ref={anchor}
        className={cn(
          "-ml-1 flex h-6 min-w-0 shrink items-center rounded-control pr-0.5 pl-1 font-medium transition-colors data-open:bg-foreground/6 tile-focused:hover:bg-foreground/6",
          TITLE_TONE
        )}
        data-open={open || undefined}
      >
        <span
          role="button"
          tabIndex={-1}
          aria-haspopup="menu"
          aria-expanded={open}
          className="group/title flex min-w-0 items-center gap-0.5 outline-none"
          // The focus stays where it is, as in the composer.
          onMouseDown={(event) => event.preventDefault()}
          onPointerDown={(event) => {
            if (event.button !== 0) return
            pressed.current = { at: event.timeStamp, open }
            if (!open) before.current = document.activeElement as HTMLElement
          }}
          onClick={() => {
            // The first click on a Pane not focused only focuses it; a
            // click on the open menu's title closed it as it went down.
            const { at, open: wasOpen } = pressed.current
            pressed.current = { at: -1, open: false }
            const was = at >= 0 && focusedAt.current < at
            if (was && !wasOpen) setOpen(true)
          }}
          onDoubleClick={(event) => {
            // Its own, not the header's: the column stays as wide.
            event.stopPropagation()
            // The field takes the focus, not what the menu had.
            reason.current = "outside-press"
            setOpen(false)
            run(rename.id, { project, item: listed.id, from: "head" })
          }}
        >
          <span data-shimmer={thinking || undefined} className="truncate">
            {words}
          </span>
          <ChevronDownIcon
            aria-hidden
            className={cn(
              "size-3.5 shrink-0 text-muted-foreground opacity-0 transition-opacity tile-focused:group-hover/title:opacity-100",
              open && "opacity-100"
            )}
          />
        </span>
      </h2>
      <DropdownMenu
        open={open}
        modal={false}
        onOpenChange={(now, details) => {
          reason.current = details.reason
          setOpen(now)
        }}
        onOpenChangeComplete={(now) => {
          if (now) return
          const act = next.current
          next.current = undefined
          act?.()
        }}
      >
        <DropdownMenuContent
          anchor={anchor}
          aria-label="Task menu"
          className="w-auto min-w-60"
          // A press elsewhere put the focus where it went; else it goes
          // back where it was, as into the composer.
          finalFocus={() =>
            reason.current === "outside-press"
              ? false
              : (before.current ?? true)
          }
        >
          <ThreadRows
            project={project}
            listed={listed}
            where="head"
            later={(act) => {
              next.current = act
            }}
          />
        </DropdownMenuContent>
      </DropdownMenu>
    </>
  )
}

/**
 * The field that names an Item, where its title was (ADR 0077, decision
 * 1): its text all selected; Enter or a click elsewhere keeps it, Esc
 * leaves the old title, and an empty one gives back the title it had by
 * itself. Its ✨ puts the model's title in it, selected. Its App's item
 * actions rename and suggest (ADR 0087, decision 12).
 */
export function TitleField({
  project,
  listed,
  naming,
  className,
}: {
  project: ProjectId
  listed: Listed
  naming: Naming
  className?: string
}) {
  const keyFor = useKeyLabel()
  const run = useRun()
  const input = useRef<HTMLInputElement>(null)
  // None while nothing is typed: the title may change meanwhile.
  const [typed, setText] = useState<string>()
  const text = typed ?? listed.title
  const done = useRef(false)
  const rename = itemActionOf(listed, "rename")
  const suggest = itemActionOf(listed, "suggest")
  const thinking = naming.asking
  // Where the focus was, as the composer, for Enter and Esc to give it
  // back; a click elsewhere puts it where it went.
  const returnTo = useKeyReturn()
  const before = useRef<Element | null>(null)
  // After the field goes, leave the keys with anything that took them
  // meanwhile, as a Pane opened by hand.
  const focusBack = () => {
    const was = before.current
    requestAnimationFrame(() => {
      if (document.activeElement === document.body)
        returnTo(was)?.focus({ preventScroll: true })
    })
  }
  useLayoutEffect(() => {
    // StrictMode runs this again with the field itself in focus.
    before.current ??= document.activeElement
    input.current?.focus()
    input.current?.select()
  }, [])
  const keep = (back = false) => {
    if (done.current) return
    done.current = true
    stopNaming()
    const title = input.current?.value ?? text
    if (rename) run(rename.id, { project, item: listed.id, title })
    if (back) focusBack()
  }
  // It may go with no blur: its card's head turns into its row of tabs, or
  // another Task takes the card. What was typed is kept then too, and the
  // naming ends, so it opens nowhere later by itself.
  const goes = useEffectEvent(() => {
    if (done.current) return
    done.current = true
    if (namingNow(project, listed.id)?.where === naming.where) {
      stopNaming()
      focusBack()
    }
    // An emptied field gives the name back only as its Person says so.
    if (typed?.trim() && rename)
      run(rename.id, { project, item: listed.id, title: typed })
  })
  useEffect(
    // StrictMode runs this once with the field still there.
    () => () => queueMicrotask(() => input.current ?? goes()),
    []
  )
  const cancel = () => {
    done.current = true
    stopNaming()
    focusBack()
  }
  // The title the model offered, as its ✨ or `Shift+F2` asked, goes in
  // the field, selected.
  const { offered } = naming
  const [took, setTook] = useState(offered)
  if (offered !== took) {
    setTook(offered)
    if (offered) setText(offered.title)
  }
  useEffect(() => {
    if (!offered) return
    requestAnimationFrame(() => {
      input.current?.focus()
      input.current?.select()
    })
  }, [offered])
  return (
    <span
      className={cn(
        "relative flex h-6 min-w-40 flex-1 items-center rounded-control bg-background ring-1 ring-ring/60",
        className
      )}
    >
      <input
        ref={input}
        aria-label="Title"
        value={text}
        maxLength={120}
        spellCheck={false}
        className={cn(
          "h-full min-w-0 flex-1 bg-transparent pr-1 pl-1.5 font-medium text-foreground outline-none",
          thinking && "text-transparent"
        )}
        onChange={(event) => setText(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            event.preventDefault()
            keep(true)
          } else if (event.key === "Escape") {
            event.preventDefault()
            event.stopPropagation()
            cancel()
          }
        }}
        onBlur={() => keep()}
        // Nothing of the header's: it is not carried, not made wide.
        onDoubleClick={(event) => event.stopPropagation()}
      />
      {thinking && (
        <span
          data-shimmer=""
          className="pointer-events-none absolute inset-y-0 left-1.5 flex items-center text-meta"
        >
          {THINKING}
        </span>
      )}
      {suggest && (
        <Button
          variant="ghost"
          size="icon-row"
          aria-label="Suggest a title"
          title={keyFor(suggest.id, "Suggest a title")}
          // A corner inside the field's: the small one.
          className={cn(
            "mr-0.5 rounded-small text-muted-foreground",
            thinking && "animate-pulse text-foreground"
          )}
          // The field keeps the focus, so it stays open.
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => run(suggest.id, { project, item: listed.id })}
        >
          <SparklesIcon />
        </Button>
      )}
    </span>
  )
}
