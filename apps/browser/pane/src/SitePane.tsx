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
import { DrawnIn } from "@banda/ui/components/top-layer"
import { useRead } from "@banda/ui/hooks/use-read"
import { useScope } from "@banda/ui/hooks/use-scope"
import { zoomHandlers } from "@banda/ui/hooks/use-zoom"
import { definePane, HOLDS, type PaneProps } from "@banda/ui/pane"
import { AppWindowIcon, ExternalLinkIcon, RotateCwIcon } from "lucide-react"
import { siteOf } from "./desktop"
import { browserHost, usePageKeys } from "./host"
import { actionOf, BROWSER } from "./keys"
import { PageDialog } from "./PageDialog"
import {
  BLANK,
  drop,
  ON_PAGE,
  opensTo,
  type PageDoes,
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
}

/** The page of an App's site: one for the App at an address in a
 * Project, so a Pane drawn again, as in another column, finds it as it
 * left it, and a Pane of another Project has its own. */
function pageId(project: ProjectId, { app, url }: SiteArgs): string {
  return `site:${project}:${app}:${url}`
}

/** The browser's keys that act in an App's site: its page's, and none
 * of a tab's or the address's, which it has not. */
const SITE_KEYS = Object.keys(ON_PAGE) as PageDoes[]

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
  selected = focused,
  update,
  run,
}: PaneProps<SiteArgs>) {
  usePageKeys()
  // The Pane draws again on any page's change, as a browser's does.
  useSyncExternalStore(watchPages, pagesVersion)
  const id = pageId(project, args)
  const page = pageOf(id, args.url)
  const state = page?.state ?? BLANK
  const contents = page?.contents ?? null
  const slot = useRef<HTMLDivElement>(null)

  // A Pane kept since the App was installed again says the name and the
  // address the App has now, as it is drawn: read once, so args the menu
  // gives it later are not taken back.
  const read = useMemo(() => () => engine.call("apps.installed", {}), [engine])
  const apps = useRead(read)
  const now = useRef({ args, update })
  useEffect(() => {
    now.current = { args, update }
  })
  useEffect(() => {
    if (apps.state !== "ready") return
    const { args, update } = now.current
    const app = apps.value.find((each) => each.id === args.app)
    if (app?.web && (app.web !== args.url || app.name !== args.name))
      update({ app: app.id, name: app.name, url: app.web })
  }, [apps])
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
      ...Object.fromEntries(
        SITE_KEYS.map((does) => [
          actionOf(does),
          () => page !== null && (ON_PAGE[does](page), true),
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
        <Away
          name={args.name}
          url={state.url || args.url}
          failed={state.failed}
          crashed={state.crashed}
        >
          <Button variant="default" size="sm" onClick={() => page?.reload()}>
            Try again
          </Button>
        </Away>
      </div>
      {page && state.dialog && contents !== null && (
        <DrawnIn element={page.over}>
          <PageDialog
            key={state.dialog.id}
            dialog={state.dialog}
            focused={focused}
            initialText={page.dialogDraft ?? state.dialog.default_prompt}
            onText={(text) => page.draftDialog(text)}
            onAnswer={(accept, text) =>
              browserHost()!.dialog(contents, state.dialog!.id, accept, text)
            }
            onDone={() => {
              if (!page.state.dialog) page.focus()
            }}
          />
        </DrawnIn>
      )}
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
