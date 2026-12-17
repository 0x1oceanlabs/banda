/** A turn's changes, as a card with Review (ADR 0058, decision 7). */
import { ChangedFiles } from "./parts/ChangedFiles"
import { useThreadAround } from "../thread/context"
import type { LineProps } from "./types"

export function ChangesLine({ line, facts }: LineProps<"changes">) {
  const { acts } = useThreadAround()
  return (
    <ChangedFiles
      files={line.files}
      folder={facts.folder}
      onOpen={acts.openFile}
      onChanges={(path) => acts.openDiff(line.turn.id, path)}
    />
  )
}
