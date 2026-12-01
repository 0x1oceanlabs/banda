import type { SectionProps } from "@banda/ui/settings"
import { BrowserSetup } from "./SetupRow"
import { BrowserSites } from "./Sites"

/** What the browser draws itself under `browser.toml`'s rows: the setup
 * of the machine's browser for Agents, and the sites its Agents may use. */
export function BrowserFoot(props: SectionProps) {
  return (
    <>
      <BrowserSetup {...props} />
      <BrowserSites {...props} />
    </>
  )
}
