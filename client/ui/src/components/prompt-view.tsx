import { Fragment, type ReactNode, useMemo } from "react"
import type { JSONContent } from "@tiptap/core"
import { type ChipKind, docOf, KINDS, type Known } from "../lib/prompt"
import { cn } from "../lib/utils"
import {
  bulletOf,
  CHECKBOX,
  DONE,
  HEADING,
  ITEM,
  ITEM_TEXT,
  MARKER,
  QUOTE,
  RULE,
  RULE_LINE,
  widthOf,
} from "./prompt-blocks"
import { CHIP, CHIP_ICON } from "./prompt-chip"
import { CODE_BLOCK, CODE_LINES } from "./prompt-code"
import { CODE } from "./prompt-marks"

/** The icon of a chip of the host's own, or nothing for the composer's. */
export type DrawChip = (kind: ChipKind, value: string) => ReactNode

/**
 * A prompt as the composer showed it, to read and not to edit, as the
 * Person's message once sent (ADR 0015, decision 3): `docOf` reads the
 * text, as the editor does, and each block and style is drawn with the
 * editor's own looks. `known` says which chips are chips, and a skill or
 * a sub-agent it does not know stays its words; `chip` draws one of the
 * host's own, as a sub-agent's as it stands now. Copy takes its words as
 * they show, a chip's short name: the message's Copy takes its text.
 */
export function PromptView({
  text,
  known,
  chip,
  className,
}: {
  text: string
  known?: Known
  chip?: DrawChip
  className?: string
}) {
  const blocks = useMemo(() => docOf(text, known).content ?? [], [text, known])
  return (
    <div
      data-slot="prompt-view"
      className={cn("min-w-0 whitespace-pre-wrap", className)}
    >
      {blocks.map((block, at) => (
        <Block key={at} block={block} chip={chip} />
      ))}
    </div>
  )
}

function Block({ block, chip }: { block: JSONContent; chip?: DrawChip }) {
  const attrs = block.attrs ?? {}
  // An empty line keeps its height, as the editor's does.
  const words = block.content ? (
    <Inline content={block.content} chip={chip} />
  ) : (
    <br />
  )
  switch (block.type) {
    case "heading": {
      const level = Number(attrs.level)
      const Tag = `h${Math.min(level, 6)}` as "h1"
      return <Tag className={HEADING[Math.min(level, 3) - 1]}>{words}</Tag>
    }
    case "quote":
      return <blockquote className={QUOTE}>{words}</blockquote>
    case "rule":
      return (
        <div className={RULE}>
          <hr className={RULE_LINE} />
        </div>
      )
    case "item": {
      const check = attrs.check as string | null
      const done = check !== null && check !== " "
      return (
        <div
          className={ITEM}
          style={{ paddingInlineStart: `${widthOf(String(attrs.indent))}ch` }}
        >
          <span className={MARKER}>
            {check === null ? (
              bulletOf(String(attrs.marker))
            ) : (
              <input
                type="checkbox"
                checked={done}
                readOnly
                tabIndex={-1}
                aria-label={done ? "Done" : "To do"}
                className={cn("pointer-events-none", CHECKBOX)}
              />
            )}
          </span>
          <div className={cn(ITEM_TEXT, done && DONE)}>{words}</div>
        </div>
      )
    }
    case "codeBlock":
      return (
        <div className={CODE_BLOCK}>
          <pre className={CODE_LINES}>
            <code>{block.content?.[0]?.text}</code>
          </pre>
        </div>
      )
    default:
      return <p>{words}</p>
  }
}

function Inline({
  content,
  chip,
}: {
  content: JSONContent[]
  chip?: DrawChip
}) {
  return content.map((piece, at) => {
    let drawn: ReactNode =
      piece.type === "chip" ? (
        <Chip
          kind={piece.attrs!.kind as ChipKind}
          value={String(piece.attrs!.value)}
          chip={chip}
        />
      ) : (
        piece.text
      )
    // The innermost style first, so the one written outside wraps it.
    drawn = (piece.marks ?? []).reduceRight<ReactNode>(
      (inner, mark) => styled(mark.type, inner),
      drawn
    )
    return <Fragment key={at}>{drawn}</Fragment>
  })
}

function styled(mark: string, drawn: ReactNode): ReactNode {
  switch (mark) {
    case "bold":
      return <strong>{drawn}</strong>
    case "italic":
      return <em>{drawn}</em>
    case "strike":
      return <s>{drawn}</s>
    case "code":
      return <code className={CODE}>{drawn}</code>
    default:
      return drawn
  }
}

/** A chip as the editor draws it, its icon and its short name, the whole
 * of it on hover; or the host's own. */
function Chip({
  kind,
  value,
  chip,
}: {
  kind: ChipKind
  value: string
  chip?: DrawChip
}) {
  const look = KINDS[kind] ?? KINDS.file
  return (
    <span data-chip={kind} title={value} className={CHIP}>
      {chip?.(kind, value) || <Icon look={look} />}
      {look.label(value)}
    </span>
  )
}

/** A chip's icon, as the editor's (`prompt-chip`'s `icon`). */
function Icon({ look }: { look: (typeof KINDS)[ChipKind] }) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      className={CHIP_ICON}
    >
      {look.icon.map((d) => (
        <path
          key={d}
          d={d}
          fill={"filled" in look ? "currentColor" : undefined}
        />
      ))}
    </svg>
  )
}
