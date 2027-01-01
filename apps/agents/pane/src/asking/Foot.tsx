/**
 * The foot of every Question's card (#5716), a form's, a permission's, a
 * Crew's start and a move of accounts: the answer that says no at the
 * left with Esc, the ones the Harness keeps for next time under More, and
 * the main one last with ⏎, each with its key on a cap.
 */
import { createContext, useContext } from "react"
import type { Choice } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuShortcut,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import { Kbd } from "@banda/ui/components/kbd"
import { cn } from "@banda/ui/lib/utils"
import { ChevronDownIcon, CornerDownLeftIcon } from "lucide-react"
import { choiceAt, numberOf, plain } from "./asking"

export function Foot({
  decline,
  others = [],
  kept = [],
  main,
  numbered,
  marked,
  escStops,
  answering,
  onAnswer,
  children,
}: {
  decline?: Choice
  others?: Choice[]
  kept?: Choice[]
  main?: {
    name: string
    /** The answer it gives, where a number may mark it. */
    choice?: Choice
    /** The keys that give it beside Enter, "1". */
    key?: string
    /** Nothing to send yet. */
    off?: boolean
    onClick: () => void
  }
  /** The answers 1–9 pick, in their order, where those keys pick answers. */
  numbered?: Choice[]
  /** The answer a number in the message box marks: Enter gives it in the
   * main one's place, and has the ring a button with the focus has. */
  marked?: Choice
  /** Skip stays clickable while Esc belongs to the running turn. */
  escStops?: boolean
  answering: boolean
  onAnswer: (choice: Choice) => void
  /** What goes back, before the answers. */
  children?: React.ReactNode
}) {
  const keyOf = useKeyOf()
  const onMain = marked !== undefined && marked === main?.choice
  // Marked, one is seen before it is given: More holds it unseen.
  const seen = marked && kept.includes(marked) ? [...others, marked] : others
  return (
    <div className="flex flex-wrap items-center gap-2">
      {decline && (
        <AnswerButton
          choice={decline}
          keys={escStops ? undefined : "Escape"}
          hint="Esc"
          marked={marked === decline}
          disabled={answering}
          onAnswer={onAnswer}
        />
      )}
      <span className="flex-1" />
      {children}
      {seen.map((choice) => (
        <AnswerButton
          key={choice.id}
          choice={choice}
          keys={numbered && numberOf(numbered, choice)}
          marked={marked === choice}
          disabled={answering}
          onAnswer={onAnswer}
        />
      ))}
      {kept.length > 0 && (
        <DropdownMenu>
          <DropdownMenuTrigger
            disabled={answering}
            render={
              <FootButton>
                More
                <ChevronDownIcon data-icon="inline-end" />
              </FootButton>
            }
          />
          <DropdownMenuContent
            align="end"
            // Its keys pick here too: the menu takes them for a search.
            onKeyDownCapture={(event) => {
              if (event.altKey || event.ctrlKey || event.metaKey) return
              const choice = numbered && choiceAt(numbered, event.key)
              if (!choice || !kept.includes(choice)) return
              event.preventDefault()
              event.stopPropagation()
              if (!answering && !event.repeat) onAnswer(choice)
            }}
          >
            {kept.map((choice) => (
              <DropdownMenuItem
                key={choice.id}
                onClick={() => onAnswer(choice)}
              >
                {plain(choice.name)}
                {numbered && (
                  <DropdownMenuShortcut className="pointer-coarse:hidden">
                    {numberOf(numbered, choice)}
                  </DropdownMenuShortcut>
                )}
              </DropdownMenuItem>
            ))}
          </DropdownMenuContent>
        </DropdownMenu>
      )}
      {main && (
        <Button
          type="button"
          className={cn(CUTS, CAPPED, onMain && MARKED)}
          aria-keyshortcuts={keyOf(main.key ? `${main.key} Enter` : "Enter")}
          disabled={answering || main.off}
          onClick={main.onClick}
        >
          <Name>{main.name}</Name>
          <EnterHint off={marked !== undefined && !onMain} />
        </Button>
      )}
    </div>
  )
}

/** An answer beside the main one, with its key on a cap if it has one. */
function AnswerButton({
  choice,
  keys,
  hint = keys,
  marked,
  disabled,
  onAnswer,
}: {
  choice: Choice
  keys?: string
  hint?: string
  /** Enter gives it now. */
  marked?: boolean
  disabled: boolean
  onAnswer: (choice: Choice) => void
}) {
  const keyOf = useKeyOf()
  return (
    <Button
      type="button"
      variant="outline"
      className={cn(CUTS, EDGED, keys && CAPPED, marked && MARKED)}
      aria-keyshortcuts={keys && keyOf(keys)}
      disabled={disabled}
      onClick={() => onAnswer(choice)}
    >
      <Name>{plain(choice.name)}</Name>
      {marked ? <EnterHint /> : keys && <KeyHint>{hint}</KeyHint>}
    </Button>
  )
}

/** An answer longer than its card is cut at its end, before its key. */
const CUTS = "max-w-full min-w-0 shrink"
/** An edge on the card's own fill. */
export const EDGED =
  "border-foreground/12 bg-transparent hover:bg-foreground/5 dark:border-foreground/12 dark:bg-transparent dark:hover:bg-foreground/5"
/** Its key's cap stands as far from its end as from its top. */
const CAPPED = "pr-1.5 pointer-coarse:pr-3"
/** What Enter gives now, as the button with the focus is ringed. */
const MARKED = "ring-3 ring-ring/50"
const Name = ({ children }: { children: string }) => (
  <span className="truncate">{children}</span>
)

/** What the foot has beside answers, More and Previous: quiet, no edge. */
export function FootButton({
  className,
  ...props
}: React.ComponentProps<typeof Button>) {
  return (
    <Button
      type="button"
      variant="ghost"
      className={cn(CUTS, "font-normal text-muted-foreground", className)}
      {...props}
    />
  )
}

/** Whether the keys answer the Question these buttons are in: of several
 * in the chat one alone has them (ADR 0199). */
export const KeysReach = createContext(true)

/** What a button says of its key, for `aria-keyshortcuts`: nothing where
 * the keys answer another Question. */
function useKeyOf(): (keys: string) => string | undefined {
  const reach = useContext(KeysReach)
  return (keys) => (reach ? keys : undefined)
}

/** The hint of Enter on the button it presses; `off`, it keeps its room. */
function EnterHint({ off }: { off?: boolean }) {
  return (
    <KeyHint off={off}>
      <CornerDownLeftIcon data-enter="" className="size-3" />
    </KeyHint>
  )
}

/** The key that gives an answer, on its button, as a cap in the
 * button's own colour. Its button says it by {@link useKeyOf}. Where
 * the key would answer another Question it keeps its room and is not
 * seen, so no button moves as the keys go from one to the other. */
function KeyHint({
  off,
  children,
}: {
  off?: boolean
  children: React.ReactNode
}) {
  const reach = useContext(KeysReach)
  return (
    <Kbd
      aria-hidden
      className={cn(
        // A hint of a key to press: none where a finger is the only
        // pointer, as on a phone, which has none (#4513).
        "border-current/30 bg-transparent font-normal text-current opacity-70 pointer-coarse:hidden",
        (!reach || off) && "invisible"
      )}
    >
      {children}
    </Kbd>
  )
}
