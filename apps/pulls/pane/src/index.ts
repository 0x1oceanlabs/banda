/** The pulls App's window part (ADR 0076): each Thread's pull requests,
 * listed on that Thread for its card to show (ADR 0098, decision 8), and
 * a pull request's own Pane and an issue's, which a link to one in a
 * reply opens beside the Task (ADR 0154, decisions 2 to 6). */
import type { ProjectId } from "@banda/contract"
import { defineModule } from "@banda/ui/module"
import { PullCard } from "./PullCard"
import { isIssue, issuePane, openIssue } from "./IssuePane"
import { isPull, openPull, pullPane } from "./PullPane"
import { pullsWatch } from "./PullsWatch"
import { keepItems } from "./threads"

export const pulls = defineModule({
  id: "pulls",
  engine: true,
  panes: [pullPane, issuePane],
  actions: [
    {
      // What a link to a pull request runs (ADR 0154, decision 2).
      id: "pulls.open",
      title: "Open a pull request",
      section: "Panes",
      unlisted: true,
      run: (window, args = {}) => {
        const { address, project } = args
        if (typeof address !== "string") return
        openPull(
          window,
          address,
          typeof project === "string" ? (project as ProjectId) : undefined
        )
      },
    },
    {
      // What a link to an issue runs (ADR 0154, decisions 2 and 6).
      id: "pulls.open-issue",
      title: "Open an issue",
      section: "Panes",
      unlisted: true,
      run: (window, args = {}) => {
        const { address, project } = args
        if (typeof address !== "string") return
        openIssue(
          window,
          address,
          typeof project === "string" ? (project as ProjectId) : undefined
        )
      },
    },
  ],
  links: [
    { claims: isPull, action: "pulls.open", Card: PullCard },
    { claims: isIssue, action: "pulls.open-issue" },
  ],
  watches: [pullsWatch],
  start: (window) => keepItems(window.items),
})
