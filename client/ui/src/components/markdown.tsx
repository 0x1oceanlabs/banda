import { code } from "@streamdown/code"
import { createMathPlugin } from "@streamdown/math"
import { mermaid } from "@streamdown/mermaid"
import { cn } from "../lib/utils"
import { Component, type ReactNode, useId, useMemo } from "react"

import {
  Streamdown,
  defaultRemarkPlugins,
  type StreamdownProps,
} from "streamdown"
import { useDiagramLook } from "../lib/diagram-look"
import { lineBreaks } from "../lib/markdown-breaks"
import { plainDollars } from "../lib/markdown-dollars"
import { htmlSteps, notTooDeep, TooDeep } from "../lib/markdown-html"
import {
  fileUrls,
  proseFiles,
  TEXT_PATH,
  TEXT_REF,
} from "../lib/markdown-paths"
import type { Telling } from "../lib/told-by"
import { MarkdownBlock } from "./markdown-code"
import { MarkdownCode, MarkdownTextPath, Written } from "./markdown-file"
import { MarkdownImage } from "./markdown-media"
import { MarkdownTable } from "./markdown-table"
import { MarkdownLink, MarkdownRef } from "./markdown-link"
import { MarkdownInput } from "./markdown-task"

/** Single-dollar math matches what Agents write, where it reads as a
 * formula (`plainDollars`); KaTeX leaves code alone. */
const formulas = createMathPlugin({ singleDollarTextMath: true })
const math = {
  ...formulas,
  remarkPlugin: { plugins: [formulas.remarkPlugin, plainDollars] },
  // The last step that adds elements, so what is drawn is counted whole.
  rehypePlugin: { plugins: [formulas.rehypePlugin, notTooDeep] },
}
const plugins = { code, math, mermaid }
// A path in plain text is marked with a tag of Banda's own (ADR 0063,
// decision 2), and so is a bare reference (ADR 0154, decision 1). A
// task's box ticks where the host lets it (`MarkdownTasks`).
const components = {
  img: MarkdownImage,
  table: MarkdownTable,
  a: MarkdownLink,
  input: MarkdownInput,
  code: MarkdownBlock,
  inlineCode: MarkdownCode,
  [TEXT_PATH]: MarkdownTextPath,
  [TEXT_REF]: MarkdownRef,
} as StreamdownProps["components"]

const remarkPlugins = [...Object.values(defaultRemarkPlugins), fileUrls]
const messagePlugins = [...remarkPlugins, lineBreaks]

const rehypePlugins = [...htmlSteps, proseFiles]

/** None of Streamdown's own: a code block draws Banda's actions
 * (`markdown-code`), a table its own (`markdown-table`), a diagram its
 * own (`markdown-diagram`), which opens larger in Quick Look or a Pane,
 * not in a fullscreen of Streamdown's (ADR 0193; #3636). In the reply a
 * diagram stays still, so the thread scrolls over it (`globals.css`, the
 * diagram card). */
export const controls = { table: false, mermaid: false } as const

/** Once written, a `$$` with no end is the shell's, and closes no more. */
const AS_WRITTEN = { katex: false }

/** Links open as the host says (ADR 0051), with no dialog first; one
 * object, so Streamdown's memo keeps a reply that has not changed. */
const LINKS_AS_THEY_ARE = { enabled: false }

/** Whether a text was too deep to draw: refused so, or its parser ran out
 * of stack, by the words each browser's engine has for it; in a regular
 * expression, Chromium's are a SyntaxError's. */
const tooDeep = (error: unknown): boolean =>
  error instanceof TooDeep ||
  (error instanceof Error &&
    /maximum call stack|stack overflow|too much recursion/i.test(error.message))

type Text = { text: string; streaming: boolean }
type Tried = Text & { error?: unknown }

/**
 * `text` as written, where it cannot be drawn, as hundreds of tags, quotes
 * or lists one in another (#5185). The rest of the Pane stays, and another
 * text is drawn anew; one that only grows while it is `streaming` waits
 * for its end. It has no slot of Markdown's: copied alone, it is the
 * page's own copy, not read back into the Markdown it is already.
 */
class OrAsWritten
  extends Component<Text & { className: string; children: ReactNode }, Tried>
  implements Telling
{
  state: Tried = { text: "", streaming: false }

  static getDerivedStateFromProps({ text, streaming }: Text, was: Tried) {
    const same = text === was.text && streaming === was.streaming
    const grows =
      was.error !== undefined && streaming && text.startsWith(was.text)
    return same || grows ? null : { text, streaming, error: undefined }
  }

  static getDerivedStateFromError(error: unknown) {
    return { error }
  }

  /** A text too deep is no fault of Banda's. Any other error is one. */
  told(): string | undefined {
    return tooDeep(this.state.error)
      ? "a text nested too deep to draw shows as written"
      : undefined
  }

  render() {
    const { text, className, children } = this.props
    if (this.state.error === undefined) return children
    return (
      <div
        data-slot="as-written"
        className={cn(className, "whitespace-pre-wrap")}
      >
        {text}
      </div>
    )
  }
}

/**
 * Markdown as an Agent writes it, such as a reply or a thought (ADR 0010,
 * decision 2). While `streaming`, unfinished markdown closes as it comes
 * and Copy waits for the end. The host supplies web-link navigation
 * through MarkdownLinks (ADR 0051), and its files through MarkdownFiles
 * (ADR 0063): a path is looked at once the Markdown is written. A
 * `message`'s lines stay lines, as a Person's do.
 */
function Markdown({
  children,
  streaming = false,
  message = false,
  className,
}: {
  children: string
  streaming?: boolean
  message?: boolean
  className?: string
}) {
  const { config, look } = useDiagramLook()
  const mermaid = useMemo(() => ({ config }), [config])
  // A reply's notes have ids of their own, so two replies' never mix
  // (ADR 0063, decision 1), and show their label.
  const scope = useId()
  const notes = useMemo(
    () => ({
      clobberPrefix: `${scope}-`,
      footnoteLabel: "Notes",
      footnoteLabelProperties: {},
    }),
    [scope]
  )
  const drawn = cn(
    // 8 px between a reply's parts, as the mock's prose (#5716).
    "min-w-0 space-y-2 text-prose wrap-break-word *:first:mt-0 *:last:mb-0",
    className
  )
  return (
    <Written value={!streaming}>
      <OrAsWritten text={children} streaming={streaming} className={drawn}>
        <Streamdown
          data-slot="markdown"
          // Streamdown's memo compares its `data-` props, not `mermaid`: a
          // new look draws the reply's diagrams again.
          data-look={look}
          className={drawn}
          isAnimating={streaming}
          remend={streaming ? undefined : AS_WRITTEN}
          plugins={plugins}
          mermaid={mermaid}
          components={components}
          rehypePlugins={rehypePlugins}
          remarkRehypeOptions={notes}
          controls={controls}
          linkSafety={LINKS_AS_THEY_ARE}
          remarkPlugins={message ? messagePlugins : remarkPlugins}
        >
          {children}
        </Streamdown>
      </OrAsWritten>
    </Written>
  )
}

export { Markdown }
