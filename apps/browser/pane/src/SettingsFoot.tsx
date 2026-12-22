import type { SectionProps } from "@banda/ui/settings"
import { ProtectionRow } from "./ProtectionLine"
import { BrowserSetup } from "./SetupRow"
import { BrowserSites } from "./Sites"

/** What the browser draws itself under `browser.toml`'s rows. */
export function BrowserFoot(props: SectionProps) {
  return (
    <>
      <ProtectionRow {...props} />
      <BrowserSetup {...props} />
      <BrowserSites {...props} />
    </>
  )
}
