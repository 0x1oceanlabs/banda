---
status: accepted
date: 2026-12-16
---

# Each Question of a Task is told of as it is asked

_It serves [what we build](../what-we-build.md), principle 9 (where the
work runs makes no difference: a Task calls its Person the same on every
device). It amends ADR 0011, decisions 2 and 3,
where a Thread's new call replaces its toast and its notification._

A Task may ask its Person several things at once: an Agent asks to run two
commands, or asks to decide one thing while a message waits for a yes. By
ADR 0011 a Task has one call. So the second Question was silent until the
first was answered, and was told of then, though it was asked long before.

Roma saw today's behaviour and the proposal side by side on 2026-12-16 and
decided: tell at once
([#3715](https://github.com/0x1oceanlabs/banda/issues/3715#issuecomment-7777484647)).
The price he accepted is two notices while both are open.

## Decisions

1. **Each Question that waits is a call of its own** (_decided_), named by
   its item, as `Stands.by` names the first. It is told of once, as it is
   asked. One that comes to the front as the first is answered is the same
   call, and is not told of again. One whose Task comes back from Later
   calls anew, as the first does.

2. **Each has a toast, a notice, a push and a place in the bell of its
   own**, beside the others of its Task. In the window each goes as its own
   Question is answered, and all go as the Person looks at the Task. Once
   answered, it leaves the bell as the Task is next told of.

3. **The machine's word names what calls** (`Tell.by`), so a window finds
   the Question it is about. A machine from before names none, and its
   word is of the Task's one call, as before.

4. **All else of a Task stays one**: its row, its Mark, the bar's count,
   and how it ended. A turn that failed behind a Question is told of once
   no Question waits.

## What it costs

A push cannot be taken back by the machine. So on a phone the notice of a
second Question stays after it is answered elsewhere, until it is tapped,
swiped away, or the Task next calls by anything but another Question
behind one that waits (`client/web/public/sw.js`).
