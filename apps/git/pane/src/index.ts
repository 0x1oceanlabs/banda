/** The git module's window part (ADR 0034): the Diff, the rows of a
 * Thread's details card, and its two keys, as T3 Code's. */
import type { ProjectId } from "@banda/contract"
import { type Action, defineModule } from "@banda/ui/module"
import { paneOf } from "@banda/ui/pane"
import { isSha } from "@banda/ui/lib/bare-refs"
import { codeOf } from "./code"
import { PICKER } from "./BranchPicker"
import { diffOn, gitDetails } from "./Details"
import { diffPane } from "./DiffPane"
import { keepWindow } from "./ended"

/** T3 Code's Mod+D: the focused Pane's Project's Diff beside it, the one
 * shown if there is; on the Diff, it closes. A Pane that runs it names its
 * own Project, whichever machine that is on (ADR 0106, law 3); from a key
 * its Project is left to the change, which finds the focused Pane where
 * the last change left it, as Mod+D pressed right after Alt+→. */
const toggleDiff: Action = {
  id: "git.diff",
  title: "Show or hide the Git diff",
  section: "Git",
  keys: [{ code: "KeyD", mod: true }],
  run: (window, args) =>
    window.open(
      diffOn(),
      typeof args?.project === "string"
        ? (args.project as ProjectId)
        : undefined,
      { again: false, toggle: true }
    ),
}

/** T3 Code's Mod+Shift+G: the branch picker of the focused Thread's
 * card, the card shown first, as Threads' details action opens a part of
 * its rows. */
const switchBranch: Action = {
  id: "git.branch",
  title: "Switch to another Git branch",
  section: "Git",
  keys: [{ code: "KeyG", mod: true, shift: true }],
  run: (window) => window.run("agents.task.details", { part: PICKER }),
}

/** What a link to a commit or a compare on GitHub runs (ADR 0154,
 * decisions 4 and 7): of a repository a remote of the Project's folder
 * is, the Project's Diff in that scope, right of the Pane and with the
 * focus left there; of another, the browser, as git fetches only from
 * the folder's own remotes. */
const openCode: Action = {
  id: "git.code",
  title: "Show a commit or a compare",
  section: "Panes",
  unlisted: true,
  run: (window, args = {}) => {
    const { address, project } = args
    if (typeof address !== "string") return
    const scope = codeOf(address)
    const elsewhere = () => window.run("link.open", { url: address })
    if (!scope || typeof project !== "string") return elsewhere()
    const id = project as ProjectId
    const ours = (repos: unknown) =>
      Array.isArray(repos) &&
      repos.some(
        (repo) =>
          typeof repo === "string" &&
          repo.toLowerCase() === scope.from?.toLowerCase()
      )
    window
      .sessionOf(id)
      .call("git.repos", {}, { project: id })
      .then(
        (repos) =>
          ours(repos)
            ? window.open(paneOf(diffPane, { scope, file: null }), id, {
                focus: false,
                again: false,
                update: true,
              })
            : elsewhere(),
        elsewhere
      )
  },
}

export const git = defineModule({
  id: "git",
  engine: true,
  panes: [diffPane],
  actions: [toggleDiff, switchBranch, openCode],
  links: [
    {
      claims: (url) => codeOf(url.href) !== null,
      action: "git.code",
      // A SHA written bare is a commit's the folder has (ADR 0154,
      // decision 1): the engine looks.
      names: {
        own: isSha,
        ask: (shas, { engine, project }) =>
          engine.call("git.named", { shas }, { project }),
      },
    },
  ],
  slots: [gitDetails],
  // What a card's run tells the Person, when no card is in sight.
  start: keepWindow,
})
