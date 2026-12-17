import { code } from "@streamdown/code"
import { createMathPlugin } from "@streamdown/math"
import { mermaid } from "@streamdown/mermaid"
import { cn } from "../lib/utils"
import { useId, useMemo } from "react"

import {
  Streamdown,
  defaultRehypePlugins,
  defaultRemarkPlugins,
  type StreamdownProps,
} from "streamdown"
import { useDiagramLook } from "../lib/diagram-look"
import { lineBreaks } from "../lib/markdown-breaks"
import { plainDollars } from "../lib/markdown-dollars"
import {
  fileUrls,
  proseFiles,
  TEXT_PATH,
  TEXT_REF,
} from "../lib/markdown-paths"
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

// The sanitizer keeps a link's and an image's schemes to the web's; it
// is all rehype-harden did, as Streamdown lets every prefix and scheme
// through, but harden also blocked a path to a local file (ADR 0063).
const rehypePlugins = [
  defaultRehypePlugins.raw,
  defaultRehypePlugins.sanitize,
  proseFiles,
]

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
  return (
    <Written value={!streaming}>
      <Streamdown
        data-slot="markdown"
        // Streamdown's memo compares its `data-` props, not `mermaid`: a
        // new look draws the reply's diagrams again.
        data-look={look}
        className={cn(
          "min-w-0 space-y-3 text-prose wrap-break-word *:first:mt-0 *:last:mb-0",
          className
        )}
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
    </Written>
  )
}

export { Markdown }
