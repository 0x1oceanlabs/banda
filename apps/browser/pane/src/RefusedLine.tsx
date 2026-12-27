/**
 * The line over a page of Google's that refuses to sign in (#5356): Google
 * does so in a browser inside another app, and the page the Person was
 * going to opens in their external browser. The sign-in itself, its
 * address and what was typed stay here.
 */
import { Button } from "@banda/ui/components/button"
import { openOutside } from "@banda/ui/lib/links"
import { siteOf } from "./address"
import { PageLine } from "./PageLine"

export function RefusedLine({ to }: { to: string }) {
  return (
    <PageLine
      label="Google sign-in"
      title="Google does not sign you in here."
      says={`Go to ${siteOf(to)} in your external browser.`}
    >
      <Button
        variant="outline"
        size="xs"
        title="Open in external browser"
        onClick={() => openOutside(to)}
      >
        Open
      </Button>
    </PageLine>
  )
}
