---
status: accepted
date: 2026-12-17
---

# A commit from the Diff takes what is staged

[Principle 2](../what-we-build.md#2-text-is-the-common-language). A
Person can stage one change to a file and leave another out. Asking
for the file by name would take both. The message a Harness writes
has to describe the same changes the Person chose.

This amends [0034](0034-development-is-modules-in-panes-beside-the-thread-as-in-t3-code.md),
decisions 2 and 3, for the variant Roma chose.

1. The Diff can show staged and unstaged changes together with a choice
   beside each hunk. The same Git index holds the choice, even when made
   outside Banda. Stage, Unstage and Revert keep their own sides and
   checks. A historical comparison stays read-only.
2. A full Staged `git.diff` names the selection. Its name goes to both
   `git.prompt` and `git.act` in `files`. A changed or empty selection
   stops the commit. This form cannot be mistaken for a request for all
   files by an older engine. The card's actions for all changes or whole
   files keep their meaning (decision 4).
3. In the list under a reply, the file name opens the current file.
   Changes opens the comparison for that file in the Turn. Review still
   opens the whole Turn. Neither action needs the folder to be a Git
   repository.
