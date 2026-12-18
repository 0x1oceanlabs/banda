import { StatusBar } from "expo-status-bar"

import BandaLink from "./modules/banda-link"
import BandaPage from "./modules/banda-page"
import { Frame } from "./src/frame"

export default function App() {
  return (
    <>
      <StatusBar style="light" />
      <Frame native={BandaLink} shown={BandaPage} />
    </>
  )
}
