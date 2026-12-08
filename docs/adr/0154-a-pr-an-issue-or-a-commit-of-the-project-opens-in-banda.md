---
status: accepted
date: 2026-12-04
---

# A PR, an issue or a commit of the Project opens in Banda

_It takes `pulls.pull` out of ADR 0076's "Not now" (decision 8), builds
ADR 0034's decisions 6 and 7 for a PR, and adds an issue and a commit.
Code is cited from main at `48f244e4`._

An Agent's replies name pull requests, issues and commits all day. Each
is a github.com link today, which opens Banda's browser (ADR 0142) or the
system's, and a bare `#2135` or `4c69e82` is no link at all
(`client/ui/src/components/markdown-link.tsx`). ADR 0034 decided on
2026-11-03 that a PR's link opens a Pane of its own, `pulls.pull`, with
its Summary, Code and Timeline and its merge; ADR 0076 put that Pane off.

Roma, 2026-12-04: "I want to work with these without leaving Banda: I
click, the Git App opens, and there I merge and commit, as in Claude
Code's desktop and T3 Code. Minimal, made for working with Agents."
Of the apps looked at that day, T3 Code and Superset have a whole PR
view; Claude Code's desktop has a card of the PR's state and no view;
Zed, Warp and GitHub Desktop send the Person to github.com.

Roma chose the mock of that day (`git-links`): 1A, 2A, 3 and 4 as
drawn.

**Decision.**

1. **What becomes a link.** In a Project whose repository is on GitHub,
   a reply's
   - URL of a PR, an issue or a commit of that repository;
   - bare `#N`, which `gh` says is a PR or an issue;
   - short SHA of a commit the repository has (seven characters or
     more, hexadecimal, checked by the engine before it is a link).

   A PR's URL of another repository on github.com opens in Banda too,
   as the Person's `gh` reads it: the window tells it by its address
   alone, before any Project's remote is read (changed on 2026-12-04,
   as step 1 was built; Roma, the same day). An issue's and a commit's of another
   repository stay web pages, as does every other host's.

2. **An App claims the addresses it opens.** `pulls` says it opens a
   PR's and an issue's, `git` a commit's, each with a pattern the
   window's link act asks the router for (ADR 0034, step 5, the claim
   `file-links.ts` names and nothing built). The window names no App
   for it (the window's rule 4).

3. **A click opens it beside the Task; Ctrl+click opens github.com.**
   - The Pane goes right of the Task, in its Group, without the focus
     and marked, as an Agent's Panes open (ADR 0034, decision 8; ADR
     0065). One shown already is named, not opened twice.
   - Under the pointer a card says what it is first: its state, its
     title, its checks, its review and its `+N −M`.
   - Ctrl (⌘ on macOS) opens it on github.com, outside Banda, as every
     link with Ctrl does.

4. **A PR's Pane, `pulls.pull`, has three tabs.**
   - Its head: the title and number, the state, the branch and its
     base, `+N −M`.
   - **Summary**: the description, the checks in short, the
     conversation, and a field that comments on GitHub as the Person.
   - **Checks**: each check, its time, and on a failed one "Fix with the
     Agent".
   - **Code**: the PR's files in the Diff Banda has (ADR 0034, decision
     2), its comments on lines going to the Agent as today. The tab
     opens git's Diff beside the PR, not in it: `pulls` names the
     address `…/compare/<base>...<head>` of its two commits, which git
     claims and shows in its Compare scope, fetching what the folder
     lacks. `pulls` draws no diff and names no git (Roma, 2026-12-06).
   - It reads all of it through the Person's `gh`, as `pulls` reads
     today (ADR 0076, decision 2).

5. **One button at its foot does the next thing, and says why.**
   - Checks pass: **Merge**, in the way the repository merges (squash,
     rebase or a merge commit), the arrow beside it for the others and
     "Merge when ready"; it asks once more (ADR 0034, decision 6).
   - Checks run: **Merge when ready** (GitHub's auto-merge).
   - A check failed: **Fix with the Agent**. Conflicts: **Resolve with
     the Agent**. A review asked for changes: **Answer with the
     Agent**. Each writes its words into the composer of the Task the
     PR is linked to, the one its Agent worked in last where there are
     more, and with none into a New Task of the Project: the Person
     reads them and sends, and nothing is sent by itself (Roma,
     2026-12-04, on the mock `git-links/flow`; 2026-12-06).
   - A check failed that the branch does not require, and GitHub lets
     it merge: the button stays Fix, and `⋯` holds **Merge anyway…**,
     whose question names what failed (Roma, 2026-12-06).
   - A review is required: no button, and the reason says who is
     waited for. A draft: **Ready for review**. Merged: **Delete
     branch**. Closed: **Reopen**. A repository the Person may not
     write to: no button.
   - What was read is older than GitHub's last answer allows (offline,
     its limit): the last read stays with its age, the button is **Read
     again**, and nothing merges from it.
   - `gh` is missing or not signed in: the Pane says so, and its button
     opens a terminal with `gh auth login` typed, the Enter the
     Person's (ADR 0151).
   - Under `⋯`: Check out the branch, Convert to draft, Close or
     Reopen, Delete the branch, Open on GitHub.
   - Each is a method of `pulls`, which acts as the Person and is no
     Agent's tool: an Agent asks its Person, or runs `gh` itself where
     its Project lets it.

6. **An issue's Pane, `pulls.issue`**: the same head, its words and
   comments, the field, no tabs. At its foot: **Close issue**, and
   **Start a Task on it**, which opens New Task in the Project with the
   issue in its words, for the Person to send.

7. **A commit opens the Diff**, `git.diff` in its Commit scope, with its
   message, author and time over the files, and the PR it is in. A
   commit the folder lacks is fetched first; one GitHub lacks too says
   so. No Pane of its own. git claims the addresses of a commit and of
   a compare of two commits on github.com, of a repository a remote of
   the Project's folder is, and fetches from that remote as Banda's own
   git, not the Person's, as a read is; another repository's, another
   host's and a compare of branches open in the browser until asked for
   (Roma, 2026-12-06).

8. **An Agent opens them too**: `pulls.pull` and `pulls.issue` join the
   kinds `open_pane` takes, with `{number}` alone: they show, and what
   they do is the Person's press.

**Consequences.**

- A PR an Agent made is read, fixed and merged without a browser.
- `pulls` reads more of GitHub: a PR's body, comments, checks one by
  one and files, while its Pane is open, not in the Project's watch.
- Two kinds of Pane, one of them new (issues).

**Not now.** Approve and Request changes (an Agent's PR is the Person's
to merge, not to review), a review's line comments sent to GitHub,
editing a title or a description, a merge queue, stacked PRs, hosts
other than GitHub, T3 Code's Guide.

**Steps**, each a PR tried in the window: (1) the links, their claim and
the card, and `pulls.pull` with Summary alone; (2) Checks and Code;
(3) the button and `⋯`; (4) `pulls.issue`; (5) commits. As built:
Code and commits came together, after (3), as one road; then "…with
the Agent" (3b), then (4) (Roma, 2026-12-06). Step (4) opens an
issue from its URL, of the Project's own repository. Last, a bare `#N`
and a short SHA (decision 1): the window marks what is written like
one, and the claim of the App that opens it says its address
(`LinkClaim.names`), `pulls` by asking GitHub and `git` the folder; a
word that names nothing stays a word (2026-12-08).
