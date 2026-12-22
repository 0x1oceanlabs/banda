/**
 * The Pane of an App that is a site (ADR 0148, decision 4): the site's
 * own page, in the Person's browser profile, under a header that says
 * the App and not an address. It is the App's, not a tab: it has no
 * address line and no tabs, and a page its site opens goes to a browser
 * Pane. The apps module says which Apps have a site (`apps.installed`,
 * `web`); the Banda menu finds them by name (`sitesSource`).
 */
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useSyncExternalStore,
} from "react"
import type { ProjectId } from "@banda/contract"
import { Button } from "@banda/ui/components/button"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyTitle,
} from "@banda/ui/components/empty"
import { InHeader } from "@banda/ui/components/pane-header"
import { useRead } from "@banda/ui/hooks/use-read"
import { useScope } from "@banda/ui/hooks/use-scope"
import { zoomHandlers } from "@banda/ui/hooks/use-zoom"
import { definePane, HOLDS, type PaneProps } from "@banda/ui/pane"
import { AppWindowIcon, ExternalLinkIcon, RotateCwIcon } from "lucide-react"
import { siteOf } from "./address"
import { usePageKeys } from "./host"
import { actionOf, BROWSER, type Does } from "./keys"
import { PageDialogOver } from "./PersonPage"
import {
  BLANK,
  drop,
  ON_PAGE,
  opensTo,
  pageOf,
  pagesVersion,
  watchPages,
} from "./pages"

export type SiteArgs = {
  /** The App's id, as `metacom`. */
  app: string
  /** The App's name, which the header says. */
  name: string
  /** Its site's address. */
  url: string
  /** Where its page stands, as it went from `url`: the next window that
   * draws it goes on there (#4890). An Agent sees it not, as it sees no
   * tab's address of the Person's (ADR 0083, decision 4). */
  at?: string
}

/** The page of an App's site: one for the App at an address in a
 * Project, so a Pane drawn again, as in another column, finds it as it
 * left it, and a Pane of another Project has its own. */
function pageId(project: ProjectId, { app, url }: SiteArgs): string {
  return `site:${project}:${app}:${url}`
}

/** The Pane's args of an installed App, as `apps.installed` says it,
 * where it has a site. */
export function siteArgsOf(app: {
  id: string
  name: string
  web?: string | null
}): SiteArgs | null {
  return app.web ? { app: app.id, name: app.name, url: app.web } : null
}

export const sitePane = definePane<SiteArgs>({
  kind: "browser.site",
  name: "App's site",
  title: (args) => args.name,
  detail: (args) => siteOf(args.url),
  icon: AppWindowIcon,
  // One Pane for an App in a Project: its name or its address changed,
  // it is the same Pane with new args.
  identity: (args) => args.app,
  closed: ({ project, args }) => drop(pageId(project, args)),
  Pane: SitePane,
})

function SitePane({
  engine,
  args,
  project,
  focused,
  dimmed = false,
  update,
  run,
}: PaneProps<SiteArgs>) {
  usePageKeys()
  // The Pane draws again on any page's change, as a browser's does.
  useSyncExternalStore(watchPages, pagesVersion)
  const id = pageId(project, args)
  const address = args.at ?? args.url
  const page = pageOf(id, address)
  const state = page?.state ?? BLANK
  const slot = useRef<HTMLDivElement>(null)

  // A Pane kept since the App was installed again says the name and the
  // address the App has now, as it is drawn: read once, so args the menu
  // gives it later are not taken back. At another address it starts at
  // its site. And it keeps where its page goes, so the next window that
  // draws it, and Banda as it starts, goes on there, as a tab does
  // (#4890). One effect, as each change writes the args whole.
  const read = useMemo(() => () => engine.call("apps.installed", {}), [engine])
  const apps = useRead(read)
  const taken = useRef(false)
  const now = page?.state.url
  useEffect(() => {
    let next = args
    if (apps.state === "ready" && !taken.current) {
      taken.current = true
      const sites = apps.value.flatMap((app) => siteArgsOf(app) ?? [])
      const mine = sites.find((each) => each.app === args.app)
      if (mine && (mine.url !== args.url || mine.name !== args.name))
        next =
          mine.url === args.url && args.at ? { ...mine, at: args.at } : mine
    }
    if (now && next.url === args.url && now !== (next.at ?? next.url))
      next = { ...next, at: now }
    if (next !== args) update(next)
    // eslint-disable-next-line react-hooks/exhaustive-deps -- as the App is read, and as its page goes
  }, [apps, now])
  // The page at an address the Pane has left is let go.
  const last = useRef(id)
  useEffect(() => {
    if (last.current !== id) drop(last.current)
    last.current = id
  }, [id])

  // A tile that takes the focus gives it to its page.
  useEffect(() => {
    if (focused && page && !page.state.dialog) page.focus()
  }, [focused, page])

  // The page's own keys of the browser's, and the zoom.
  const scope = useScope(
    BROWSER,
    {
      // The browser's keys that act on a page: it has no tab's and no
      // address's.
      ...Object.fromEntries(
        Object.entries(ON_PAGE).map(([does, act]) => [
          actionOf(does as Does),
          () => page !== null && (act(page), true),
        ])
      ),
      ...zoomHandlers(BROWSER, (step) => page?.zoom(step)),
    },
    { tile: true }
  )
  useEffect(() => {
    const stops = [slot.current, page?.element ?? null].map(scope)
    return () => stops.forEach((stop) => stop?.())
  }, [page, scope])

  useEffect(() => {
    const element = slot.current
    if (!page || !element) return
    page.show(element, dimmed)
    return () => page.release(element)
  }, [page, dimmed])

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
          onClick={() => outside(state.url || address)}
        >
          <ExternalLinkIcon />
        </Button>
      </InHeader>
      <div
        ref={slot}
        {...{ [HOLDS]: id }}
        className="relative h-full min-w-0 overflow-hidden"
      >
        <Away
          name={args.name}
          url={state.url || address}
          failed={state.failed}
          crashed={state.crashed}
        >
          {/* A page that does not answer goes to its site's start: where
              it stood may answer no more, as Banda starts again. */}
          <Button
            variant="default"
            size="sm"
            onClick={() =>
              state.failed ? page?.load(args.url) : page?.reload()
            }
          >
            Try again
          </Button>
        </Away>
      </div>
      {page && <PageDialogOver page={page} focused={focused} />}
    </>
  )
}

/** What the slot says when the site's page does not show in it. */
function Away({
  name,
  url,
  failed,
  crashed,
  children,
}: {
  name: string
  /** The address the page is at. */
  url: string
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
          ? `${name} shows in Banda's desktop window`
          : crashed
            ? `${name} crashed`
            : `${name} does not answer`}
      </EmptyTitle>
      <EmptyDescription>
        {!here
          ? "A browser's tab cannot show another site inside it."
          : crashed
            ? "Its page stopped. Try again to load it anew."
            : `Nothing answers at ${url} from this device: ${failed}`}
      </EmptyDescription>
      {here && <EmptyContent>{children}</EmptyContent>}
    </Empty>
  )
}
