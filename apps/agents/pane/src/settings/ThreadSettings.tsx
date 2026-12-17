import type { Fence } from "@banda/contract"
import type { HarnessOption, Mode, Settings } from "@banda/contract/agents"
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
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import {
  ChevronDownIcon,
  CircleAlertIcon,
  InfoIcon,
  ShieldAlertIcon,
  ShieldCheckIcon,
  ShieldEllipsisIcon,
  ShieldIcon,
  type LucideIcon,
} from "lucide-react"
import { cn } from "@banda/ui/lib/utils"
import { FOOTER_CONTROL } from "../composer/footer"
import { choose, chosen } from "../thread/state"
import { fullAccessAbout, reasonOf, warns } from "./fence"

/** The modes in the order of how freely the Agent acts (ADR 0003,
 * decision 9); `short`, the word the composer's footer shows for a name
 * too long for it. What Full access means follows the fence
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
 * quiet line; none for Full access, which never asks. */
export function modeAsks(settings: Settings): string | undefined {
  return modeOf(settings.mode).asks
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
 * picker, as Codex shows its permissions (ADR 0031): the mode's icon, its
 * word too once the Thread is wide enough (ADR 0058), and a menu of the
 * modes. The Harness's options the picker does not set are in it too.
 * Plan is not: `/plan`, `/default` and Shift+Tab switch it.
 */
export function ModeMenu({
  settings,
  options,
  disabled,
  onChange,
  fence,
  named,
  plans,
}: {
  settings: Settings
  /** The Harness's options the model picker leaves out. */
  options: HarnessOption[]
  disabled: boolean
  /** Its word shows however wide, where it is outside a Thread. */
  named?: boolean
  /** Plan is in it too, where `/plan` is not at hand: what a new Task
   * starts with. */
  plans?: boolean
  onChange: (settings: Settings) => void
  fence: FenceShown
}) {
  const mode = modeOf(settings.mode)
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        disabled={disabled}
        render={
          <Button
            variant="ghost"
            size="sm"
            className={cn(FOOTER_CONTROL, "px-[7px] @min-[40rem]/thread:px-2")}
            aria-label={`Mode: ${mode.name}`}
            title={mode.name}
          />
        }
      >
        <mode.icon />
        <span className={cn(!named && "hidden @min-[40rem]/thread:inline")}>
          {mode.short ?? mode.name}
        </span>
      </DropdownMenuTrigger>
      <DropdownMenuContent side="top" align="end" className="w-auto min-w-64">
        <ModeItems settings={settings} onChange={onChange} fence={fence} />
        {(options.length > 0 || plans) && <DropdownMenuSeparator />}
        {plans && (
          <DropdownMenuCheckboxItem
            inset
            checked={settings.plan}
            onCheckedChange={(plan) => onChange({ ...settings, plan })}
          >
            Starts in Plan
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
  "h-8 gap-2 rounded-control px-2 text-heading font-medium text-foreground hover:bg-raised aria-expanded:bg-raised dark:hover:bg-raised [&_svg:not([class*='size-'])]:size-4.5"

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
  onChange,
  fence: { fence, onLearn },
}: {
  settings: Settings
  onChange: (settings: Settings) => void
  fence: FenceShown
}) {
  const choices = MODES.map((mode) =>
    mode.id === "full_access"
      ? { ...mode, about: fullAccessAbout(fence) }
      : mode
  )
  const reason = reasonOf(fence)
  const Icon = warns(fence) ? CircleAlertIcon : InfoIcon
  return (
    <>
      <DropdownMenuGroup>
        <DropdownMenuLabel>How freely it acts</DropdownMenuLabel>
        <ChoiceItems
          value={settings.mode}
          choices={choices}
          onChange={(mode) => onChange({ ...settings, mode: mode as Mode })}
        />
      </DropdownMenuGroup>
      {reason && (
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
              {reason}{" "}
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
