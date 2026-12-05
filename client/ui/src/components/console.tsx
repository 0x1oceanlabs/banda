import { cn } from "../lib/utils"
import { CopyButton } from "./copy-button"

/** What a command printed: its text in a small block that scrolls, and a
 * footer for how it ended. */
function Console({ className, ...props }: React.ComponentProps<"figure">) {
  return (
    <figure
      data-slot="console"
      className={cn(
        "group/console relative flex min-w-0 flex-col overflow-hidden rounded-control border bg-block text-code",
        className
      )}
      {...props}
    />
  )
}

function ConsoleText({ className, ...props }: React.ComponentProps<"pre">) {
  return (
    <pre
      data-slot="console-text"
      className={cn(
        "max-h-80 overflow-auto px-3 py-2 font-mono break-all whitespace-pre-wrap",
        className
      )}
      {...props}
    />
  )
}

function ConsoleFooter({
  className,
  ...props
}: React.ComponentProps<"figcaption">) {
  return (
    <figcaption
      data-slot="console-footer"
      className={cn(
        "flex flex-wrap gap-x-2 border-t px-3 py-1 font-sans text-meta text-muted-foreground",
        className
      )}
      {...props}
    />
  )
}

/** Copy in a console's top right corner, over its text: hidden until the
 * console is hovered or the button has the focus, and shown always where
 * the pointer is coarse. */
function ConsoleCopy({
  text,
  label = "Copy output",
}: {
  text: string | (() => string)
  label?: string
}) {
  return (
    <CopyButton
      text={text}
      label={label}
      className="absolute top-1 right-1.5 bg-block text-muted-foreground opacity-0 group-hover/console:opacity-100 hover:bg-raised focus-visible:opacity-100 dark:hover:bg-raised pointer-coarse:opacity-100"
    />
  )
}

export { Console, ConsoleCopy, ConsoleFooter, ConsoleText }
