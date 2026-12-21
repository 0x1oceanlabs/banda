/**
 * One of Lucide's icons by its name, as a Project's sign and a machine keep
 * it (#4878). Each is read from a file of its own the first time it is
 * drawn, and kept: a row drawn again has it at once, where Lucide's own
 * `DynamicIcon` draws nothing first, each time.
 */
import {
  Icon,
  type IconNode,
  type LucideIcon,
  type LucideProps,
} from "lucide-react"
import { dynamicIconImports, type IconName } from "lucide-react/dynamic"
import { useEffect, useState } from "react"

const read = new Map<IconName, IconNode>()

/** Reads the drawing of icon `name`, once. */
async function drawingOf(name: IconName): Promise<void> {
  if (!read.has(name))
    read.set(name, (await dynamicIconImports[name]()).__iconData.node)
}

/** Whether `name` is an icon of Lucide's this window has, by its name now
 * or one it had. */
export const isLucide = (name: string): name is IconName =>
  Object.hasOwn(dynamicIconImports, name)

/** The icon `name`: its own room while it is read, and `fallback` where it
 * cannot be, as with no way to where the page came from. */
export function LucideNamed({
  name,
  size,
  fallback: Fallback,
  ...props
}: { name: IconName; size: number; fallback?: LucideIcon } & Omit<
  LucideProps,
  "name" | "size"
>) {
  const [failed, setFailed] = useState<IconName>()
  const [, drawAgain] = useState(0)
  const drawing = read.get(name)
  useEffect(() => {
    if (drawing) return
    let here = true
    drawingOf(name).then(
      () => here && drawAgain((n) => n + 1),
      (error: unknown) => {
        console.error(error)
        if (here) setFailed(name)
      }
    )
    return () => {
      here = false
    }
  }, [name, drawing])
  if (drawing) return <Icon iconNode={drawing} size={size} {...props} />
  if (Fallback && failed === name) return <Fallback size={size} {...props} />
  return (
    <span
      aria-hidden
      className={props.className}
      style={{ width: size, height: size }}
    />
  )
}
