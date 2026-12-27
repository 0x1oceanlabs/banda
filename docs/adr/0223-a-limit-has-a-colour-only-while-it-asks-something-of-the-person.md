---
status: accepted
date: 2026-12-27
---

# A limit has a colour only while it asks something of the Person

_It serves [what we build](../what-we-build.md), principle 4, and the
look's "colour only for calls" ([the Banda look](../design/README.md)). It
amends [ADR 0055](0055-the-limits-widget-has-looks-and-usage-counts-by-account.md),
decision 2 (no ring, the default look, the dot, when it warns) and
decision 3 (the popover's marks), and
[ADR 0216](0216-usage-is-one-page-and-knows-whose-it-is.md), decision 5
(the popover's foot)._

The bar's gauge said no share, only a colour, and the colour stayed for
days: yellow from 80% of a week that would last to its reset, and a dot
for an account that was out while another had room. Its popover said the
same thing in many places: four lines for four accounts no one is signed
in to, three red marks for one account that is out.

Roma asked on 2026-12-27 for an icon that fills, quiet, and chose from
mocks a ring and a popover with less in it; then, that it should say it is
the limits. ADR 0055 had dropped a ring because it showed the fullest
window of all accounts and said 100% while work could go on. That reason
went with the same ADR: the share is the best account's.

## Decision

1. **The default look is `ring`**: a ring that fills with the share spent,
   with a spark inside, AI's sign, as a bare ring reads as loading and a
   bolt is the composer's fast mode. Its line weighs
   what the icons beside it weigh. `icon` stays the gauge, and the other
   looks stay. A look the Person wrote in `harnesses.toml` is kept. The
   engine answers a ring as `icon` with `ring` beside it: a window from
   before it draws the gauge.
2. **A colour asks something of the Person**, in every look, the popover
   and the Usage page:
   - yellow: the limit is at `[limits] warn` or over, and at its pace runs
     out before it resets, by more than five points over even spending.
     With no known pace, by its share alone;
   - red: it is out. The bar and a Harness's heading are red only while no
     account of that Harness has room, and one with no limits, as an API
     key (`Limits.unlimited`), always has;
   - else none. An account that is out beside one with room is quiet, and
     says when it is back.
3. **The bar shows the Harness that asks the most,** then the fullest: one
   that runs out early is not hidden by a fuller one that lasts, nor is
   such a limit of one account by another of it. The dot
   is gone. On hover, a line for each Harness: its share, and when it
   resets or is back.
4. **The popover says each thing once.** A Harness with one account is one
   line. Accounts with no limit to show share a line for each reason.
   Which limit a line shows, and its pace, are a press away; a line that
   is yellow says when it runs out. The seven days' chart and the time of
   the last read are the page's and the opened line's. The Harness's
   Emblem is grey.

`[limits] warn` still says when an Arc is woken (#3449): that is by the
share alone, as an Agent may act before a Person needs to.
