import {
  useCallback,
  useContext,
  useEffect,
  useEffectEvent,
  useMemo,
  useRef,
  useState,
  type MouseEvent,
} from "react"
import type { Engine, ProjectId } from "@banda/contract"
import { type Owner, withHost } from "@banda/core"
import { reachWords, UNKNOWN, useReach } from "@banda/core/react"
import { Button } from "@banda/ui/components/button"
import {
  HeaderSlot,
  PaneHeader,
  TileHeader,
} from "@banda/ui/components/pane-header"
import { LookAct, lookPlace, stepLook } from "@banda/ui/components/look-buttons"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { FIELDS } from "@banda/ui/lib/keys"
import { cn } from "@banda/ui/lib/utils"
import type { Args } from "@banda/ui/module"
import { seenNamed, useModules } from "@banda/ui/hooks/use-status"
import {
  IN_PROGRAM,
  type Label,
  paneHost,
  type PaneProps,
  type PaneState,
  type Place,
} from "@banda/ui/pane"
import {
  ChevronLeftIcon,
  ChevronRightIcon,
  Maximize2Icon,
  Minimize2Icon,
  SquareArrowOutUpRightIcon,
} from "lucide-react"
import { labelOf } from "../registry"
import { gateOf, type Handle, PaneMount, usePaneHandles } from "../tiling/mount"
import { Elsewhere } from "../tiling/PaneFrame"
import { PaneSlot } from "../tiling/PaneSlot"
import { find } from "../tiling/model"
import { opening } from "../tiling/opening"
import type { Shell } from "./actions"
import { useTop } from "./top"

/** What peeks over the desk: a Pane of a Project, whether it fills the
 * desk, whether it shows over the whole window, as a chat's blocks open
 * (`whole`, #3671), which has no fill of its own, and the Quick Look
 * button of the block that asked for it, if one did (`from`, #3654), with
 * the tile it was asked in, whose Group it joins once kept (`tile`). */
export type Peeked = {
  project: ProjectId
  pane: PaneState
  fill: boolean
  whole: boolean
  from: HTMLElement | null
  tile?: string
}

/** Quick Look's tile over the desk (ADR 0073, decision 7): one Pane, in
 * no workspace, and whether it fills the desk. It is on its layer of the
 * Top layer's stack, which closes it on an Esc nothing kept while it is on
 * top, and takes no keys. */
export function usePeek() {
  const [peek, setPeek] = useState<Peeked | null>(null)
  const peekNow = useRef(peek)
  useEffect(() => {
    peekNow.current = peek
  }, [peek])
  const closePeek = useCallback(() => setPeek(null), [])
  const fillPeek = useCallback(() => {
    // Over the whole window it has no more to fill: its key closes it, and
    // is the menu's again.
    if (!peekNow.current || peekNow.current.whole) {
      setPeek(null)
      return false
    }
    setPeek((was) => was && { ...was, fill: !was.fill })
    return true
  }, [])
  useTop(peek !== null, {
    part: "peek",
    layer: "peek",
    keys: false,
    close: closePeek,
  })
  return { peek, setPeek, peekNow, closePeek, fillPeek }
}

/**
 * Quick Look's tile (ADR 0073, decision 7): a Pane that floats over the
 * desk, in no workspace, and leaves the tiling as it is. It takes no
 * focus: the Pane it was opened from keeps the keys, as a tree its arrows,
 * and a Pane of the same kind it shows next takes the new args, so it is
 * not drawn anew. Floating as the window's menus do: their fill and hairline,
 * a deep shadow, and a blur of what is under it. Its Open makes it a Pane
 * of the workspace; ⌥Space, or its button, has it fill the desk. Its Pane
 * is drawn from its owner's session, as a Frame's is, on the machine its
 * Project is on, its acts go through the one router, and its header names
 * that machine as a Frame's does (ADR 0106, decision 1).
 */
export function Peek({
  peek,
  shell,
  onUpdate,
  onFill,
  onClose,
}: {
  peek: Peeked
  /** What opens a Pane the peeking Pane asks for, in the workspace, opens
   * it there itself, and runs actions. */
  shell: Pick<Shell, "change" | "drawn" | "open" | "run">
  onUpdate: (pane: PaneState) => void
  onFill: () => void
  onClose: () => void
}) {
  // The tile it was asked in, while a workspace has it: not one closed
  // since, nor the drawer's. What opens from here opens as a click there.
  const asked = peek.tile
  const tile = useCallback(
    () =>
      asked !== undefined && find(shell.drawn(), asked) ? asked : undefined,
    [asked, shell]
  )
  const run = useCallback(
    (action: string, args?: Args) => shell.run(action, args, tile()),
    [shell, tile]
  )
  const open = (project: ProjectId, pane: PaneState, place?: Place) =>
    shell.change((w) => opening(w, project, pane, { place, from: tile() }))
  const onOpen = () => {
    const from = tile()
    shell.open(peek.pane, peek.project, {
      again: false,
      update: true,
      // As its block's own button opens it.
      ...(from !== undefined && { from, via: "click" }),
    })
  }
  const keyFor = useKeyLabel()
  const { project, pane, fill, whole, from } = peek
  // A press that began on the backdrop: its click closes Quick Look, and a
  // drag of a picture that ends there does not.
  const pressed = useRef(false)
  useQuickLookKeys(from, onOpen, onClose)
  // Where the block it shows stands among its Pane's, as the page draws
  // them now.
  const place = whole ? lookPlace(from) : null
  // What the Pane says it shows, kept for the header while it peeks, and
  // while what peeks in its place is of its kind, which says its own; one
  // of another kind shows its own title, not this one's (#3641).
  const [said, setSaid] = useState<{ kind: string; label: Label | null }>()
  const label = useCallback(
    (label: Label | null) => setSaid({ kind: pane.kind, label }),
    [pane.kind]
  )
  const { title, detail, Icon } = labelOf(
    pane,
    (said?.kind === pane.kind && said.label) || undefined
  )
  // Its machine as the directory says, its args' only as an arrangement
  // written before kept it; none the Window knows, it opens on none.
  const reach = useReach(project, paneHost(pane))
  const there = reach.host ?? undefined
  const owner = useMemo(
    () => ({ project, pane: withHost(pane, there) }),
    [project, pane, there]
  )
  const actions = (
    <>
      <LookAct
        name={whole ? "Open as Pane" : "Open"}
        title={whole ? "Open as Pane · ↵" : "Open as a Pane · ↵"}
        icon={<SquareArrowOutUpRightIcon />}
        onClick={onOpen}
      />
      {!whole && (
        <Button
          variant="ghost"
          size="icon-xs"
          aria-label={fill ? "Float over the desk" : "Fill the desk"}
          aria-pressed={fill}
          title={keyFor(
            "menu.open",
            fill ? "Float over the desk" : "Fill the desk"
          )}
          className="shrink-0"
          onClick={onFill}
        >
          {fill ? <Minimize2Icon /> : <Maximize2Icon />}
        </Button>
      )}
    </>
  )
  // What it shows, on its machine: as a Frame's, arc going away shows on
  // it, which needs the machine's session to show anything; its machine
  // not known yet, it waits for it, in its words.
  const body = (
    <>
      {there && reach.engine && (
        <div className="relative z-float h-0 shrink-0">
          <div className="pointer-events-none absolute inset-x-2 top-1 flex justify-center">
            <PaneSlot project={project} pane={pane} at="pill" />
          </div>
        </div>
      )}
      {reach.engine ? (
        <FloatingPane
          engine={reach.engine}
          owner={owner}
          elsewhere={there !== undefined}
          project={project}
          pane={pane}
          open={open}
          update={onUpdate}
          close={onClose}
          label={label}
          run={run}
          peek
          alone
        />
      ) : (
        <Elsewhere
          machine={there ? (reach.shown?.named ?? seenNamed(there)) : undefined}
        >
          {reach.host === null
            ? UNKNOWN
            : there && reachWords(there, reach.shown, seenNamed)}
        </Elsewhere>
      )}
    </>
  )
  const header = (
    <PaneHeader
      title={title}
      icon={Icon}
      onClose={onClose}
      closeTitle="Close · Space or Esc"
      className={
        whole ? `${ON_SCRIM} border-b-0 frame:ms-(--frame-inset)` : undefined
      }
    >
      <h2 className="min-w-0 truncate font-medium">{title}</h2>
      {whole && place && (
        <span className="flex shrink-0 items-center gap-1 text-meta text-muted-foreground tabular-nums">
          <Step by={-1} from={from} place={place} inLine />
          {place.at} / {place.of}
          <Step by={1} from={from} place={place} inLine />
        </span>
      )}
      {detail && (
        <span className="max-w-fit min-w-0 flex-[1_1_0] truncate text-meta text-muted-foreground">
          {detail}
        </span>
      )}
      <PaneSlot project={project} pane={pane} at="project" />
    </PaneHeader>
  )
  const shared = {
    "aria-label": `Quick Look: ${title}`,
    "data-peek": "",
    "data-top": "peek",
    "data-selected": "true",
  }
  if (whole)
    // Over the whole window at once, the sidebar and the Bar too, on a
    // backdrop with no tile (#3671): its line lies on the backdrop, and so
    // does a block that sits at its own size (`data-own-size`); anything
    // else has a sheet. A click on the backdrop closes it; its press goes
    // no further, so the keys stay on the block. On the system's title bar
    // it takes its presses itself, beside the system's buttons.
    return (
      <div
        className="@container/look fixed inset-0 z-peek flex animate-in flex-col bg-scrim/75 p-2 backdrop-blur-xs duration-(--dur-fast) fade-in-0 motion-reduce:animate-none frame:[-webkit-app-region:no-drag]"
        onPointerDown={(event) => {
          pressed.current = event.button === 0 && onBackdrop(event)
          if (pressed.current) event.preventDefault()
        }}
        onClick={(event) => {
          if (pressed.current && onBackdrop(event)) onClose()
        }}
      >
        <section
          {...shared}
          data-whole=""
          className="group/tile flex min-h-0 flex-1 flex-col gap-2"
        >
          <TileHeader value={{ actions }}>
            <HeaderSlot>
              {header}
              <div className="flex min-h-0 flex-1 items-center gap-3">
                <Step by={-1} from={from} place={place} />
                <div
                  data-look-sheet=""
                  className="flex h-full min-w-0 flex-1 flex-col overflow-hidden rounded-card bg-popover shadow-lift has-data-own-size:bg-transparent has-data-own-size:shadow-none has-data-[slot=spinner]:bg-transparent has-data-[slot=spinner]:shadow-none"
                >
                  {body}
                </div>
                <Step by={1} from={from} place={place} />
              </div>
            </HeaderSlot>
          </TileHeader>
        </section>
      </div>
    )
  return (
    <div className={`${CENTRED} z-peek`}>
      <section
        {...shared}
        data-fill={fill || undefined}
        className={`${FLOATING} group/tile pointer-events-auto flex h-[82%] w-[min(100%,max(64%,36rem),56rem)] animate-in flex-col overflow-hidden transition-[width,height] duration-200 ease-out fade-in-0 zoom-in-95 data-fill:h-full data-fill:w-full motion-reduce:animate-none motion-reduce:transition-none`}
      >
        <TileHeader value={{ actions }}>
          <HeaderSlot>
            {header}
            {body}
          </HeaderSlot>
        </TileHeader>
      </section>
    </div>
  )
}

/** The line of Quick Look over the whole window lies on its backdrop,
 * dark on every theme: its words and buttons are light. */
const ON_SCRIM =
  "text-foreground [--foreground:var(--color-paper)] [--muted-foreground:color-mix(in_srgb,var(--color-paper)_70%,transparent)] [--muted:color-mix(in_srgb,var(--color-paper)_14%,transparent)]"

/** Whether a press is on the backdrop: on no button, line or step, no
 * block that sits at its own size, no sheet, and no menu of its own, which
 * is drawn outside it. */
function onBackdrop({ target, currentTarget }: MouseEvent): boolean {
  if (!(target instanceof Element) || !currentTarget.contains(target))
    return false
  if (target.closest("button, header, [data-look-step], [data-own-size]"))
    return false
  const sheet = target.closest("[data-look-sheet]")
  // While it loads, its spinner is on the backdrop too.
  return (
    !sheet ||
    sheet.querySelector("[data-own-size], [data-slot=spinner]") !== null
  )
}

/** A step of Quick Look over the whole window to the block before or
 * after, as ← and → step (`stepLook`): at its side, or `inLine`, beside
 * its place, where the window is too narrow for sides. None when no block
 * opened what it shows. */
function Step({
  by,
  from,
  place,
  inLine = false,
}: {
  by: 1 | -1
  from: HTMLElement | null
  place: ReturnType<typeof lookPlace>
  inLine?: boolean
}) {
  if (!place) return null
  const name = by < 0 ? "Previous" : "Next"
  return (
    // The press is the step's, at the first and the last too, where its
    // button takes none; and it takes no focus: the keys stay where they
    // were, as ← and →.
    <span
      data-look-step=""
      className={cn(
        "shrink-0",
        inLine ? "flex @4xl/look:hidden" : "hidden @4xl/look:flex"
      )}
      onMouseDown={(event) => event.preventDefault()}
    >
      <Button
        variant="ghost"
        size={inLine ? "icon-xs" : "icon"}
        aria-label={name}
        title={`${name} · ${by < 0 ? "←" : "→"}`}
        className={cn(ON_SCRIM, "bg-muted", !inLine && "rounded-full")}
        disabled={by < 0 ? place.at <= 1 : place.at >= place.of}
        tabIndex={-1}
        onClick={() => stepLook(from, by)}
      >
        {by < 0 ? <ChevronLeftIcon /> : <ChevronRightIcon />}
      </Button>
    </span>
  )
}

/** Where a key is the control's own, not Quick Look's: what is typed
 * in, what is pressed or picked, a list's or a menu's arrows, a player, a
 * terminal. Quick Look takes its keys only elsewhere, or on the Quick Look
 * button of the block it shows. */
const OWN_KEYS = [
  FIELDS,
  IN_PROGRAM,
  "[data-takes-keys], a[href], button, summary, label, audio, video, [role=dialog], [role=alertdialog]",
  ..."button link checkbox radio radiogroup switch tab tablist menu menubar menuitem menuitemcheckbox menuitemradio option listbox tree treeitem grid gridcell slider scrollbar searchbox toolbar"
    .split(" ")
    .map((role) => `[role=${role}]`),
].join(", ")

/**
 * Quick Look's keys while it shows (#3654), on the window before a Pane's:
 * ↵ keeps it as a Pane, Space closes it, and ← → step to the block before
 * or after the one it shows, in its Pane's order (`stepLook`). A control
 * keeps its own keys (`OWN_KEYS`), but the Quick Look button of the block
 * it shows: the block that asked for it (`Peeked.from`); what another
 * road shows has none, and no steps.
 */
function useQuickLookKeys(
  from: HTMLElement | null,
  onOpen: () => void,
  onClose: () => void
) {
  const step = useEffectEvent((by: 1 | -1) => stepLook(from, by))
  const opener = useEffectEvent(
    (target: Element) =>
      target.closest("[data-quick-look]") === from && from !== null
  )
  const keep = useEffectEvent(onOpen)
  const close = useEffectEvent(onClose)
  useEffect(() => {
    const keys: Record<string, () => boolean> = {
      ArrowLeft: () => step(-1),
      ArrowRight: () => step(1),
      Enter: () => (keep(), true),
      " ": () => (close(), true),
    }
    const onKey = (event: KeyboardEvent) => {
      if (event.isComposing) return
      if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey)
        return
      const target = event.target instanceof Element ? event.target : null
      if (target?.closest(OWN_KEYS) && !opener(target)) return
      if (!Object.hasOwn(keys, event.key) || !keys[event.key]!()) return
      event.preventDefault()
      event.stopPropagation()
    }
    window.addEventListener("keydown", onKey, true)
    return () => window.removeEventListener("keydown", onKey, true)
  }, [])
}

/** The room Quick Look's tile stands centred in: the middle beside the
 * sidebar, less the outer gap. */
const CENTRED =
  "pointer-events-none absolute inset-0 flex items-center justify-center py-(--gap-outer) pr-(--gap-outer) pl-[calc(var(--gap-outer)+var(--sidebar-inset))]"

/** The card what floats over the desk is drawn on, Quick Look's tile, the
 * Sheet and the new window's sidebar as it slides out: as the window's menus, their fill and hairline, a deep
 * shadow, and a blur of what is under it. */
export const FLOATING =
  "rounded-card bg-popover/95 text-popover-foreground shadow-lift ring-1 ring-foreground/10 backdrop-blur-xl backdrop-saturate-150"

/** A Pane drawn over the desk, in no workspace, on its card's own fill:
 * a view that paints the page's background, as code does, paints the
 * card's. A Pane it opens goes in the workspace. It is mounted as a
 * Frame mounts its Pane (`PaneMount`), on its `owner`'s session `engine`,
 * and shows as that engine's Apps say (`gateOf`): on another machine
 * (`elsewhere`), by the router. */
export function FloatingPane({
  engine,
  machines,
  owner,
  elsewhere = false,
  project,
  pane,
  open,
  update,
  close,
  label,
  run,
  focused = false,
  peek = false,
  alone = false,
}: {
  engine: Engine
  machines?: PaneProps<Args>["machines"]
  owner: Owner
  elsewhere?: boolean
  project: ProjectId
  pane: PaneState
  open: (project: ProjectId, pane: PaneState, place?: Place) => void
  update: (pane: PaneState) => void
  close: () => void
  label: (label: Label | null) => void
  run: (action: string, args?: Args) => void
  focused?: boolean
  peek?: boolean
  /** Nothing can be drawn beside it (`PaneProps.alone`), as in Quick Look. */
  alone?: boolean
}) {
  const { runs } = usePaneHandles(owner, run, pane)
  const gate = gateOf(pane, elsewhere ? runs : undefined, useModules(engine))
  // The window's row under a header, as the Sheet's switch between
  // machines, shows with no Pane too: it is the way to another machine.
  const { under } = useContext(TileHeader)
  const handle: Handle = {
    open: (next, place, other) =>
      // Nothing stands beside Quick Look.
      place !== "apart" && open(other ?? project, next, place),
    update: (args) => update({ kind: pane.kind, args }),
    close,
    label,
  }
  return (
    <div className="min-h-0 flex-1 [--background:var(--popover)]">
      {"why" in gate ? (
        <>
          {under}
          <p className="p-4 text-ui text-muted-foreground">{gate.why}</p>
        </>
      ) : (
        <PaneMount
          kind={gate.opens}
          engine={engine}
          machines={machines}
          project={project}
          pane={pane}
          owner={owner}
          elsewhere={elsewhere}
          focused={focused}
          peek={peek}
          alone={alone}
          handle={handle}
          run={run}
        />
      )}
    </div>
  )
}
