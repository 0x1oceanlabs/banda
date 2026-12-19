import { Tabs as TabsPrimitive } from "@base-ui/react/tabs"
import { cn } from "../lib/utils"

/**
 * A tab, as the kit draws it (`.b-tab`; #4386, Roma's B): 28 high, the
 * control radius, the interface's size, muted at 70%; the one in front at
 * 8% of the text, in its colour. No track and no shadow: a strip of tabs
 * shows one of several views, where `Segments` sets a value. A strip
 * drawn by hand, with keys of its own, takes it as `TAB`.
 */
const TAB =
  "inline-flex h-7 shrink-0 items-center justify-center gap-1.5 rounded-control px-2 text-ui whitespace-nowrap text-muted-foreground/70 outline-none select-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50 disabled:pointer-events-none disabled:opacity-50 data-disabled:pointer-events-none data-disabled:opacity-50 aria-selected:bg-foreground/8 aria-selected:text-foreground"

/** Sections one at a time, chosen by their titles in a row. */
function Tabs({ className, ...props }: TabsPrimitive.Root.Props) {
  return (
    <TabsPrimitive.Root
      data-slot="tabs"
      className={cn("flex flex-col gap-3", className)}
      {...props}
    />
  )
}

function TabsList({ className, ...props }: TabsPrimitive.List.Props) {
  return (
    <TabsPrimitive.List
      data-slot="tabs-list"
      className={cn(
        "inline-flex w-fit max-w-full items-center gap-0.5 overflow-x-auto",
        className
      )}
      {...props}
    />
  )
}

function TabsTrigger({ className, ...props }: TabsPrimitive.Tab.Props) {
  return (
    <TabsPrimitive.Tab
      data-slot="tabs-trigger"
      className={cn(TAB, className)}
      {...props}
    />
  )
}

function TabsContent({ className, ...props }: TabsPrimitive.Panel.Props) {
  return (
    <TabsPrimitive.Panel
      data-slot="tabs-content"
      className={cn("flex flex-col gap-3 outline-none", className)}
      {...props}
    />
  )
}

export { TAB, Tabs, TabsContent, TabsList, TabsTrigger }
