/**
 * The browser Pane's shell (ADR 0013): one row as Helium's compact
 * layout, the tabs in it, in a row of their own under it, or on the left
 * beside the page, as `browser.toml` says, and the slot of the shown tab.
 * Any client's: it is handed the shown tab's `Body`, and what it shows
 * of the Person's pages, which are Electron's, and reaches neither.
 */
import { type ReactNode, type Ref, useEffect, useRef, useState } from "react"
import type {
  Browser as Settings,
  SeenTab,
  Tabs,
} from "@banda/contract/browser"
import { Button } from "@banda/ui/components/button"
import { MachineMark } from "@banda/ui/components/machine-icon"
import { PaneHeader } from "@banda/ui/components/pane-header"
import { TopLayer } from "@banda/ui/components/top-layer"
import { useScope } from "@banda/ui/hooks/use-scope"
import { zoomHandlers } from "@banda/ui/hooks/use-zoom"
import { cn } from "@banda/ui/lib/utils"
import type { ZoomStep } from "@banda/ui/lib/zoom"
import { HOLDS } from "@banda/ui/pane"
import {
  ArrowLeftIcon,
  ArrowRightIcon,
  BotIcon,
  RotateCwIcon,
  SquareIcon,
  XIcon,
} from "lucide-react"
import { addressOf } from "./address"
import { Address } from "./AddressField"
import {
  actionOf,
  BROWSER,
  BROWSER_KEYS,
  type Does,
  isTabKey,
  LEND,
} from "./keys"
import { LentMark } from "./Lend"
import { NewTab } from "./MachineTabs"
import type { PageState } from "./pages"
import type { BrowserArgs, Tab, TabKey } from "./tabs"
import {
  MoreTabs,
  TabIcon,
  TabsSwitch,
  TOP_ROW,
  TOP_TAB,
  wordsOf,
} from "./TabsInView"
import { useLentTo } from "./threads"

/** A machine's name and icon, as its mark takes them. */
export type Named = React.ComponentProps<typeof MachineMark>["named"]

/** What the tabs show, and what they do. */
export type TabsProps = {
  args: BrowserArgs
  /** What the page of the tab `id` says, for a tab of the Person's; none
   * before it is made. */
  stateOf: (id: string) => PageState | undefined
  /** Stops the Agent that drives the page of the tab `id`. */
  onStop: (id: string) => void
  onShow: (at: number) => void
  /** Closes the tab: a machine's on its machine, for everyone. */
  onClose: (at: number) => void
  /** Closes the machine's tab `machine` on its machine, and here. */
  onCloseThere: (machine: number) => void
  /** Takes a tab its machine has no more out of the Pane. */
  onGone: (at: number) => void
  /** Opens a tab of this device; none where the Pane holds none. */
  onNew: (() => void) | false
  /** Opens a tab on the Project's machine, which the Pane then watches;
   * none where that is not offered. */
  onThere: (() => void) | false
  /** Shows the machine's tab `machine`, last seen at `url`. */
  onWatch: (machine: number, url?: string) => void
  /** The machine the Pane's Project is on, which marks its tabs there. */
  machine?: Named | undefined
  /** The Project's tabs on that machine, which the new-tab menu lists. */
  there?: readonly SeenTab[]
}

/** A machine's tab while it shows: whether its first frame is still to
 * come, and whether an Agent drives it, with what stops that Agent
 * there. */
type WatchedNow = { getting: boolean; driven: boolean; onStop: () => void }

/** Back, Forward and Reload. */
type Step = "back" | "forward" | "reload"

/**
 * The shown tab as the Pane's shell asks it: a page of the Person's
 * (`PersonPage.tsx`) or a machine's tab (`MachineTab.tsx`). The shell's
 * buttons and keys go to it, and its parts take their places in the
 * shell.
 */
export type Body = {
  /** Whether the tab has its view: a page of the Person's, once made. */
  made: boolean
  /** What the address shows: whole where its site would not say enough. */
  url: string
  whole: boolean
  /** Opens `to`, an address. */
  open: (to: string) => void
  /** The address gives the keys back. */
  leave: () => void
  /** Gives the keys to the tab, as it shows or its tile takes the focus;
   * false where the address takes them. */
  focus: () => boolean
  /** Whether Back, Forward and Reload go anywhere now. */
  can: Record<Step, boolean>
  step: (to: Step) => void
  loading: boolean
  /** Its icon, where the Pane shows no tabs. */
  icon: { state: PageState | undefined; getting?: boolean }
  /** What ends the address: the lend, or the tab's machine. */
  mark: ReactNode
  /** The header's buttons of the tab's own. */
  tools: ReactNode
  /** Takes the slot's element. */
  held: Ref<HTMLDivElement>
  /** The tab whose page the slot holds in the window's layer. */
  holds?: string
  inSlot: ReactNode
  over?: ReactNode
  /** None while it is the Person's. */
  watched?: WatchedNow
  /** Closes the tab, where that is not the Pane's to do. */
  close?: () => void
  /** A key of the page's. */
  key: (key: Exclude<Does, "address" | TabKey>) => void
  zoom?: (step: ZoomStep) => void
}

/** The Pane's header, its tabs and the address, around the shown tab's
 * body. */
export function Shell({
  title,
  tab,
  tabs,
  body,
  pages,
  tabsAt,
  onMove,
  line,
  tools,
  search,
  phone,
  covered,
  focused,
  onTabKey,
  lendKey,
  close,
}: {
  title: string
  tab: Tab
  tabs: TabsProps
  body: Body
  /** The pages of the tabs, whose keys are the Pane's too. */
  pages: readonly { id: string; element: HTMLElement }[]
  /** Where the tabs are; none where the Pane shows none. */
  tabsAt: Tabs | undefined
  /** Moves the tabs. */
  onMove: (to: Tabs) => void
  /** A line over the slot. */
  line: ReactNode
  /** The header's buttons that are no tab's. */
  tools: ReactNode
  search: Settings["search"]
  phone: boolean
  /** How much of the window's foot a phone's keyboard covers, in px. */
  covered: number
  focused: boolean
  onTabKey: (key: TabKey) => void
  /** Lends the shown tab, or takes it back; false for a key pressed in
   * a page out of sight. */
  lendKey: (pressed?: Event) => boolean
  close: () => void
}) {
  const root = useRef<HTMLDivElement>(null)
  const address = useRef<HTMLInputElement>(null)
  const left = tabsAt === "left"
  const under = tabsAt === "row"
  const { held } = body
  // A tile that takes the focus gives it to its tab, or to the address;
  // so does a tab that comes to show. The first address typed in a tab
  // made its page: it takes the keys.
  const before = useRef({ tab: tab.id, made: body.made })
  useEffect(() => {
    const was = before.current
    before.current = { tab: tab.id, made: body.made }
    const switched = was.tab !== tab.id
    if (body.made && !switched && !was.made) return void body.focus()
    if (!focused) return
    if (!switched && root.current?.contains(document.activeElement)) return
    if (!body.focus()) address.current?.focus()
    // eslint-disable-next-line react-hooks/exhaustive-deps -- as the tab or the focus changes
  }, [focused, body.made, tab.id])

  const open = (typed: string) => body.open(addressOf(typed, search))

  // The browser's keys (ADR 0071, decision 1): its scope is its tile,
  // and each of its tabs' pages, as a key may come from one out of sight.
  const does = (key: Does) => {
    // The address takes the focus with its whole text selected, and
    // selects it again where it has the focus already (#3623).
    if (key === "address") {
      address.current?.focus()
      address.current?.select()
    } else if (isTabKey(key)) {
      if (key === "tab-close" && body.close) body.close()
      // No key opens a tab of this device where the Pane holds none: a
      // new tab is the machine's there.
      else if (tabs.onNew || (key !== "tab-new" && key !== "tab-reopen"))
        onTabKey(key)
      else if (key === "tab-new" && tabs.onThere) tabs.onThere()
    } else body.key(key)
    return true
  }
  const scope = useScope(
    BROWSER,
    {
      ...Object.fromEntries(
        BROWSER_KEYS.map((key) => [actionOf(key.does), () => does(key.does)])
      ),
      ...zoomHandlers(BROWSER, (step) => body.zoom?.(step)),
      [LEND]: (_?: unknown, pressed?: Event) => lendKey(pressed),
    },
    { tile: true, picked: () => tab.id }
  )
  const heldIds = pages.map((each) => each.id).join(" ")
  useEffect(() => {
    const elements = [root.current, ...pages.map((each) => each.element)]
    const stops = elements.map((element) => scope(element))
    return () => stops.forEach((stop) => stop?.())
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the same pages
  }, [heldIds, scope])

  return (
    <div
      ref={root}
      className="flex h-full flex-col"
      // Above a phone's keyboard: the page is laid out for what is left.
      style={
        phone && covered > 0
          ? { height: `calc(100% - ${covered}px)` }
          : undefined
      }
    >
      <PaneHeader
        title={title}
        onClose={close}
        className="gap-1 bg-tile px-1.5"
      >
        {tabsAt === "top" && (
          <TabStrip {...tabs} watched={body.watched} side="top" />
        )}
        {phone ? (
          <TabIcon {...body.icon} />
        ) : (
          <>
            <Button
              variant="ghost"
              size="icon-xs"
              aria-label="Back"
              title="Back (Ctrl+[)"
              disabled={!body.can.back}
              onClick={() => body.step("back")}
            >
              <ArrowLeftIcon />
            </Button>
            <Button
              variant="ghost"
              size="icon-xs"
              aria-label="Forward"
              title="Forward (Ctrl+])"
              disabled={!body.can.forward}
              onClick={() => body.step("forward")}
            >
              <ArrowRightIcon />
            </Button>
            <Button
              variant="ghost"
              size="icon-xs"
              aria-label="Reload"
              title="Reload (Ctrl+R)"
              disabled={!body.can.reload}
              onClick={() => body.step("reload")}
            >
              <RotateCwIcon
                className={body.loading ? "animate-spin" : undefined}
              />
            </Button>
          </>
        )}
        <div
          // Beside the tabs it gives way first, to about 7 characters, and
          // they keep theirs, but takes its room back while it is typed in
          // (#291); alone it fills the row.
          className={cn(
            "@container mx-1 flex h-7 items-center gap-1 rounded-control pr-1 hover:bg-muted has-[input:focus]:bg-muted",
            tabsAt !== "top"
              ? "min-w-32 flex-1"
              : // A machine's name at its end leaves the address its place.
                cn(
                  "w-56 min-w-44 shrink-64",
                  !body.whole && "min-w-24 has-[input:focus]:min-w-44"
                )
          )}
        >
          <Address
            key={tab.id}
            ref={address}
            url={body.url}
            whole={body.whole}
            onOpen={open}
            onLeave={body.leave}
          />
          {body.mark}
        </div>
        {body.tools}
        {tools}
        {tabsAt && <TabsSwitch now={tabsAt} onMove={onMove} />}
      </PaneHeader>
      {under && (
        <div className="flex h-8 shrink-0 items-center border-b bg-tile px-1.5">
          <TabStrip {...tabs} watched={body.watched} side="top" />
        </div>
      )}
      {line}
      <div className="flex min-h-0 flex-1">
        {left && <LeftTabs {...tabs} watched={body.watched} />}
        <div
          ref={held}
          // A machine's tab holds nothing in the window's layer.
          {...(body.holds !== undefined && { [HOLDS]: body.holds })}
          className="relative min-w-0 flex-1 overflow-hidden"
        >
          {body.inSlot}
        </div>
        {body.over}
      </div>
    </div>
  )
}

/** The tabs, with what the shown one says of its machine's. */
type StripProps = TabsProps & { watched: WatchedNow | undefined }

/** How long the pointer rests on the rail before it opens to titles. */
const OPENING = 250

/**
 * The tabs as a narrow rail of icons beside the page, opening to titles
 * while the pointer rests on it. The titles lie over the page, which is
 * drawn over the workspace, so they open in the window's top layer; the
 * pointer in them is still on the rail, as React sees it.
 */
function LeftTabs(tabs: StripProps) {
  const rail = useRef<HTMLDivElement>(null)
  const [over, setOver] = useState<DOMRect | null>(null)
  const timer = useRef(0)
  useEffect(() => () => clearTimeout(timer.current), [])
  return (
    <div
      ref={rail}
      onPointerEnter={() => {
        clearTimeout(timer.current)
        timer.current = window.setTimeout(() => {
          const box = rail.current?.getBoundingClientRect()
          if (box) setOver(box)
        }, OPENING)
      }}
      onPointerLeave={() => {
        clearTimeout(timer.current)
        setOver(null)
      }}
      className="flex w-10 shrink-0 flex-col border-r bg-tile"
    >
      <TabStrip {...tabs} side="left" />
      {over && (
        <TopLayer>
          <div
            data-browser-titles=""
            style={{ top: over.top, left: over.left, height: over.height }}
            className="fixed z-top flex w-60 flex-col border-r bg-popover shadow-float"
          >
            <TabStrip {...tabs} side="titles" />
          </div>
        </TopLayer>
      )}
    </div>
  )
}

/**
 * The tabs and the new-tab button: a row at the start of the Pane's row,
 * as Helium's, or under it, or a column of icons on the rail, or of
 * titles over it.
 */
function TabStrip({
  args,
  stateOf,
  onStop,
  onShow,
  onClose,
  onNew,
  onThere,
  onWatch,
  onCloseThere,
  machine,
  there,
  watched,
  side,
}: StripProps & { side: "top" | "left" | "titles" }) {
  const top = side === "top"
  const row = useRef<HTMLDivElement>(null)
  return (
    <div
      className={cn(
        "flex gap-0.5",
        // On top it keeps the room of +N and New tab, whatever the row.
        top
          ? "min-w-20 flex-auto items-center"
          : "min-h-0 min-w-0 flex-1 flex-col"
      )}
    >
      <div
        ref={row}
        role="tablist"
        aria-label="Tabs"
        aria-orientation={top ? undefined : "vertical"}
        className={cn(
          "flex min-w-0 gap-0.5",
          top ? TOP_ROW : "flex-col overflow-y-auto p-1"
        )}
      >
        {args.tabs.map((tab, at) => (
          <TabItem
            key={tab.id}
            tab={tab}
            state={stateOf(tab.id)}
            shown={at === args.shown}
            machine={tab.machine === undefined ? undefined : machine}
            watched={at === args.shown ? watched : undefined}
            onStop={() => onStop(tab.id)}
            onShow={() => onShow(at)}
            onClose={() => onClose(at)}
            iconOnly={side === "left"}
            className={top ? TOP_TAB : "h-8 w-full shrink-0"}
          />
        ))}
      </div>
      {top && (
        <MoreTabs
          row={row}
          tabs={args.tabs}
          stateOf={stateOf}
          shown={args.shown}
          onShow={onShow}
        />
      )}
      <div
        className={cn(
          !top && "mt-auto p-1",
          side === "left" && "flex justify-center"
        )}
      >
        <NewTab
          onNew={onNew}
          onThere={onThere}
          onWatch={onWatch}
          onCloseThere={onCloseThere}
          machine={machine}
          there={there}
        />
      </div>
    </div>
  )
}

/** One tab: its site's icon, its title, and its close button on hover;
 * the Agent's mark while one drives it, or else the mark of the Thread it
 * is lent to. A machine's tab has its machine's icon after its title,
 * the name in its tooltip, and its close button closes it on its machine,
 * for everyone (ADR 0132, question 10): closing the Pane only stops
 * watching. */
function TabItem({
  tab,
  state,
  shown,
  machine,
  watched,
  onStop,
  onShow,
  onClose,
  iconOnly = false,
  className,
}: {
  tab: Tab
  state: PageState | undefined
  shown: boolean
  /** Its machine, for a machine's tab. */
  machine?: Named | undefined
  watched: WatchedNow | undefined
  onStop: () => void
  onShow: () => void
  onClose: () => void
  iconOnly?: boolean
  className?: string
}) {
  const words = wordsOf(tab, state)
  const lent = state?.lent?.agent
  const lentTo = useLentTo(lent)
  const watches = tab.machine !== undefined
  // A tab driven shows its stop, lent or not (ADR 0029, decision 4); a
  // lent one the Thread's mark otherwise. A machine's tab an Agent drives
  // shows it in place of its close button: nobody closes it under the
  // Agent's hands by a slip.
  const driven = watches && watched?.driven === true
  const mark = watches ? (
    driven && <Driven words={words} onStop={watched!.onStop} />
  ) : state?.dialog ? (
    <span
      className="size-1.5 shrink-0 rounded-full bg-attention"
      aria-label="Page dialog"
    />
  ) : state?.driven || state?.driver ? (
    <Driven words={words} onStop={onStop} />
  ) : (
    lent !== undefined && <LentMark agent={lent} />
  )
  return (
    <div
      role="tab"
      aria-selected={shown}
      aria-label={words}
      data-tip={
        machine
          ? `${words} · on ${machine.name}`
          : lentTo === undefined
            ? words
            : `${words} · lent to ${lentTo}`
      }
      tabIndex={shown ? 0 : -1}
      onClick={onShow}
      // The middle button closes a tab, as in every browser.
      onAuxClick={(event) => {
        if (event.button === 1 && !driven) onClose()
      }}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") onShow()
      }}
      className={cn(
        "group/tab flex min-w-0 cursor-default items-center gap-2 overflow-hidden rounded-control px-2 text-ui text-muted-foreground select-none hover:bg-muted",
        shown && "bg-muted text-foreground",
        iconOnly && "justify-center px-0",
        className
      )}
    >
      {(iconOnly && mark) || (
        <TabIcon state={state} getting={watched?.getting} />
      )}
      {!iconOnly && <span className="min-w-0 flex-1 truncate">{words}</span>}
      {!iconOnly && machine && <MachineMark named={machine} form="icon" />}
      {!iconOnly && mark}
      {!iconOnly && !driven && (
        <button
          type="button"
          aria-label={
            machine ? `Close ${words} on ${machine.name}` : `Close ${words}`
          }
          title={
            machine
              ? `Close tab on ${machine.name} (Ctrl+W)`
              : "Close tab (Ctrl+W)"
          }
          onClick={(event) => {
            event.stopPropagation()
            onClose()
          }}
          className={cn(
            "-mr-1 flex size-5 shrink-0 items-center justify-center rounded-small opacity-0 group-hover/tab:opacity-100 hover:bg-foreground/10 [&_svg]:size-3.5",
            shown && "opacity-100"
          )}
        >
          <XIcon />
        </button>
      )}
    </div>
  )
}

/** The mark of an Agent that drives the tab, a stop under the pointer.
 * A click stops it: in the window's tab a Thread there alone, else every
 * session on the tab ends (ADR 0029, decision 4); in a machine's, the
 * Agent that drives it. */
function Driven({ words, onStop }: { words: string; onStop: () => void }) {
  return (
    <button
      type="button"
      aria-label={`Stop the Agent in ${words}`}
      title="An Agent drives this tab: click to stop it"
      onClick={(event) => {
        event.stopPropagation()
        onStop()
      }}
      className="group/stop flex size-5 shrink-0 items-center justify-center rounded-small text-primary hover:bg-foreground/10 [&_svg]:size-3.5"
    >
      <BotIcon className="group-hover/stop:hidden" />
      <SquareIcon className="hidden fill-current group-hover/stop:block" />
    </button>
  )
}
