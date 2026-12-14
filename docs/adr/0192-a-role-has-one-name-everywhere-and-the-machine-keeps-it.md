---
status: accepted
date: 2026-12-14
---

# A role has one name everywhere, and the machine keeps it

_It serves [what we build](../what-we-build.md), principle 5 (a company
is one more machine in the network, and the order among people comes
from access rights), principle 6 (it runs on the team's own computer)
and principle 8 (built for one Person first, in the shape of a network).
It changes ADR 0179, decision 3 ("No role of owner") and decision 22
(handing a machine over), and adds to ADR 0178, decision 5 (roles live
on the machine), which stands._

Two places speak of roles. A machine has admin, member and viewer (ADR
0179). The organisation in Banda's account, kept by Better Auth, has
owner, admin and member (ADR 0178). "Admin" then means two rights: who
manages the people of an organisation, and who administers a machine.
The one who decides to put Banda in a company is its manager, not its IT
specialist, and reads "owner, admin, members" as every such tool says
it. The kernel is one, for a Person alone, a small team and a company.

Operating systems settled this long ago. A directory says who a person
is and which group they are in. Each machine keeps its own rule of what
that group means on it, written as it joins the domain, and changes it
there. One screen shows the people; every machine decides for itself.

Roma decided on 2026-12-14, in the central Task, to take that shape
whole.

## Decisions

1. **One vocabulary: owner, admin, member, viewer** (_decided_). A role's
   name means the same kind of thing in both places, and the place
   differs:

   | Role | In the organisation | On a machine |
   | --- | --- | --- |
   | owner | it is theirs; no one removes them | it is theirs; no one lowers or removes them; they may hand it over |
   | admin | lets people in and out | administers the machine itself (ADR 0179, decision 4) |
   | member | is in | does all the work of its Projects |
   | viewer | none | reads |

   Where a Person could read both, a role is never written without its
   place: "Admin of this machine", "Admin of the organisation".

2. **A machine has an owner** (_decided_; changes ADR 0179, decision 3).
   It is the Person decision 22 of ADR 0179 already keeps: whoever set
   the machine up. To the Person it is a role and reads "Owner". In the
   kernel it stays a mark on one admin (`Members.owner`), not a fourth
   `Role`: the owner has every right an admin has, the table of rights
   keeps three columns, and an engine a build older still reads the
   members.

3. **The owner may hand the machine over** (_decided_; changes ADR 0179,
   decision 22, "not built: no one asked for it"). Only the owner does
   it, to a Person who is a member of the machine already, and it is one
   fact in the log: the other is the owner from then, and the one who
   gave it stays an admin. A machine has one owner at a time.

4. **The machine keeps and decides the role** (_decided_; ADR 0178,
   decision 5, stands). The token says who a Person is, never what they
   may do. The organisation gives the Person and their role there. A
   machine bound to an organisation keeps its own rule of what each of
   the organisation's roles means on it, and an admin of the machine
   changes that rule, or one Person's role, on the machine.
   _Not chosen:_ the role kept in the account and sent to the machine.
   One word would then be one right, and whoever broke into `auth` would
   hold every machine.

5. **The binding's rule is careful by default** (_decided_). A member of
   the organisation becomes a member of the machine by that alone. An
   admin or the owner of the organisation becomes an admin of the
   machine only once a device already inside confirms it. No role of the
   organisation makes anyone a machine's owner: that comes from setting
   the machine up, or from decision 3. So a broken `auth` gives a
   member's rights at most.

6. **A Person alone sees no roles** (_decided_). They are the owner of
   their machines, and nothing in the window says so until a second
   Person is let in.

7. **The words are written once** (_decided_). GLOSSARY.md holds the
   four, under **Member**. "Owner" has a second sense there already, the
   machine or device a value belongs to (ADR 0106, law 2): the role is
   always "the machine's owner" or "the organisation's owner" in a page
   or a comment, and which of the two senses keeps the bare word is
   Roma's, with the rest of the vocabulary.

## Not decided here

- **Whether a viewer is given out** before its wall is tried by a
  review. It stays a role.
- **A Project for some members only** (ADR 0179, decision 5): the role
  stays the machine's.
- **The screen of an organisation**, where its owner sees the people and
  each machine's rule. It comes with the account, with a mock first.

## Not built yet

1. The window says "Owner" as a role, with its place, and ADR 0179's
   pages say it (server and client tracks).
2. The hand-over: one owner-only method and its fact (server track).
3. The binding's rule and the confirming device (cloud track, with the
   account, #2569).
