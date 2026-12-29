/**
 * The foot of every Question's card (#5716), a form's, a permission's, a
 * Crew's start and a move of accounts: the answer that says no at the
 * left with Esc, the others plain, the ones the Harness keeps for next
 * time under More, and the main one last with ⏎.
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
import { plain } from "./asking"

export function Foot({
  decline,
  others = [],
  kept = [],
  main,
  numberOf,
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
    /** The keys that give it beside Enter, "1". */
    key?: string
    /** Nothing to send yet. */
    off?: boolean
    onClick: () => void
  }
  /** The key of an answer, where 1–9 pick the answers themselves. */
  numberOf?: (choice: Choice) => string
  /** Skip stays clickable while Esc belongs to the running turn. */
  escStops?: boolean
  answering: boolean
  onAnswer: (choice: Choice) => void
  /** What goes back, before the answers. */
  children?: React.ReactNode
}) {
  const keyOf = useKeyOf()
  return (
    <div className="flex flex-wrap items-center gap-2">
      {decline && (
        <FootButton
          className="-ml-3"
          aria-keyshortcuts={escStops ? undefined : keyOf("Escape")}
          disabled={answering}
          onClick={() => onAnswer(decline)}
        >
          <Name>{plain(decline.name)}</Name>
          {!escStops && <KeyHint>Esc</KeyHint>}
        </FootButton>
      )}
      <span className="flex-1" />
      {children}
      {others.map((choice) => (
        <FootButton
          key={choice.id}
          aria-keyshortcuts={numberOf && keyOf(numberOf(choice))}
          disabled={answering}
          onClick={() => onAnswer(choice)}
        >
          <Name>{plain(choice.name)}</Name>
          {numberOf && <KeyHint>{numberOf(choice)}</KeyHint>}
        </FootButton>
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
          <DropdownMenuContent align="end">
            {kept.map((choice) => (
              <DropdownMenuItem
                key={choice.id}
                onClick={() => onAnswer(choice)}
              >
                {plain(choice.name)}
                {numberOf && (
                  <DropdownMenuShortcut className="pointer-coarse:hidden">
                    {numberOf(choice)}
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
          className={cn(CUTS, "font-normal")}
          aria-keyshortcuts={keyOf(main.key ? `${main.key} Enter` : "Enter")}
          disabled={answering || main.off}
          onClick={main.onClick}
        >
          <Name>{main.name}</Name>
          <EnterHint />
        </Button>
      )}
    </div>
  )
}

/** An answer longer than its card is cut at its end, before its key. */
const CUTS = "max-w-full min-w-0 shrink"
const Name = ({ children }: { children: string }) => (
  <span className="truncate">{children}</span>
)

/** A plain answer of the foot: 32 high, quiet, no edge. */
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
export function useKeyOf(): (keys: string) => string | undefined {
  const reach = useContext(KeysReach)
  return (keys) => (reach ? keys : undefined)
}

/** The hint of Enter on a card's main button: its sign, as the mock
 * draws it (#5716). */
export function EnterHint() {
  return (
    <KeyHint>
      <CornerDownLeftIcon data-enter="" className="size-3.5" />
    </KeyHint>
  )
}

/** The key that gives an answer, on its button, as a quiet cap in the
 * button's own colour. Its button says it by {@link useKeyOf}. Where
 * the key would answer another Question it keeps its room and is not
 * seen, so no button moves as the keys go from one to the other. */
export function KeyHint({ children }: { children: React.ReactNode }) {
  const reach = useContext(KeysReach)
  return (
    <Kbd
      aria-hidden
      className={cn(
        // A hint of a key to press: none where a finger is the only
        // pointer, as on a phone, which has none (#4513).
        "h-4 min-w-0 border-0 bg-transparent px-0 text-meta font-normal text-current opacity-85 pointer-coarse:hidden",
        !reach && "invisible"
      )}
    >
      {children}
    </Kbd>
  )
}
