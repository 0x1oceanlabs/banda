/** A page that did not open, said to the Person in its place (#2023): in
 * a machine's tab and in one of the window's own. */
import { Button } from "@banda/ui/components/button"
import { siteOf } from "./desktop"
import { Words } from "./Glass"

/** Why the page at `url` did not open on `on`, a machine's name or "this
 * device", in words: `why` is Chromium's name of the error, said under
 * them (`name`) where they do not say what went wrong. */
export function unopenedWords(
  why: string,
  url: string,
  on: string
): { words: string; name?: string } {
  // Whole, with the `www.` a row leaves out: it may be what is wrong.
  const site = (URL.canParse(url) && new URL(url).host) || siteOf(url)
  // A machine keeps the name the Person gave it.
  const begins = on === THIS_DEVICE ? "This device" : on
  switch (why) {
    case "ERR_CONNECTION_REFUSED":
    case "ERR_CONNECTION_TIMED_OUT":
    case "ERR_ADDRESS_UNREACHABLE":
      return { words: `Nothing answers at ${site} on ${on}.` }
    case "ERR_NAME_NOT_RESOLVED":
      return {
        words: `${begins} finds no site named ${site.replace(/:\d+$/, "")}.`,
      }
    case "ERR_INTERNET_DISCONNECTED":
      return { words: `${begins} has no network.` }
  }
  if (why.startsWith("ERR_CERT_"))
    return { words: `${site} has a certificate ${on} does not trust.` }
  return { words: `${site} did not open on ${on}.`, name: why }
}

/** What the window's own tabs call where they are. */
export const THIS_DEVICE = "this device"

export function Unopened({
  why,
  url,
  on,
  onReload,
}: {
  why: string
  url: string
  on: string
  onReload: () => void
}) {
  const { words, name } = unopenedWords(why, url, on)
  return (
    <Reloads onReload={onReload}>
      {words}
      {name && <span className="mt-2 block text-meta">{name}</span>}
    </Reloads>
  )
}

/** Words in place of a page, which may show once it is loaded again. */
export const Reloads = ({
  onReload,
  children,
}: {
  onReload: () => void
  children: React.ReactNode
}) => (
  <Words
    action={
      <Button variant="outline" size="sm" onClick={onReload}>
        Reload
      </Button>
    }
  >
    {children}
  </Words>
)
