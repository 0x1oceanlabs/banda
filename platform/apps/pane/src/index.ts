import { defineModule } from "@banda/ui/module"
import { appsSection } from "./Settings"
import { screensSource } from "./sources"
import { viewPane } from "./ViewPane"

export const apps = defineModule({
  id: "apps",
  engine: true,
  panes: [viewPane],
  sources: [screensSource],
  // What is installed on a machine, and what each App asks for.
  settings: appsSection,
})
