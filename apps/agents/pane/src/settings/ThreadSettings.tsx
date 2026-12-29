import type { Fence, ProjectId } from "@banda/contract"
import type {
  HarnessOption,
  Mode,
  OwnMode,
  Settings,
  Shield,
} from "@banda/contract/agents"
import { useMachines, useRun } from "@banda/core/react"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { Button } from "@banda/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuCheckboxItem,
  DropdownMenuShortcut,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import {
  ChevronDownIcon,
  CircleDashedIcon,
  CircleAlertIcon,
  InfoIcon,
  ShieldAlertIcon,
  ShieldCheckIcon,
  ShieldEllipsisIcon,
  ShieldIcon,
  ShieldQuestionMarkIcon,
  type LucideIcon,
} from "lucide-react"
import { notNow, PROJECT_CARD, useNotNow } from "@banda/ui/lib/not-now"
import { useContext, useRef } from "react"
import { cn } from "@banda/ui/lib/utils"
import { Docked } from "../entries/parts/Card"
import {
  FOOTER_CONTROL,
  FOOTER_ICON,
  FoldRow,
  Folded,
  foldSide,
  useFoldAlign,
} from "../composer/footer"
import { choose, chosen } from "../thread/state"
import { fullAccessAbout, fullAccessIs, reasonOf, warns } from "./fence"

/** The modes in the order of how freely the Agent acts (ADR 0003,
 * decision 9); `short`, the word its control in Settings shows for a
 * name too long for it. What Full access means follows the fence
 * (`fullAccessAbout`). */
const MODES: (Choice & {
  id: Mode
  icon: LucideIcon
  short?: string
  /** What it asks about, in a new Task's quiet line; none for the one
   * that never asks. */
  asks?: string
})[] = [
  {
    id: "supervised",
    name: "Supervised",
    about: "Asks before it changes anything.",
    asks: "asks before changes",
    icon: ShieldIcon,
  },
  {
    id: "accept_edits",
    name: "Auto-accept edits",
    short: "Accept edits",
    about: "Edits files without asking, and asks before anything else.",
    asks: "asks before anything but edits",
    icon: ShieldCheckIcon,
  },
  {
    id: "auto",
    name: "Auto",
    about: "Decides itself what to ask about.",
    asks: "asks when it needs your yes",
    icon: ShieldEllipsisIcon,
  },
  {
    id: "full_access",
    name: "Full access",
    icon: ShieldAlertIcon,
  },
]

/** A choice in a menu: its icon, its name, and what it means under it. */
export type Choice = {
  id: string
  name: string
  about?: string
  icon?: LucideIcon
  /** What stands before its name instead of an icon, as a Project's sign. */
  mark?: React.ReactNode
}

/** `choices` as a menu's radio items, `value` checked. */
function ChoiceItems({
  value,
  choices,
  onChange,
}: {
  value: string
  choices: Choice[]
  onChange: (id: string) => void
}) {
  return (
    <DropdownMenuRadioGroup value={value} onValueChange={onChange}>
      {choices.map(({ id, name, about, icon: Icon, mark }) => (
        <DropdownMenuRadioItem key={id} value={id} closeOnClick>
          {mark ?? (Icon && <Icon />)}
          <span className="flex flex-col">
            <span className="font-medium">{name}</span>
            {about && (
              <span className="text-meta text-muted-foreground">{about}</span>
            )}
          </span>
        </DropdownMenuRadioItem>
      ))}
    </DropdownMenuRadioGroup>
  )
}

/** `mode`, as {@link MODES} words it; one this window does not know
 * reads as Supervised, the mode that asks. */
function modeOf(mode: Mode) {
  return MODES.find((m) => m.id === mode) ?? MODES[0]
}

/** What the mode of `settings` asks about, in the words of a new Task's
 * quiet line; none for Full access, which never asks, nor for a mode of
 * the Agent's own whose shield Banda does not know. */
export function modeAsks(
  settings: Settings,
  modes?: readonly OwnMode[],
  runs?: string
): string | undefined {
  const own = modes && ownOf(settings, modes, runs)
  if (own && !own.shield) return undefined
  return modeOf(own?.shield ? SHIELDS[own.shield] : settings.mode).asks
}

/** Each shield's Banda word (ADR 0200): a mode of the Agent's own is
 * drawn by the icon of the one that lets it act as freely, and a pick of
 * it says that word too, which an older engine runs. */
const SHIELDS: Record<Shield, Mode> = {
  asks: "supervised",
  edits: "accept_edits",
  decides: "auto",
  full: "full_access",
}

/** A mode of the Agent's own's icon: its shield's, or a mark that claims
 * nothing where Banda does not know how freely it acts (ADR 0200,
 * decision 2). */
const ownIcon = (mode: OwnMode): LucideIcon =>
  mode.shield ? modeOf(SHIELDS[mode.shield]).icon : CircleDashedIcon

/** A mode of the Agent's own as a choice of the menu: its name, line and
 * icon. */
const ownChoice = (mode: OwnMode): Choice => ({
  id: mode.id,
  name: mode.name,
  ...(mode.about && { about: mode.about }),
  icon: ownIcon(mode),
})

/** The mode in force among the Agent's own: the one the Task chose, else
 * the first of the shield its Banda word says, as an old value reads,
 * else the one the Agent `runs`, as its engine says, which is how one of
 * modes Banda does not know, as Gemini's, reads. */
export function ownOf(
  settings: Settings,
  modes: readonly OwnMode[],
  runs?: string
): OwnMode | undefined {
  return (
    modes.find((mode) => mode.id === settings.own_mode) ??
    modes.find(
      (mode) => mode.shield && SHIELDS[mode.shield] === settings.mode
    ) ??
    modes.find((mode) => mode.id === runs)
  )
}

/** `settings` with the Agent's own mode `id` picked, and its shield's
 * Banda word beside it. */
export function pickOwn(
  settings: Settings,
  modes: readonly OwnMode[],
  id: string
): Settings {
  const shield = modes.find((mode) => mode.id === id)?.shield
  return { ...settings, own_mode: id, ...(shield && { mode: SHIELDS[shield] }) }
}

/** A mode's name, as its menu says it. */
export function modeName(mode: Mode): string {
  return modeOf(mode).name
}

/** What the mode menus are told of the fence (ADR 0083): how it stands,
 * and what Learn more under the modes does. */
type FenceShown = {
  fence: Fence | undefined
  /** Opens Settings → General at the Fence row. */
  onLearn: () => void
  /** The Task's Project, whose trust the menu says while it has none
   * (#4008); none outside a Task. */
  project?: ProjectId
}

/** What a Project not trusted is said by, after its name (#4008): that
 * its Agents reach no GitHub holds only where the fence does (ADR 0083),
 * as elsewhere `gh` reaches the Person's token itself. */
function untrustedWords(fence: Fence | undefined): string {
  return fence?.fence === "holds"
    ? "Its Agents use only your settings here, and can't reach GitHub."
    : "Its Agents use only your settings here."
}

/**
 * This machine's Project `project` while it is not trusted (ADR 0083),
 * in the new window alone, which says it over its Tasks' composer (ADR
 * 0098, decision 16, as of 2026-12-17): its name, and whether the Person
 * put its line off on this device. None for one trusted, another
 * machine's, or none at all.
 */
function useUntrusted(
  project: ProjectId | undefined
): { name: string; putOff: boolean } | undefined {
  const machines = useMachines()
  const putOff = useNotNow()
  const summary = machines
    ?.find((machine) => machine.host === undefined)
    ?.projects.find((one) => one.id === project)
  if (!summary || summary.trusted) return undefined
  return { name: summary.name, putOff: putOff.has(summary.id) }
}

/** Opens the window's trust card for `project`, by what holds the
 * focus. */
function useAskTrust(project: ProjectId | undefined): () => void {
  const run = useRun()
  return () => project && run("projects.trust", { project, trusted: true })
}

/**
 * The line over the composer of a Task whose Project is not trusted
 * (#4008): what that means, Trust…, which opens the trust card by it, and
 * Not now, which puts it off on this device; the mode's menu says it
 * still. Quiet, as no one asks: no colour of a call.
 */
export function TrustLine({
  project,
  fence,
}: {
  project: ProjectId
  fence: Fence | undefined
}) {
  const untrusted = useUntrusted(project)
  const ask = useAskTrust(project)
  if (!untrusted || untrusted.putOff) return null
  return (
    <Docked
      label="Trust"
      {...{ [PROJECT_CARD]: project }}
      className="flex items-center gap-2 py-1.5 pr-1.5 pl-4"
    >
      <ShieldQuestionMarkIcon className="size-3.75 shrink-0 text-muted-foreground" />
      <span className="min-w-0 flex-1 text-meta text-muted-foreground">
        <span className="font-[550] text-foreground">
          {untrusted.name} isn't trusted.
        </span>{" "}
        {untrustedWords(fence)}
      </span>
      <Button variant="outline" size="xs" onClick={ask}>
        Trust…
      </Button>
      <Button
        variant="ghost"
        size="xs"
        className="text-muted-foreground"
        onClick={() => notNow(project)}
      >
        Not now
      </Button>
    </Docked>
  )
}

/** A Harness's option's choices, as a menu shows them. */
function choicesOf(option: HarnessOption): Choice[] {
  return option.choices.map((choice) => ({
    id: choice.value,
    name: choice.name,
    about: choice.description,
  }))
}

/** The name of the choice `value` is, or `value` if none is. */
function nameOf(choices: Choice[], value: string, none = value): string {
  return choices.find((choice) => choice.id === value)?.name ?? none
}

/**
 * How freely a Thread's Agent acts, as a quiet shield beside the model
 * picker, as Codex shows its permissions (ADR 0031): the mode's icon
 * alone, however wide the Thread is, its name in the tooltip (#5762), and
 * a menu of the modes. The Harness's options the picker does not set are in
 * it too, and Plan, Banda's on every Agent, which Shift+Tab, `/plan` and
 * `/default` switch too (ADR 0200, decision 7).
 */
export function ModeMenu({
  settings,
  offer: { options, modes, own: runs, plans },
  disabled,
  onChange,
  fence,
  named,
}: {
  settings: Settings
  /** The Harness's options the model picker leaves out, its own modes,
   * which an older engine does not send (ADR 0200), and whether it plans. */
  offer: {
    options: HarnessOption[]
    modes?: readonly OwnMode[]
    own?: string
    plans?: boolean
  }
  disabled: boolean
  /** Its word shows beside its icon, where it is outside a Thread, and
   * Plan is what a new Task starts with. */
  named?: boolean
  onChange: (settings: Settings) => void
  fence: FenceShown
}) {
  // The Agent's own modes where its engine sends them and one is in
  // force, else Banda's, so the button and the menu say the same.
  const ownNow = modes && ownOf(settings, modes, runs)
  const own = ownNow ? modes : undefined
  const mode = ownNow
    ? { name: ownNow.name, short: undefined, icon: ownIcon(ownNow) }
    : modeOf(settings.mode)
  const planKey = useKeyLabel()("agents.composer.plan")
  const untrusted = useUntrusted(fence.project)
  // Once its line is put off, a dot on the mode says it (#4008).
  const dot = untrusted?.putOff === true
  // Trust… opens the card once the menu has gone and the focus is back
  // on the mode, which it then stands by.
  const ask = useAskTrust(fence.project)
  const asked = useRef(false)
  // In the ⋯ of a narrow foot, a mode picked closes the ⋯ too, and a
  // box ticked keeps it, as it keeps the menu (#4538).
  const fold = useContext(Folded)
  const align = useFoldAlign(fold)
  const label = `Mode: ${mode.name}${dot ? `, ${untrusted.name} isn't trusted` : ""}`
  return (
    <DropdownMenu
      onOpenChangeComplete={(open) => {
        if (open || !asked.current) return
        asked.current = false
        ask()
      }}
    >
      <DropdownMenuTrigger
        disabled={disabled}
        aria-label={label}
        render={
          fold ? (
            <FoldRow icon={<mode.icon />} name="Mode" />
          ) : (
            <Button
              variant="ghost"
              size={named ? "sm" : "icon-sm"}
              className={cn(
                named ? FOOTER_CONTROL : FOOTER_ICON,
                // Under the box, access stands after the model.
                "relative in-data-[slot=composer-under]:order-1",
                // As far from the account's sign as that is from the
                // model's name (#5762).
                !named && "mr-px"
              )}
              title={named ? mode.name : label}
              // The trust card stands by the mode; in the ⋯, by the line.
              {...(untrusted && { [PROJECT_CARD]: fence.project })}
            />
          )
        }
      >
        {fold ? (
          mode.name
        ) : named ? (
          <>
            <mode.icon />
            {mode.short ?? mode.name}
          </>
        ) : (
          // Alone, it is drawn at 16, as the + is.
          <mode.icon className="size-4" />
        )}
        {dot && (
          <span
            aria-hidden
            data-untrusted
            className="absolute right-0.5 bottom-0.5 size-1.75 rounded-full bg-muted-foreground ring-[1.5px] ring-background"
          />
        )}
      </DropdownMenuTrigger>
      <DropdownMenuContent
        side={foldSide(fold)}
        align={align}
        className="w-auto min-w-64"
      >
        {untrusted && (
          <Untrusted
            name={untrusted.name}
            words={untrustedWords(fence.fence)}
            onTrust={() => {
              asked.current = true
              fold?.()
            }}
          />
        )}
        <ModeItems
          settings={settings}
          own={own}
          runs={runs}
          onChange={(next) => {
            onChange(next)
            fold?.()
          }}
          fence={fence}
        />
        {(options.length > 0 || plans) && <DropdownMenuSeparator />}
        {plans && (
          <DropdownMenuCheckboxItem
            inset
            checked={settings.plan}
            onCheckedChange={(plan) => onChange({ ...settings, plan })}
          >
            {named ? "Starts in Plan" : "Plan"}
            {!named && planKey && (
              <DropdownMenuShortcut>{planKey}</DropdownMenuShortcut>
            )}
          </DropdownMenuCheckboxItem>
        )}
        {options.map((option) =>
          option.choices.length > 0 ? (
            <Submenu
              key={option.id}
              what={option.name}
              value={String(chosen(settings, option))}
              choices={choicesOf(option)}
              onChange={(next) => onChange(choose(settings, option.id, next))}
            />
          ) : (
            <DropdownMenuCheckboxItem
              key={option.id}
              inset
              checked={chosen(settings, option) === true}
              onCheckedChange={(on) =>
                onChange(choose(settings, option.id, on))
              }
            >
              {option.name}
            </DropdownMenuCheckboxItem>
          )
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

/** What the mode's menu says first of a Project not trusted (#4008): what
 * that means, and Trust…, which opens the trust card by the mode. */
function Untrusted({
  name,
  words,
  onTrust,
}: {
  name: string
  words: string
  onTrust: () => void
}) {
  return (
    <>
      <DropdownMenuGroup>
        <div
          data-untrusted-said
          className="flex w-0 min-w-full gap-2 px-2 pt-2 pb-1.5 text-meta text-muted-foreground"
        >
          <ShieldQuestionMarkIcon className="mt-px size-3.5 shrink-0" />
          <span>
            <span className="font-medium text-foreground">
              {name} isn't trusted
            </span>
            <br />
            {words}
          </span>
        </div>
        <DropdownMenuItem onClick={onTrust}>
          <ShieldCheckIcon />
          Trust {name}…
        </DropdownMenuItem>
      </DropdownMenuGroup>
      <DropdownMenuSeparator />
    </>
  )
}

/** One option in {@link ModeMenu}: its name, what is chosen, and the
 * choices beside. */
function Submenu({
  what,
  value,
  choices,
  onChange,
}: {
  what: string
  value: string
  choices: Choice[]
  onChange: (id: string) => void
}) {
  const now = nameOf(choices, value)
  return (
    <DropdownMenuSub>
      {/* In line with the words of the rows that have an icon. */}
      <DropdownMenuSubTrigger inset aria-label={`${what}: ${now}`}>
        <span className="flex-1">{what}</span>
        <span className="pl-4 text-muted-foreground">{now}</span>
      </DropdownMenuSubTrigger>
      <DropdownMenuSubContent className="min-w-48">
        <ChoiceItems value={value} choices={choices} onChange={onChange} />
      </DropdownMenuSubContent>
    </DropdownMenuSub>
  )
}

/** Choices of their own in a menu, under their label, as another
 * machine's Projects. */
export type ChoiceGroup = {
  key: string
  label: React.ReactNode
  choices: Choice[]
}

/** A word of a new Thread's phrase that picks (ADR 0114, decision 1): the
 * phrase's size, in the foreground, its fill on hover and while open. */
export const PHRASE_WORD =
  "h-8 gap-2 rounded-control px-2 text-ui font-medium text-foreground hover:bg-raised aria-expanded:bg-raised dark:hover:bg-raised [&_svg:not([class*='size-'])]:size-4.5"

/** One of a few choices, as a menu that opens above the message box. */
export function Pick({
  what,
  icon,
  value,
  none,
  choices,
  groups = [],
  after,
  disabled,
  onChange,
  more,
  phrase,
}: {
  what: string
  icon?: React.ReactNode
  value: string
  /** What it says while `value` is none of the choices. */
  none?: string
  choices: Choice[]
  /** More choices after `choices`, each group under its label. */
  groups?: readonly ChoiceGroup[]
  /** What follows the name on the button, and its words in the button's
   * name, as the other machine a Project is on. */
  after?: { mark: React.ReactNode; words: string }
  disabled: boolean
  onChange: (id: string) => void
  /** One more row after the choices, which does rather than picks. */
  more?: { title: string; icon: React.ReactNode; run: () => void }
  /** It is a word of a new Thread's phrase (ADR 0114, decision 1): as
   * large as the phrase, and its menu opens below. */
  phrase?: boolean
}) {
  const now = nameOf(
    [...choices, ...groups.flatMap((group) => group.choices)],
    value,
    none
  )
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        disabled={disabled}
        render={
          <Button
            type="button"
            variant="ghost"
            size={phrase ? "default" : "xs"}
            className={phrase ? PHRASE_WORD : "font-normal"}
            aria-label={`${what}: ${now}${after ? ` ${after.words}` : ""}`}
          />
        }
      >
        {icon}
        {now}
        {after?.mark}
        <ChevronDownIcon data-icon="inline-end" />
      </DropdownMenuTrigger>
      <DropdownMenuContent
        side={phrase ? "bottom" : "top"}
        className="w-auto min-w-48"
      >
        {/* Beside groups, the first choices go with no heading, as this
            machine's Projects have no label beside another's: one would
            read as theirs. They keep the name for those who hear it. */}
        <DropdownMenuGroup aria-label={groups.length > 0 ? what : undefined}>
          {groups.length === 0 && <DropdownMenuLabel>{what}</DropdownMenuLabel>}
          <ChoiceItems value={value} choices={choices} onChange={onChange} />
        </DropdownMenuGroup>
        {groups.map((group) => (
          <DropdownMenuGroup key={group.key}>
            <DropdownMenuLabel className="flex items-center gap-1.5 font-normal">
              {group.label}
            </DropdownMenuLabel>
            <ChoiceItems
              value={value}
              choices={group.choices}
              onChange={onChange}
            />
          </DropdownMenuGroup>
        ))}
        {more && (
          <>
            <DropdownMenuSeparator />
            <DropdownMenuItem onClick={more.run}>
              {more.icon}
              {more.title}
            </DropdownMenuItem>
          </>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

/**
 * The modes, as a menu's group, the one in `settings` checked; Full
 * access says what it means with the fence as it stands. Where the fence
 * does not hold whole, one item under them says why, and leads to the
 * Fence row in Settings → General (ADR 0083).
 */
function ModeItems({
  settings,
  own,
  runs,
  onChange,
  fence: { fence, onLearn },
}: {
  settings: Settings
  /** The Agent's own modes, drawn instead of Banda's (ADR 0200). */
  own: readonly OwnMode[] | undefined
  /** The one the Agent runs now, as its engine says. */
  runs?: string
  onChange: (settings: Settings) => void
  fence: FenceShown
}) {
  // Full access says what it means with the fence as it stands: Banda's
  // on its row, the Agent's own once under them, its own line kept.
  const choices = own
    ? own.map(ownChoice)
    : MODES.map((mode) =>
        mode.id === "full_access"
          ? { ...mode, about: fullAccessAbout(fence) }
          : mode
      )
  const full = own?.find((mode) => mode.shield === "full")
  const reason = reasonOf(fence)
  const note = [full && fullAccessIs(full.name, fence), reason]
    .filter(Boolean)
    .join(" ")
  const Icon = warns(fence) ? CircleAlertIcon : InfoIcon
  return (
    <>
      <DropdownMenuGroup>
        <DropdownMenuLabel>How freely it acts</DropdownMenuLabel>
        <ChoiceItems
          value={own ? (ownOf(settings, own, runs)?.id ?? "") : settings.mode}
          choices={choices}
          onChange={(id) =>
            onChange(
              own
                ? pickOwn(settings, own, id)
                : { ...settings, mode: id as Mode }
            )
          }
        />
      </DropdownMenuGroup>
      {note && (
        <>
          <DropdownMenuSeparator />
          {/* Wraps within the menu's width, never widening it. */}
          <DropdownMenuItem
            className="w-0 min-w-full items-start py-1.5 text-meta text-muted-foreground"
            title="Settings → General → Fence"
            onClick={onLearn}
          >
            <Icon className="mt-px size-3.5" />
            <span>
              {note}{" "}
              <span className="whitespace-nowrap text-foreground">
                Learn more
              </span>
            </span>
          </DropdownMenuItem>
        </>
      )}
    </>
  )
}
