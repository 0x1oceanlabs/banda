/**
 * Files' pages (ADR 0073, decisions 5 and 6): an HTML file or an SVG
 * document, in a frame of the sandbox host, `app://preview`, by a token
 * the engine of the Pane's session gives for a page (ADR 0106, decision
 * 6). Its scripts run there on an origin of no one's, with no Banda, no
 * storage and nothing from the network; its source is a toggle away.
 */
import { InHeader } from "@banda/ui/components/pane-header"
import { useFileUrl } from "@banda/ui/hooks/use-file-url"
import { useHeldUrl } from "@banda/ui/hooks/use-held-url"
import type { PreviewProps } from "@banda/ui/module"
import { CodeIcon } from "lucide-react"
import { Facts, Loading } from "../Facts"
import { HeaderButton } from "../HeaderButton"
import CodeView from "./code"

export default function PageView(props: PreviewProps) {
  const { file, engine, project, kept, keep } = props
  const source = kept.source === true
  const minted = useFileUrl(
    engine,
    project,
    file.path,
    file.modified ?? undefined,
    "page"
  )
  return (
    <>
      <InHeader>
        <HeaderButton
          label="Source"
          on={source}
          onClick={() => keep({ ...kept, source: !source })}
        >
          <CodeIcon />
        </HeaderButton>
      </InHeader>
      {source ? <CodeView {...props} /> : <Frame file={file} minted={minted} />}
    </>
  )
}

/** The page in its frame, from the URL it is first drawn with: one drawn
 * again, as its source is left, takes the newest, for the first may be
 * dead by then (#3858). */
function Frame({
  file,
  minted,
}: {
  file: PreviewProps["file"]
  minted: string | null | undefined
}) {
  const { url } = useHeldUrl(minted, file.path, file.modified)
  if (url === undefined) return <Loading />
  if (url === null)
    return <Facts stat={file} note="This page cannot be shown." />
  // Its scripts run, and nothing else: no origin of its own.
  return (
    <iframe
      key={url}
      src={url}
      title={file.name}
      sandbox="allow-scripts"
      referrerPolicy="no-referrer"
      className="min-h-0 w-full flex-1 border-0 bg-white"
    />
  )
}
