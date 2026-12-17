import type { ReactNode } from "react"
import { Button } from "@banda/ui/components/button"
import { FolderXIcon } from "lucide-react"
import { Card } from "./Facts"

/** A folder not there, or that cannot be read: why, where the engine said
 * so, and the ways out of it, Home after those given. */
export function Unread({
  gone,
  note,
  home,
  onGo,
  children,
}: {
  gone: boolean
  note?: string
  home: string | null
  onGo: (dir: string) => void
  children?: ReactNode
}) {
  return (
    <Card
      icon={<FolderXIcon />}
      title={gone ? "This folder is not there" : "This folder cannot be read"}
      note={note}
    >
      <div className="flex gap-2">
        {children}
        {home && (
          <Button size="sm" variant="outline" onClick={() => onGo(home)}>
            Home
          </Button>
        )}
      </div>
    </Card>
  )
}
