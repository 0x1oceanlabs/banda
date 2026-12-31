/** What the Banda menu finds of the browser (ADR 0022, decision 4): the
 * words typed as a page, the address or a search for them. Its tabs and
 * history come later. */
import { useLayoutEffect, useMemo } from "react"
import { useRead } from "@banda/ui/hooks/use-read"
import type { Key } from "@banda/ui/lib/keys"
import type { FindProps, MenuRow, Source } from "@banda/ui/module"
import { paneOf } from "@banda/ui/pane"
import { AppWindowIcon, GlobeIcon } from "lucide-react"
import { isAddress, siteOf, useAddressOf } from "./address"
import { siteArgsOf, sitePane } from "./SitePane"

const ENTER: Key = { code: "Enter" }

export const webSource: Source = {
  id: "browser.web",
  label: "",
  Find: FindWeb,
}

function FindWeb({ words, at, found }: FindProps) {
  const addressOf = useAddressOf()
  const { entered, project } = at
  const rows = useMemo((): MenuRow[] => {
    const open: MenuRow["run"] = (window) =>
      window.run("browser.open", { address: addressOf(words), project })
    return entered || !words
      ? []
      : [
          {
            id: "browser.web",
            ...(isAddress(words)
              ? { title: `Open ${words}` }
              : { title: "Search the web", detail: `“${words}”` }),
            icon: <GlobeIcon />,
            run: open,
            acts: [
              {
                title: isAddress(words) ? "Open" : "Search",
                key: ENTER,
                icon: <GlobeIcon />,
                run: open,
              },
            ],
          },
        ]
  }, [entered, words, project, addressOf])
  useLayoutEffect(() => found(rows), [found, rows])
  return null
}

/** The Apps of this machine that are a site (ADR 0148, decision 4), by
 * name: Enter opens the App's Pane in the Project the menu looks in. */
export const sitesSource: Source = {
  id: "browser.sites",
  label: "Apps",
  kind: "App",
  Find: FindSites,
}

function FindSites({ words, at, found }: FindProps) {
  const { engine, project } = at
  // Read as the Person starts to type, each time: an App may have been
  // installed or removed since, and the sources are drawn while the menu
  // is shut too.
  const typing = words !== ""
  const read = useMemo(
    () => (typing ? () => engine.call("apps.installed", {}) : null),
    [engine, typing]
  )
  const apps = useRead(read)
  const rows = useMemo((): MenuRow[] => {
    if (!typing || apps.state !== "ready") return []
    const typed = words.toLowerCase()
    return apps.value.flatMap((app): MenuRow[] => {
      const args = siteArgsOf(app)
      if (!args || !args.name.toLowerCase().includes(typed)) return []
      return [
        {
          id: `browser.site.${args.app}`,
          title: args.name,
          detail: siteOf(args.url),
          icon: <AppWindowIcon />,
          // One already shown takes the name and the address of now.
          run: (window) =>
            window.open(paneOf(sitePane, args), project, {
              again: false,
              update: true,
            }),
        },
      ]
    })
  }, [typing, apps, words, project])
  useLayoutEffect(() => found(rows), [found, rows])
  return null
}
