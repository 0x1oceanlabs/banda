/**
 * The Settings files section's Body: every file Banda reads its settings
 * from, and whether it reads.
 */
import { aboutOf, SCHEMAS } from "@banda/contract/settings"
import { Rows } from "@banda/ui/components/setting-row"
import { cn } from "@banda/ui/lib/utils"
import { problemWords } from "../bar/problems/Problems"
import { OpenFile } from "./OpenFile"
import { useWrong } from "./wrong"

export function SettingsFiles() {
  const wrong = useWrong()
  return (
    <Rows>
      {Object.keys(SCHEMAS).map((file) => {
        const first = wrong.get(file)?.[0]
        return (
          <div key={file} className="flex items-center gap-3 px-4 py-3">
            <span
              className={cn(
                "size-1.5 rounded-full",
                first ? "bg-destructive" : "bg-primary"
              )}
            />
            <div className="flex-1">
              <div className="font-mono text-ui">{file}</div>
              <div className="text-meta text-muted-foreground">
                {first ? problemWords(first) : aboutOf(file)}
              </div>
            </div>
            <OpenFile file={file} words="Open" />
          </div>
        )
      })}
    </Rows>
  )
}
