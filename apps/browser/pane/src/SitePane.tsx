/**
 * The Pane of an App that is a site (ADR 0148, decision 4): the site's
 * own page, in the Person's browser profile, under a header that says
 * the App and not an address. It is the App's, not a tab: it has no
 * address line and no tabs, and a page its site opens goes to a browser
 * Pane. The apps module says which Apps have a site (`apps.installed`,
 * `web`); the Banda menu finds them by name (`sitesSource`).
 */
import { useCallback, useEffect, useRef, useSyncExternalStore } from "react"
import { Button } from "@banda/ui/components/button"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyTitle,
} from "@banda/ui/components/empty"
import { InHeader } from "@banda/ui/components/pane-header"
import { definePane, HOLDS, type PaneProps } from "@banda/ui/pane"
import { AppWindowIcon, ExternalLinkIcon, RotateCwIcon } from "lucide-react"
import { siteOf } from "./desktop"
import { BLANK, drop, opensTo, pageOf, pagesVersion, watchPages } from "./pages"

export type SiteArgs = {
  /** The App's id, as `metacom`. */
  app: string
  /** The App's name, which the header says. */
  name: string
  /** Its site's address. */
  url: string
}

/** The page of an App's site: one for the App at an address, so a Pane
 * drawn again, as in another column, finds it as it left it. */
function pageId({ app, url }: SiteArgs): string {
  return `site:${app}:${url}`
}

export const sitePane = definePane<SiteArgs>({
  kind: "browser.site",
  name: "App's site",
  title: (args) => args.name,
  detail: (args) => siteOf(args.url),
  icon: AppWindowIcon,
  closed: ({ args }) => drop(pageId(args)),
  Pane: SitePane,
})

function SitePane({
  args,
  project,
  focused,
  selected = focused,
  run,
}: PaneProps<SiteArgs>) {
  // The Pane draws again on any page's change, as a browser's does.
  useSyncExternalStore(watchPages, pagesVersion)
  const id = pageId(args)
  const page = pageOf(id, args.url)
  const state = page?.state ?? BLANK
  const slot = useRef<HTMLDivElement>(null)

  useEffect(() => {
    const element = slot.current
    if (!page || !element) return
    page.show(element, selected)
    return () => page.release(element)
  }, [page, selected])

  // What the site opens in a new page is no part of the App: it goes to
  // a browser Pane.
  const outside = useCallback(
    (address: string) => void run?.("browser.open", { address, project }),
    [run, project]
  )
  useEffect(() => opensTo(id, outside), [id, outside])

  return (
    <>
      <InHeader>
        <Button
          variant="ghost"
          size="icon-xs"
          aria-label="Reload"
          title="Reload"
          disabled={!page}
          onClick={() => page?.reload()}
        >
          <RotateCwIcon />
        </Button>
        <Button
          variant="ghost"
          size="icon-xs"
          aria-label="Open in the browser"
          title="Open in the browser"
          onClick={() => outside(state.url || args.url)}
        >
          <ExternalLinkIcon />
        </Button>
      </InHeader>
      <div
        ref={slot}
        {...{ [HOLDS]: id }}
        className="relative h-full min-w-0 overflow-hidden"
      >
        <Away args={args} failed={state.failed} crashed={state.crashed}>
          <Button variant="default" size="sm" onClick={() => page?.reload()}>
            Try again
          </Button>
        </Away>
      </div>
    </>
  )
}

/** What the slot says when the site's page does not show in it. */
function Away({
  args,
  failed,
  crashed,
  children,
}: {
  args: SiteArgs
  failed?: string
  crashed: boolean
  children: React.ReactNode
}) {
  const here = "banda" in window
  if (here && !failed && !crashed) return null
  return (
    <Empty className="h-full bg-tile">
      <EmptyTitle>
        {!here
          ? `${args.name} shows in Banda's desktop window`
          : crashed
            ? `${args.name} crashed`
            : `${args.name} does not answer`}
      </EmptyTitle>
      <EmptyDescription>
        {!here
          ? "A browser's tab cannot show another site inside it."
          : crashed
            ? "Its page stopped. Try again to load it anew."
            : `Nothing answers at ${args.url} from this device: ${failed}`}
      </EmptyDescription>
      {here && <EmptyContent>{children}</EmptyContent>}
    </Empty>
  )
}
