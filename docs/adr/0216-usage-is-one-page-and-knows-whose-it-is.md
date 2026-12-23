---
status: accepted
date: 2026-12-23
---

# Usage is one page, and knows whose it is

Roma tried Usage on 2026-12-23: it counted for long, and by Harness it
was not clear. All of Claude Code's usage stood under one account, as
several of his accounts keep their journals in one folder, and a folder
counted for the first of them. He chose **one page** of two mocks: the
sum, the days, each Harness with its accounts, and where it went, by
Task, model or machine. This serves [what we build](../what-we-build.md),
principles 4, 5 and 9. It replaces ADR 0055 decision 4 (the Pane) and
the foot and rows of its decision 3 (the popover), amends ADR 0043
decision 6 (a shared folder is the first entry's), and adds to
[ADR 0213](0213-usage-counts-across-machines.md).

1. **Usage is the account's it ran on.** A journal names its session, not
   the account. Banda started the session, so the part that starts it
   says which entry and which Task it runs for, from when on
   (`Harnesses::ran`). A session can change accounts and keep its
   journal: each request goes to who had it then. A sub-agent's session
   is its root's.
2. **What Banda did not run is said so.** In a folder of one entry it is
   that entry's, as before. In a folder several share, whose it was is
   not known: it counts for the Harness, `outside`, under no account. No
   guess is made from the time or the folder.
3. **It is kept apart from the counts.** The sums stay by hour and
   session (ADR 0043). A view asks whose a session was, so what is told
   late, as by the Tasks from before, needs no count anew. Only the
   account's, the Project's and the Task's IDs are kept, for as long as
   the counts, on their machine. Rows by Task are for a Person with
   Write, as rows by session are.
4. **One page.** Limits, Tokens and Cost are no tabs. The sum is in
   dollars at API prices, which is not what is billed, with tokens
   beside it; a switch turns the page to tokens. Most tokens are read
   from the cache, so their count alone says little.
   Under it are the days by Harness; then a section for each Harness, a
   line for each account with its fullest limit and what it spent; then
   where it went. The machine is picked for the whole page.
5. **The bar's popover answers one question,** which account has room:
   a line for each, with its fullest limit and when that resets. A press
   opens the rest. Its foot has the last 24 hours and opens the page.
