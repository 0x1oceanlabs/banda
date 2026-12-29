import { ThreadMark } from "@banda/ui/components/banda-mark"
import { Emblem, emblemOf, type EmblemOf } from "@banda/ui/components/emblem"
import type { ProjectSummary } from "@banda/contract"
import { useHeldDoes } from "@banda/ui/hooks/use-held-does"
import { useMinute } from "@banda/ui/hooks/use-now"
import { THINKING, useThinking } from "@banda/ui/lib/naming"
import { short } from "@banda/ui/lib/words"
import {
  ArchiveRestoreIcon,
  CheckIcon,
  ClockIcon,
  type LucideIcon,
  Undo2Icon,
} from "lucide-react"
import {
  createContext,
  Fragment,
  type ReactElement,
  type ReactNode,
  useContext,
} from "react"
import type { Act } from "../model/acts"
import { awayShort, unfitShort, unfitTip } from "../../machines/words"
import { type Place, Where, WhereCard } from "../../machines/Where"
import { keyOf, type Row } from "../model/rows"
import { Card, type CardLine, type Drawn, type ShownAct } from "./Card"
import {
  type CardModel,
  saysWords,
  type Slot,
  spokenOf,
  timeShown,
  workSaid,
} from "./model"
import {
  CardTitle,
  Diff,
  EDGE,
  MarkCell,
  Meta,
  PaneIcons,
  Parent,
  PlanCount,
  ProjectName,
  PullChip,
  Says,
  Works,
} from "./parts"
import { CardTime } from "./Time"

const NO_HARNESSES: readonly EmblemOf[] = []
const NO_ACTS: readonly CardAct[] = []

/** What a card offers under the pointer (`acts.ts`): the act; the key
 * in force that does it, and a note, both said in its tooltip; and what
 * it does from the card it was pressed on. `run` stays a function, as it
 * was: it takes that card, which the Later's picker stands by, and runs
 * the act by its id (`useActs`). */
export type CardAct = {
  act: Act
  key?: string
  note?: string
  run: (card: Element) => void
}

/** The sidebar gives this machine's Project Sign its menu (ADR 0098,
 * decision 14), with its name on line 3 or alone beside the Mark. */
export const SignMenu = createContext<
  | ((
      project: ProjectSummary,
      sign: ReactElement,
      alone?: boolean
    ) => ReactElement)
  | undefined
>(undefined)

/** Holds the cards of a list: one card, beside the sidebar, says where
 * the Task of any of them works. */
export function CardsShare({ children }: { children: ReactNode }) {
  return <WhereCard edge={EDGE}>{children}</WhereCard>
}

/** Each act's icon and name (ADR 0098, decision 10), on the card and in
 * its menu. */
export const ACT_LOOK: Readonly<
  Record<Act, { icon: LucideIcon; name: string }>
> = {
  later: { icon: ClockIcon, name: "Later" },
  archive: { icon: CheckIcon, name: "Archive" },
  wake: { icon: Undo2Icon, name: "Wake" },
  unarchive: { icon: ArchiveRestoreIcon, name: "Unarchive" },
}

/** `act` as its card shows it: its look, and its key and note in its
 * tooltip. */
const shownAct = ({ act, key, note, run }: CardAct): ShownAct => {
  const { icon, name } = ACT_LOOK[act]
  const named = key ? `${name} (${key})` : name
  return {
    id: act,
    icon,
    name,
    title: note ? `${named} · ${note}` : named,
    run,
  }
}

/**
 * A Thread's card (ADR 0098, decisions 8 and 9), from its model
 * (`model.ts`), drawn by the one `Card`. A child under its parent starts
 * with ↳, and its lines go in by as much (decision 24). Colour is only on
 * a call's mark and time. Its times are drawn again as each minute
 * begins, on one timer for every card (`useMinute`), and, at work, as
 * what its Agent does shows (`useHeldDoes`). A click opens the Pane it stands
 * for, by `pane.pick`; a screen reader hears it by `spokenOf`. Its acts
 * show under the pointer (decision 10).
 */
export function ThreadCard({
  card: model,
  row,
  current,
  picked = false,
  acts = NO_ACTS,
  block,
  field,
  harnesses = NO_HARNESSES,
}: {
  card: CardModel
  /** The row it is drawn from: what it opens, and whose title a model
   * may be writing. */
  row: Row
  /** Its Thread is the open one. */
  current: boolean
  /** The list's keys act on it. */
  picked?: boolean
  /** What it offers under the pointer, Later first. */
  acts?: readonly CardAct[]
  /** It stands in the open Task's block: its title is the open one's,
   * never grey, and the fill the block's (`Drawn.block`). */
  block?: Drawn["block"]
  /** The field that names it, in its title's place (ADR 0077): a click
   * on the card then opens nothing. */
  field?: ReactNode
  /** The Harness list its emblem is read from; none, the Harness's own. */
  harnesses?: readonly EmblemOf[]
}) {
  // Its words, its time and its Mark never disagree.
  const does = useHeldDoes(model.does)
  const card = does === model.does ? model : { ...model, does }
  const now = useMinute()
  const unfit = card.unfit && unfitTip(card.unfit.bandas, card.unfit.machine)
  const spoken = spokenOf(card, now, unfit)
  const slot = (part: Slot, at: number) => (
    <Fragment key={`${part.kind}${at}`}>
      {part.kind === "title" && field ? (
        field
      ) : (
        <Piece
          slot={part}
          card={card}
          row={row}
          current={current}
          open={block !== undefined}
          now={now}
          unfit={unfit}
          harnesses={harnesses}
        />
      )}
    </Fragment>
  )
  const lines = card.lines.map((line): CardLine => ({
    left: line.left.map(slot),
    right: line.right.length > 0 && line.right.map(slot),
  }))
  return (
    <Card
      card={{
        stop: keyOf(row.host, row.listed.id),
        picked,
        lines,
        row: true,
        // One being named has none, and opens nothing.
        acts: field ? [] : acts.map(shownAct),
        // One being named folds nothing: its clicks are the field's.
        block: block && field ? { ...block, fold: undefined } : block,
        ...(field
          ? {}
          : {
              name: spoken.name,
              description: spoken.description || undefined,
              // Opens the Pane it stands for, where a workspace shows
              // it, or in a new column of the current one (`pane.pick`).
              press: {
                action: "pane.pick",
                args: { project: row.project.id, pane: row.listed.pane },
              },
            }),
        tone: card.tone,
        current,
        away: card.away !== undefined || card.unfit !== undefined,
        under: card.child?.under === true,
      }}
    />
  )
}

/** What a slot of a Thread's card draws, by the parts every card has. */
function Piece({
  slot,
  card,
  row,
  current,
  open,
  now,
  unfit,
  harnesses,
}: {
  slot: Slot
  card: CardModel
  row: Row
  current: boolean
  /** It stands in the open Task's block. */
  open: boolean
  now: number
  /** Its machine's Bandas, where this window cannot read it (#2026). */
  unfit?: string
  harnesses: readonly EmblemOf[]
}) {
  const withMenu = useContext(SignMenu)
  // Its words stand as of when its machine was last heard, while away.
  const at = card.away?.since ?? now
  // Where it works, as the card of its Project's and its machine's signs
  // says it.
  const place: Place = {
    project: row.project.id,
    summary: row.project,
    host: row.host,
    copy: row.listed.copy,
    leader: card.child?.arc && {
      name: card.child.parent,
      away: card.child.arc.away,
    },
  }
  switch (slot.kind) {
    case "mark":
      // Its look's colour, or its weight for what calls no one (ADR 0099,
      // decisions 1 and 10; ADR 0107 for a working one's muted blue); at
      // work, what its card holds its Agent does; open, no call (decision
      // 5).
      return (
        <MarkCell>
          <ThreadMark
            listed={row.listed}
            look={slot.look}
            doing={card.does?.doing}
            held
            current={current}
            className="size-3.5"
          />
        </MarkCell>
      )
    case "title":
      return <Title row={row} card={card} open={open} />
    case "time":
      return <CardTime time={timeShown(card)} now={at} quiet={card.quiet} />
    case "says": {
      const text = saysWords(slot, (when) => short(when, at))
      if (card.section) {
        // Keep a verb for a wait and a fallback when no detail came.
        const wait = slot.word === "Waits on" || slot.word === "Waits:"
        const words = wait && text ? `${slot.word} ${text}` : text || slot.word
        return <Says text={words} tip={slot.tip} />
      }
      return (
        <Says
          word={slot.word}
          text={text}
          tip={slot.tip}
          quiet={card.quiet !== undefined}
        />
      )
    }
    case "works": {
      const words = workSaid(card, at)
      return card.section ? <Says text={words} /> : <Works words={words} />
    }
    case "diff":
      return <Diff added={slot.added} removed={slot.removed} />
    case "plan":
      return <PlanCount {...slot} waits={!card.section && slot.waits} />
    case "pull":
      return <PullChip pull={slot} />
    case "project": {
      const sign = slot.alone ? (
        <Where place={place} size={14} project />
      ) : (
        <ProjectName project={slot.project} />
      )
      // This machine's has the Project's menu (ADR 0098, decision 14); a
      // Thread's own No Project has none.
      return withMenu && row.host === undefined && !slot.project.scratch
        ? withMenu(slot.project, sign, slot.alone)
        : sign
    }
    case "parent":
      return <Parent title={slot.title} />
    case "planMode":
      return <Meta>Plan</Meta>
    case "machine":
      // A machine (ADR 0095, decision 5): its icon and name, small and
      // muted, with no border; its icon alone where room is short or the
      // Person asked.
      return (
        <Where
          place={place}
          size={14}
          machine={slot.machine}
          named={slot.named}
        />
      )
    case "panes":
      return <PaneIcons panes={slot.panes} />
    case "harness":
      // Its account's emblem (ADR 0093, decision 1).
      return <Emblem of={emblemOf(harnesses, slot.id, slot.name)} />
    case "away": {
      // Since when its machine is out of reach, by the list's clock, after
      // the machine's name: "arc · away 12m" (decision 18).
      // Or which Banda it runs, where this window cannot read it (#2026).
      const words = card.unfit
        ? unfitShort(card.unfit.bandas)
        : card.away && awayShort(card.away, now)
      return words && <Meta tip={unfit}>{slot.dot ? `· ${words}` : words}</Meta>
    }
  }
}

/** The card's title, at 500 in Your turn, grey at work and dimmer put
 * away; in the open Task's block at 500 and never grey. While a model
 * writes one, it shimmers (ADR 0077, decision 3). */
function Title({
  row,
  card,
  open,
}: {
  row: Row
  card: CardModel
  open: boolean
}) {
  const thinking = useThinking(row.project.id, row.listed.id)
  return (
    <CardTitle
      title={thinking ? THINKING : card.title}
      tip={thinking ? undefined : card.title}
      strong={card.place === "turn"}
      quiet={open ? undefined : card.quiet}
      shimmer={thinking}
    />
  )
}
