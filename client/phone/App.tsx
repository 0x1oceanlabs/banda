import BandaLink from "./modules/banda-link"
import BandaPage from "./modules/banda-page"
import { MachineTheme } from "./src/theme"
import { Frame } from "./src/frame"

export default function App() {
  return (
    <MachineTheme>
      <Frame native={BandaLink} shown={BandaPage} />
    </MachineTheme>
  )
}
