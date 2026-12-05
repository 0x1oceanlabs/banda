import { Button } from "@banda/ui/components/button"
import { CopyButton } from "@banda/ui/components/copy-button"
import {
  Diff,
  DiffCounts,
  DiffGap,
  DiffHeader,
  DiffLine,
  DiffLines,
  DiffPath,
} from "@banda/ui/components/diff"
import { CopyIcon, SquareArrowOutUpRightIcon } from "lucide-react"
import type { FileChange } from "./changes"
import { gapWords, parts, patch } from "./diff"

/** One file's change: its path, then the changed lines and a few around.
 * A button copies what shows of it, as a patch. With `onOpen`, another
 * opens it in a Diff Pane of its own. */
export function FileDiff({
  path,
  old,
  lines,
  added,
  removed,
  onOpen,
}: FileChange & { onOpen?: () => void }) {
  return (
    <Diff>
      <DiffHeader title={path}>
        <DiffPath path={path} />
        {old === undefined && (
          <span className="shrink-0 font-sans text-meta text-muted-foreground">
            New file
          </span>
        )}
        <DiffCounts added={added} removed={removed} className="ml-auto" />
        {added + removed > 0 && (
          <CopyButton
            text={() => patch(path, lines)}
            label={`Copy the change to ${path}`}
            title="Copy the change"
            icon={<CopyIcon className="size-3.5" />}
            className="text-muted-foreground"
          />
        )}
        {onOpen && (
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label={`Open the change to ${path} beside the Task`}
            title="Open beside the Task"
            onClick={onOpen}
          >
            <SquareArrowOutUpRightIcon className="size-3.5" />
          </Button>
        )}
      </DiffHeader>
      <DiffLines>
        {parts(lines).map((part, at) =>
          part.kind === "gap" ? (
            <DiffGap key={at}>{gapWords(part)}</DiffGap>
          ) : (
            <DiffLine key={at} kind={part.kind}>
              {part.text}
            </DiffLine>
          )
        )}
      </DiffLines>
    </Diff>
  )
}
