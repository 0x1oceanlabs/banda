---
status: accepted
date: 2026-12-22
---

# Usage counts across machines

Roma chose **All machines** on 2026-12-22, with a choice of one machine
and a copied journal counted once. This serves
[what we build](../what-we-build.md), principles 4, 5 and 9. It changes
ADR 0120 decision 5 and adds to ADR 0043 decision 6.

1. Usage opens on all the machines the Window shows, whichever Project
   it opens from. With just one it opens as before. The same switch
   picks a single machine for all three tabs. Each engine still counts
   its own journals, under its own permissions. The Window gives a
   Sheet that asks for all machines their sessions, as it does a Widget.
   No engine needs another to answer.
2. The Pane and the bar use the same rule for a Limit. One Harness
   and address give one reading, with the machines named. Percentages
   never add. This is a rule of display only, as in ADR 0120. It proves
   no right to a sign-in or shared subscription (ADR 0203).
3. Tokens and Cost count distinct journal records for the same interval.
   Two machines can do different work on the same Account. A copy can
   also continue on both. Each engine can split its counts by opaque
   session key, and for sessions in common, by opaque record key.
   These keys are for a Person who can work on that machine. Journal
   paths, raw identifiers and conversation text stay on their machine.
   The Window joins the counts for display, including the bar's last
   24 hours. An Account's local ID has meaning only on its machine.
4. An unavailable machine, a refused read or a machine that cannot
   identify copies makes a combined view partial. Name what is missing,
   keep the available readings and omit comparisons that need the
   missing part. The switch still reaches one machine on its own,
   including its last screen while away (ADR 0105).
