# Decisions

An ADR records one decision that is hard to undo, or that binds more than
one part. This page says when to write one, and lists every ADR by
subject, with whether it still binds.

## When to write one

Write an ADR for:

- a protocol, or a message between parts;
- a format kept on disk;
- a border: who may import, name or call whom;
- a right: what a Person, an Agent, an App or a machine may do;
- a rule that more than one part follows.

Everything else has its own place:

| What | Where it goes |
| --- | --- |
| A step of the work, or the order of the steps | The PR, and the plan's issue |
| How one part looks or behaves | The PR, the part's `README.md`, and its tests |
| Why a bug happened | The PR that fixes it |
| A plan | An issue |
| Evidence, with its source and limits | [`docs/research/`](../research/) |

A change that contradicts a **standing** ADR needs a new ADR first. The
new one names the decisions it changes, and its PR changes their rows
here.

## How to add one

1. Take the next free number. A number missing below is in an open PR,
   or was never merged: `gh pr list --search "docs(adr)"`. `ci` refuses
   two ADRs of one number, in the merge queue too. Of two open PRs with
   one number, the run of the one opened later says so and names the
   first free one ([`scripts/adrs.mjs`](../../scripts/adrs.mjs)):
   renumber yours then, its links with it. An older PR that adds its ADR
   late is only warned, so look again before you arm it.
2. Name which principle or story of
   [what we build](../what-we-build.md) it serves.
3. Add its row to the subject's table below, in the same PR.

An old ADR is not rewritten. Its row says what happened to it.

## The index

A row has one of four states:

- **standing**: it binds. The note names the decisions a later ADR
  changed, and what is not built yet.
- replaced: a later ADR took its place. Read that one.
- done: it recorded a step, or how one part looks or behaves, and that
  is built. The code and its tests say it now, and a change to it is an
  ordinary PR.
- proposed: Roma has not accepted it.

A session reads the standing ADRs of the subject it changes, and no
others.

### Kernel

The engine, its store, the contract, and where data lives.

| ADR | It says | State | Note |
| --- | --- | --- | --- |
| [0001](0001-one-engine-a-small-kernel-and-modules.md) | One engine owns the work; a small kernel and modules; windows only show | **standing** | changed by 0005, 0026 (5), 0003 (7), 0082 (3, 8), 0062 (modules become Apps), 0179 (8: a role in place of the owner) |
| [0002](0002-how-the-engine-writes-and-keeps-the-work.md) | How the engine writes and keeps the work | **standing** | decision 10 replaced by 0003; changed by 0082 (2), 0085 (6), 0003 (9), 0083 (1); 8 added to by 0171 (4); a source on every record by 0190 |
| [0014](0014-the-contract-is-written-once-in-rust.md) | The contract is written once, in Rust | **standing** | changed by 0082 (1, call renamed query), 0062 (3), 0170 (3); added to by 0183 (versions), 0190 (`Source` on `Event`) |
| [0171](0171-the-cli-is-drawn-from-the-methods-table-and-speaks-with-one-voice.md) | The CLI is drawn from the methods table, and speaks with one voice | **standing** | decision 4 changed by 0183 (the window calls strictly too); widens 0108 (3) to all of `banda`; adds to 0002 (8), 0014; plan #2412; decisions 1 to 7 built, the hand-written commands of 3 counted in a list that falls; `banda mcp` as its third face by 0173 |
| [0183](0183-two-bandas-of-different-versions-agree-or-say-which-to-update.md) | Two Bandas of different versions agree, or say which to update | **standing** | adds to 0014 and 0124, changes 0171 (4: the window calls strictly too); the previous Stable is understood; plan #2571 (P4-3); not built yet; 5 added to 2026-12-15 (#3048): a later word of a key may ask to wait behind one held |
| [0189](0189-the-kernel-gives-mechanisms-and-no-rule-of-the-product.md) | The kernel gives mechanisms, and no rule of the product | **standing** | adds to 0001 and 0062; the system layer under the kernel, six subsystems, a module by one name; built: this page only, the checks and the moves come by slices |
| [0190](0190-every-record-says-where-it-came-from.md) | Every record says where it came from | **standing** | adds to 0002 and 0014: a source on every event and receipt, set by the kernel; P3-3 of #2567; not built yet |
| [0026](0026-a-space-is-added-from-any-folder-as-a-project-is-in-t3-code.md) | A Space is added from any folder, as a project is in T3 Code | **standing** | Space renamed Project by 0069; lists follow kernel facts by 0127; decision 2 replaced by 0225 (the engine takes no Project up from a folder); Git URL (7) not built |
| [0225](0225-the-engine-takes-no-project-up-from-a-folder-by-itself.md) | The engine takes no Project up from a folder by itself | **standing** | ends 0026 (2), the move out of a folder's `.banda/` |
| [0046](0046-a-thread-starts-in-no-space-and-may-become-one.md) | A Thread starts in No Space, and may become a Space | **standing** | decision 2's grouping replaced by 0053; named No Project since 0069 |
| [0069](0069-a-space-is-called-a-project-and-the-person-archives-a-thread.md) | A Space is called a Project, and the Person archives a Thread | **standing** | decision 5 changed by 0096; Archive is a tab, not a shelf, by 0098 |
| [0086](0086-the-engine-is-the-machine-s-and-outlives-the-window.md) | The engine is the machine's, and outlives the window | **standing** | decision 1 amended by 0097; 3, 4 by 0136; 6 built in 0119; Windows login start not built; 3, 6: terminals outlive a restart in a holder, 0175; 6 amended 2026-12-10 (#2886): one drain door before every restart, built in the engine, its card in the bar not yet, and by 0215: a held Update cuts none, and 0222: three drains at most |

### Borders

Access, the fence, and how parts talk.

| ADR | It says | State | Note |
| --- | --- | --- | --- |
| [0032](0032-an-agent-sees-other-spaces-panes-when-its-person-lets-it.md) | An Agent sees other Spaces' Panes when its Person lets it | **standing** | decision 3 amended by 0062, 0065, 0151 (a terminal with a line typed); decision 4 replaced by 0082; sees_others fate open |
| [0151](0151-an-agent-opens-a-terminal-with-a-line-typed-and-the-enter-is-the-person-s.md) | An Agent opens a terminal with a line typed, and the Enter is the Person's | **standing** | amends 0032 decision 3; built: the engine's rule, the Pane, the brief |
| [0082](0082-parts-talk-in-four-kinds-of-message-and-every-hop-checks-access.md) | Parts talk in four kinds of message, and every hop checks access | **standing** | no home host or Person scope (0101); 11-14, 17 amended by 0124; also 0096, 0105, 0106; decision 7's `thread.new@1` is `new.task@1` by 0157; 15 amended by 0164 (machines share the network's log); 2, 5 get one exception by 0217 |
| [0217](0217-a-task-waits-on-what-an-installed-app-publishes.md) | A Task waits on what an installed App publishes | **standing** | one exception to 0082 (2, 5); accepted by Roma 2026-12-23; not built yet: #5316 |
| [0226](0226-a-task-waits-on-a-change-in-what-an-app-answers.md) | A Task waits on a change in what an App answers | **standing** | accepted by Roma 2026-12-27; adds to 0217; one more exception to 0082 (2); not built yet: #5626 |
| [0157](0157-an-intent-is-a-verb-of-banda-s-that-one-action-answers.md) | An intent is a verb of Banda's that one action answers | **standing** | carries out 0062 decision 6 and 0082 decision 7 for the page's acts (0087 B8, B8c); built: `new.task@1`, `run.command@1`, `show.file@1`, `banda act` by a verb, `Module.goesWith`; the Window's `files.stat` waits for #1441 |
| [0083](0083-banda-keeps-its-own-state-out-of-an-agents-reach-and-only-the-persons-gesture-acts-as-the-person.md) | Banda keeps its own state out of an Agent's reach, and only the Person's gesture acts as the Person | **standing** | decision 1 suspended by 0115 (fence off), and changed by 0144 (a new Thread's mode); 7 amended by 0123; 1, 6, 8 by 0124; 2, 3 changed by 0162 for a trusted Project; 6 amended by 0164 (a machine vouches until the Person key) |
| [0162](0162-an-agent-of-a-trusted-project-manages-as-its-person-does.md) | An Agent of a trusted Project manages as its Person does | **standing** | changes 0083 decisions 2, 3 for a trusted Project; step 1 built (`Manage` in a Project's modules and `projects.*`, not the machine's; `Trust`); 2, 3 not yet; #2273; 2 changed by 0179 (an Agent never has more than its Person's role); 5 (2026-12-10): an Agent sets its Person's Quiet where they trust its Project, amended 2026-12-18 (accepted by Roma): from a Task only they wrote to; 6–8 (2026-12-10): it renames and moves a Task there, by the method's right `Manage` (#2929) |
| [0179](0179-a-machine-has-members-and-a-role-says-what-each-may-do.md) | A machine has members, and a role says what each may do | **standing** | admin, member, viewer from a table the kernel keeps; a seventh right, `Administer`, for the machine; changes 0001 (8), 0162 (2), adds to 0164 (11); 22 (2026-12-10): the Person who set the machine up stays its admin; 18 (2026-12-11): the GitHub token and ssh agent follow the Harness account's rule, the machine's by default, and a turn says whose it runs on; 14 amended 2026-12-18 (accepted by Roma): `harnesses.update_account`, `set_start`, `set_models` ask `Administer`, narrowing 0104 decision 4; 14 amended again 2026-12-18 (as built under Roma's «Дверь в ядре», #4198): a key's class says who changes it, the owner's own the owner's alone; 16 (2026-12-17): a viewer reads no `.git` folder, watches no tab handed to a Person, and is told the Accounts by name; its plan is in #2567; 3 and 22 changed by 0192 (an owner, and its hand-over) |
| [0192](0192-a-role-has-one-name-everywhere-and-the-machine-keeps-it.md) | A role has one name everywhere, and the machine keeps it | **standing** | owner, admin, member, viewer in the organisation and on a machine; changes 0179 (3: a machine has an owner; 22: it may be handed over), adds to 0178 (5, which stands); built: this page only |
| [0084](0084-a-project-may-run-in-an-environment-of-its-own.md) | A Project may run in an environment of its own | **standing** | only step 1 built (the port, local adapter); boxes and isolation wait, by 0123 |
| [0145](0145-a-task-works-in-its-projects-folder-or-in-a-copy-of-its-own.md) | A Task works in its Project's folder, or in a Copy of its own | **standing** | carries out 0026 decision 8 and 0034 decision 11 for git; steps 1 to 4 built, but for `AGENTS.md`'s worktree rule, which waits for a real Harness tried in a Copy, and the Panes of #2097: a Copy is kept by its name, which is its ID (decision 7), and git's adapter is the git App's, given to the kernel by the engine, not a part of the platform's (decision 8); plain folders and undo are ADRs to come; decision 9 amended by 0150 |
| [0153](0153-edit-from-here-puts-a-copy-s-files-back.md) | Edit from here puts a Copy's files back | **standing** | amends 0027 decision 1 for a Task in a Copy; not built yet |
| [0115](0115-the-fence-is-off-until-it-is-designed-whole.md) | The fence is off until it is designed whole | **standing** | suspends 0083 decision 1 until a new ADR turns the fence on; decision 3 changed by 0144 |
| [0144](0144-a-new-task-starts-in-auto-where-the-fence-does-not-hold.md) | A new Task starts in Auto where the fence does not hold | **standing** | changes 0083 decision 1 (a new Thread's mode) and 0115 decision 3; Supervised stays on a Harness with no modes of its own; 1 changed by 0200 (by shield) |
| [0123](0123-the-door-comes-with-the-session-that-follows-the-person-and-isolating-agents-waits.md) | The door comes with the session that follows the Person, and isolating Agents waits | **standing** | decisions 2, 4 amended by 0124 |

### Machines

Several machines, their doors, and what one draws of another.

| ADR | It says | State | Note |
| --- | --- | --- | --- |
| [0081](0081-banda-runs-on-several-machines-and-banda-cloud-only-connects-them.md) | Banda runs on several machines, and Banda Cloud only connects them | **standing** | 1, 9, 12 amended by 0101; 2-5, 8 by 0124; 12 by 0095; Cloud not built; 2 amended by 0164 (one PersonId, the network's); 4 made exact by 0177; 3 amended by 0178 (a token pairs a device once); 7, 9, 14, 15 changed by 0180 (no service is offered for others to run); its sealed backups are 0184's file; 9's open question closed and 14 amended 2026-12-14 (the account's machine: Hono on Hetzner in Ashburn, PlanetScale's Postgres in us-east-1, only Roma deploys) |
| [0095](0095-a-machine-names-itself-a-name-and-an-icon-and-no-colour.md) | A machine names itself: a name and an icon, and no colour | **standing** | decisions 1, 2, 9 amended by 0097; 7 by 0105, 0106 |
| [0090](0090-banda-runs-on-windows.md) | Banda runs on Windows | **standing** | accepted 2026-12-15 as built; steps 0–6 built (#694–#1909); 3, 5, 6, 8, 9, 10 as built, its "Where it stands" says how; 6 changed by 0144; 5's tray by 0136; release as 0092 asks; terminals, servers, look, detached engine, signing, winget, arm64 not built |
| [0097](0097-a-machine-stays-awake-while-its-agents-work-and-says-its-battery.md) | A machine stays awake while its Agents work, and says its battery | **standing** | a third reason, by hand, 2026-12-17 (#3074) |
| [0101](0101-machines-are-peers-and-there-is-no-home-host.md) | Machines are peers, and there is no home host | **standing** | decision 7 amended by 0105 and 0106; 6 by 0120; 5 reworded by 0127; 2 (E5) by 0146; sync unbuilt |
| [0105](0105-honest-when-away-what-the-person-sees-while-a-machine-is-away-and-what-may-wait-for-it.md) | Honest when away: what the Person sees while a machine is away, and what may wait for it | **standing** | decisions 3, 5 amended by 0124; H5e rule amended by 0106 |
| [0106](0106-another-machine-s-panes-run-on-its-engine-and-this-device-only-draws-them.md) | Another machine's Panes run on its engine, and this device only draws them | **standing** | law 6 widened by 0124; decisions 3 and 9 amended by 0120; 4's close kept while away by 0182; decision 7 amended by 0203 |
| [0116](0116-a-thread-moves-to-a-project-on-another-machine-and-the-device-carries-it.md) | A Thread moves to a Project on another machine, and the device carries it | **standing** | decisions 3, 4 and call 5 amended by 0125: the engines carry and wait; decision 8 amended by 0150; 4: a trusted Agent moves a Task, by 0162 (7) |
| [0125](0125-the-engines-carry-a-task-s-move-and-the-window-may-close.md) | The engines carry a Task's move, and the window may close | **standing** | SE11; amends 0116 (3, 4, call 5), 0101 and 0124 decision 6; code follows in three steps |
| [0150](0150-a-moved-task-s-room-goes-along.md) | A moved Task's room goes along: its Copy, the Panes beside it, its Harness's session | **standing** | SE13; amends 0116 (8), 0145 (9) and 0125 (step 3); steps 1 and 3 built (#2142, #2169), step 2, the Panes, next |
| [0120](0120-what-stage-2-left-for-another-machine-goes-by-the-roads-it-built.md) | What stage 2 left for another machine goes by the roads it built | **standing** | built, steps 1 to 11; decision 5 changed by 0213 (Usage across machines); its address rule by 0221 |
| [0213](0213-usage-counts-across-machines.md) | Usage counts across machines | **standing** | changes 0120 (5), adds to 0043 (6); decision 2 changed by 0221 (what joins two readings) |
| [0216](0216-usage-is-one-page-and-knows-whose-it-is.md) | Usage is one page, and knows whose it is | **standing** | replaces 0055 (4; 3's rows and foot), amends 0043 (6), adds to 0213; built; decision 5's foot amended by 0223 |
| [0223](0223-a-limit-has-a-colour-only-while-it-asks-something-of-the-person.md) | A limit has a colour only while it asks something of the Person | **standing** | amends 0055 (2, 3) and 0216 (5); built |
| [0142](0142-a-link-from-another-machine-s-pane-opens-in-banda-s-browser-on-this-device.md) | A link to another machine's own address opens in Banda's browser, as a tab of that machine | proposed | rewritten 2026-12-02 by ADR 0132's road (a machine's tab, no forward into a device's tab); amends 0120 decision 2 once built; nothing built |
| [0124](0124-every-client-reaches-every-machine-by-one-road-at-its-door-by-its-own-key.md) | Every client reaches every machine by one road: at its door, by its own key | **standing** | built through SE5; old ssh road stays until every machine has the door; decisions 4, 6 amended by 0152; decision 6 by 0164 (no handed machines); `host-doors.json` and a door's `host-keys.json` go to the engine, amended 2026-12-12 (#3045) |
| [0152](0152-a-device-joins-a-machine-by-asking-at-its-door-and-an-invitation-carries-the-door.md) | A device joins a machine by asking at its door, and an invitation carries the door | **standing** | amends 0124 decisions 4 and 6: a desktop asks at a door as a browser does, an invitation is a link with the host key, the engine may serve its own door on the tailnet; built: the invitation in the engine and the contract's client (J1), a desktop that asks at a door and reaches a machine there with no ssh (J2), the Invite dialog and its QR code (J3), and the engine serving its own door (J5); its plan is #2166, amended by 0164 decision 7 (no handed machines); 2, 6 amended 2026-12-12 (#3045): a machine joined at its door or by a relay is the engine's, with its roads |
| [0164](0164-the-person-s-machines-and-devices-are-one-network-kept-in-a-signed-log-on-every-machine.md) | The Person's machines and devices are one network, kept in a signed log on every machine | **standing** | amends 0083 (6), 0082 (15), 0081 (2), 0124 and 0152 (6); nothing built; its plan is #2313; 11 added to by 0179 (`Administer`); decision 3's entries added to by 0174 (`logins`) and 0181 (`quiet`); 3, 8 amended 2026-12-12 (#3045): `doors` says the relay, the engine is a desktop's route part; 5, 7 amended 2026-12-12 (#3039): a window paired again by its main counts at its machine alone, a removed key is refused by any ID |
| [0178](0178-banda-s-account-signs-a-person-in-and-a-machine-bound-to-it-lets-their-devices-in.md) | Banda's account signs a Person in, and a machine bound to it lets their devices in | **standing** | amends 0081 decision 3 (a token, bound by DPoP, pairs a device once on a machine bound to its issuer; it opens no session); Bind turns on the issuer, the directory and Banda's relay; Better Auth at `auth.banda.so`, and no team's own, by 0180 (decision 1); 3 amended by 0184 (a machine asks `api` for a link to put its sealed backup); 1, 3, 4, 6, 7 changed by 0195 (sign-in by Google, Apple or a passkey, and a new device confirmed by one already in, by default); 3, 7 amended 2026-12-21 (#3041: a machine tells the relay's check its network's keys, and `api` still hears of no device); nothing built; its plan is in #2569 |
| [0180](0180-banda-s-code-is-open-and-banda-cloud-is-banda-s-own-with-one-account.md) | Banda's code is open, and Banda Cloud is Banda's own, with one account | **standing** | changes 0081 (7, 9, 14, 15), 0177 (3, 6), 0178 (1) and what we build's principle 6: the cloud's code is closed and in a private repository, one issuer, the addresses stay plain settings, nothing paid is built; track `cloud` #2569 |
| [0195](0195-a-person-signs-in-by-google-apple-or-a-passkey-and-a-device-already-in-lets-a-new-one-in.md) | A Person signs in by Google, Apple or a passkey, and a device already in lets a new one in | **standing** | changes 0178 (1, 3, 4, 6, 7): a device with the account's token is confirmed by a device already in, by default, once for a Person's network; no code signs in, it proves a passkey account's address; a bound machine gives a lost passkey back; Apple waits for the Developer account; nothing built; track `cloud` #2569, the security line #3511 |
| [0166](0166-an-agent-writes-to-any-task-of-its-person-by-one-road-on-every-machine.md) | An Agent writes to any Task of its Person, by one road on every machine | **standing** | widens 0019; carries out 0162 (2) for writing; amends 0082 (15); 5's `later(on:)` replaced by `wait` (0168); slices 1 and 3 and 11 (what was sent, in the sender's Task) built; 6 amended by 0182 (a machine's own word); 10 decided by 0185 (Arc); 3 amended 2026-12-14 (#3035): a watch is kept only for a Project trusted |
| [0177](0177-a-machine-is-dialled-by-its-host-key-through-a-relay.md) | A machine is dialled by its host key, through a relay | **standing** | makes 0081 decision 4 exact for `direct` and `relay`: iroh, the host key as address, a relay of our own at `relay.banda.so`, a page that dials in WebAssembly; 3, 6 changed by 0180 (a team's own relay is not offered); built: the engine answers at its key, main dials (C1); track `cloud` #2569; 4, 8 amended 2026-12-12 (#3045): the desktop's engine makes the go, main keeps the key; 6 amended 2026-12-21 (#3041): the network vouches for its keys at the relay, and only a first machine is listed by hand; 4, 5 and 6 extended by 0214 for a first pairing by invitation; 6 amended 2026-12-22 (#5168): a machine names its members' devices too |
| [0214](0214-an-invitation-lets-a-new-device-reach-a-machine-through-the-relay.md) | An invitation lets a new device reach a machine through the relay | **standing** | extends 0177 (4, 5, 6) before the account: an invitation gives a temporary relay key, and only the door pairs the device; amended 2026-12-22 (#5168): a member's invitation too; 1 to 5 built (#5036, #5065, #5068), including the phone's dial (#4960); `relay.banda.so` still on the stock relay; track `cloud` #2569 |

### Apps

Apps, their manifests, and the SDK.

| ADR | It says | State | Note |
| --- | --- | --- | --- |
| [0022](0022-a-module-declares-itself-in-its-code-and-a-short-module-toml.md) | A module declares itself in its code and a short module.toml | **standing** | module.toml became app.toml by 0062; changed by 0082 (1), 0071 (3), 0085 (1, 5) |
| [0062](0062-banda-is-a-kernel-a-platform-and-apps-built-on-one-sdk.md) | Banda is a kernel, a platform and Apps built on one SDK | **standing** | decisions 9, 13, 17, 18 amended by 0101; 4 and 14 by 0126 (proposed) |
| [0085](0085-apps-are-disposable-and-their-data-is-durable.md) | Apps are disposable, and their data is durable | **standing** | only decision 8 built; decision 12 (rename to threads) replaced by 0138, decision 2 amended by it; export, purge and move not built; 11 made exact by 0184 (the file, sealed by the Person's keys) |
| [0184](0184-a-project-s-backup-and-its-move-are-one-file-sealed-by-the-person-s-keys.md) | A Project's backup and its move are one file, sealed by the Person's keys | **standing** | makes 0085 (11) exact and gives 0081's sealed backups their file; by Project first, sealed with age to the Person's devices and a recovery phrase, each device by a second X25519 key for the seal alone (5 amended), no Harness sign-ins, and the machine puts its file into Cloud itself (Roma, 2026-12-11); amends 0178 (3); 2 made exact as the folder was built (snapshot commits, stashes, what stays out), and on 2026-12-27 (what an App keeps for one machine); the file of a Project with its folder, opened by the phrase or a device's key, built; Copies and the window's screens not yet; #2949 |
| [0138](0138-the-app-stays-agents-and-what-a-person-gives-an-agent-is-a-task.md) | The App stays `agents`, and what a Person gives an Agent is a Task | **standing** | replaces 0085 decision 12, amends its decision 2; built: the words a Person and an Agent read, methods, Pane kinds, actions and the tools' fields; the other fields, events and types keep `thread` (step 3 closed 2026-12-01); decision 5 amended: no second names between machines |
| [0126](0126-an-app-an-agent-writes-is-a-folder-and-a-worker-runs-it.md) | An App an Agent writes is a folder, and a worker runs it | proposed | amends 0062 decision 4 once accepted; apps.install already in code |
| [0139](0139-an-app-s-screen-is-read-by-an-agent-as-its-person-reads-it.md) | An App's screen is read by an Agent as its Person reads it | **standing** | amends 0126 decision 8: a tool of each App, `<app>_screen`, answers a view as text with each control's tool (built); `confirm` as the author's option and what a Person looks at are not built |
| [0147](0147-an-app-from-a-folder-is-app-api-1-and-grows-to-banda-s-own-apps-a-need-at-a-time.md) | An App from a folder is App API 1, and it grows to Banda's own Apps a need at a time | proposed | accepts 0126 once accepted; steps 2 to 4 of its plan built (the goldens' check, events declared, `scope`), the rest by what asks |
| [0148](0148-an-app-comes-from-a-git-repository-and-a-site-or-an-mcp-server-is-a-part-of-it.md) | An App comes from a git repository, and a site or an MCP server is a part of it | proposed | carries out 0062 decisions 9 to 11 as parts of one manifest; builds on 0126 and 0147 (proposed); decisions 1 to 4 built (git install, settings, the site Pane), and of 5 a server by `command` with its tools; `url`, `per`, `--mcp` and the page not |

### Agents

Threads, turns, Harnesses, accounts, and what an Agent may do.

| ADR | It says | State | Note |
| --- | --- | --- | --- |
| [0003](0003-claude-code-and-codex-in-a-thread.md) | Claude Code and Codex in a Thread | **standing** | changed by 0004, 0043 (4), 0103 (6), 0006, 0083 (9, 10), 0082 (11), 0170 (8), 0200 (9, 10) |
| [0004](0004-signing-in-to-a-harness-in-the-ways-it-offers.md) | Signing in to a Harness in the ways it offers | **standing** | decision 5 changed by 0043; key accounts added by 0078; decision 2 was temporary |
| [0006](0006-a-thread-is-a-session-with-no-agent-to-manage.md) | A Thread is a session, with no Agent to manage | **standing** | decision 1 replaced by 0078; changed by 0102 (2), 0083 (3) |
| [0012](0012-the-banda-skill-is-a-module-that-grows-by-topics.md) | The Banda skill is a module that grows by topics | **standing** | MCP hand-over of the core changed by 0037 decision 7 |
| [0018](0018-a-turns-life-is-one-state-machine.md) | A turn's life is one state machine | done | built as rules::next and one writer in the agents engine; decision 4 amended 2026-12-10 (#2886): a turn a restart cut goes on once, renewed after sustained work (#5257, 2026-12-23) |
| [0170](0170-a-person-always-reaches-the-agent-and-the-engine-says-what-a-message-does.md) | A Person always reaches the Agent, and the engine says what a message does | **standing** | amends 0014 (3), adds to 0003 (8); plan #2376, step 1 is #2377 |
| [0019](0019-an-agent-works-with-threads-as-a-person-does.md) | An Agent works with Threads as a Person does | **standing** | changed by 0037 (3), 0083 (2), 0032, 0109 (5); 0062 gateway for 1 not built; 1, 3 added to by 0173 |
| [0173](0173-banda-mcp-is-the-methods-table-s-third-face-and-lists-an-agent-s-hot-verbs.md) | `banda mcp` is the methods table's third face, and lists an Agent's hot verbs | **standing** | builds on 0171; adds to 0019 (1, 3), 0165 (4); one more key of 0083's only the Person changes; plan #2418; decisions 2 to 8 built, 4 by a line's `seldom`; 2 changed by 0219 (one word for a hint: `harmless`); 2's `idempotentHint` struck by Roma on 2026-12-07, as a receipt is by request and MCP's hint is by arguments; the rest not |
| [0219](0219-a-tool-that-does-no-harm-says-so.md) | A tool that does no harm says so | **standing** | changes 0173 (2); by Roma's answer of 2026-12-24; built: `ask` and `plan` |
| [0027](0027-a-thread-is-edited-from-a-message-and-forked-from-a-reply-as-in-t3-code.md) | A Thread is edited from a message and forked from a reply, as in T3 Code | **standing** | decisions 1, 3, 4 amended by 0103 for sub-agents; 1's "files are not put back" by 0153 for a Task in a Copy |
| [0209](0209-a-side-chat-knows-its-task-and-the-task-hears-none-of-it.md) | A side chat knows its Task, and the Task hears none of it | **standing** | Roma's three answers of 2026-12-21 amend 0034 (10). #4909 covers the tab, `/side`, live Questions and moves between Projects and machines (#5015, #5026). |
| [0037](0037-an-agent-shows-a-visual-in-its-thread-as-in-t3-code.md) | An Agent shows a Visual in its Thread, as in T3 Code | **standing** | decision 8's app://files moved to Files by 0073; decision 6's dialog replaced by 0193's Quick Look; decision 7's brief goes as a system prompt where a Harness takes one, and is made of the core, by 0165 |
| [0040](0040-the-harnesses-are-the-machine-s-and-the-threads-are-a-space-s.md) | The Harnesses are the machine's, and the Threads are a Space's | **standing** | decisions 1, 3 amended by 0082; decision 6 by 0084 |
| [0057](0057-an-agent-says-what-its-done-toast-tells.md) | An Agent says what its Done toast tells | **standing** |  |
| [0163](0163-a-task-has-a-plan-its-agent-keeps-and-its-person-sees-beside-it.md) | A Task has a Plan its Agent keeps, and its Person sees beside it | **standing** | the tool `plan`, the details card's first section and the count on its button and the sidebar's row's count built; a pass on real work not yet; section cards amended by 0206 |
| [0165](0165-banda-tells-an-agent-of-itself-as-its-session-starts-and-the-person-s-words-follow.md) | Banda tells an Agent of itself as its session starts, and the Person's words follow | **standing** | takes 0156 decision 5's road (ACP `systemPrompt`); the brief of 0037 decision 7 made of the core; a first form of 0156 decision 9 as a setting; nothing built; only the Person writes 4's words, by 0173 (8); 5 amended 2026-12-27 (the words a Project came with wait for its Person) |
| [0059](0059-banda-carries-the-adapters-and-the-person-brings-the-agents.md) | Banda carries the adapters, and the Person brings the Agents | **standing** | decision 1 amended at 0062 step S1; 0084 adds the case of a box; 5, 6 replaced and 4 amended by 0140 |
| [0074](0074-the-person-snoozes-a-thread-until-a-time-or-until-it-is-done.md) | The Person snoozes a Thread until a time, or until it is done | **standing** | Snooze is Later, a tab, by 0098 (decisions 1, 6); decision 2 changed by 0096; 10, 11 by 0159 (a Later on a fact) |
| [0077](0077-the-person-names-a-thread-and-its-harness-s-small-model-suggests-the-name.md) | The Person names a Thread, and its Harness's small model suggests the name | **standing** | decision 2 amended by 0118, and by 0162 (6): a trusted Agent renames; 5 and 6 changed by 0087; seen moved by 0096 |
| [0078](0078-a-thread-moves-between-accounts-and-harnesses-and-keeps-its-history.md) | A Thread moves between accounts and Harnesses, and keeps its history | **standing** | decisions 8, 9 replaced and 6, 10 amended by 0093; 4, 5 amended by 0103 |
| [0203](0203-settings-groups-machines-by-agent.md) | Settings groups machines by Agent | **standing** | amends 0093 decision 9 and 0106 decision 7 |
| [0093](0093-an-account-has-an-emblem-the-person-picks-and-a-new-thread-has-a-fallback-account.md) | An account has an emblem the Person picks, and a new Thread has a fallback account | **standing** | replaces 0078 decisions 8, 9; extended to the CLI by 0104; decision 9 amended by 0203 |
| [0096](0096-seen-and-archive-are-thread-data-on-its-host.md) | Seen and archive are Thread data on its host | **standing** | decisions 4 and 8 changed in place on 2026-11-09; 5: a trusted Agent archives, by 0162; 9: the window's move is done and gone (#978) |
| [0103](0103-a-harness-s-sub-agents-work-in-their-thread-and-a-crew-shows-beside-it.md) | A Harness's sub-agents work in their Thread, and a Crew shows beside it | **standing** | built; Banda only shows sub-agents and Crews, stops none (amended inside) |
| [0104](0104-agents-manage-accounts-through-the-engines-account-contract.md) | Agents manage Accounts through the engine's Account contract | **standing** | decision 4 and Delivery amended by 0108; decision 4 narrowed by 0179's amendment of 2026-12-18 (accepted by Roma); 4 as built 2026-12-18: `settings.set` of `[start]`'s account and fallback asks what `set_start` asks (#4198); discovery extended by 0176 (Omarchy) |
| [0176](0176-omarchy-s-installed-harnesses-and-accounts-are-discovered.md) | Omarchy's installed Harnesses and Accounts are discovered | **standing** | decisions 1, 2, 5 amended by 0158 (not used in place); built; account IDs and the [omarchy] settings keys are kept on disk |
| [0108](0108-an-account-has-one-door-on-its-own-machine.md) | An Account has one door, on its own machine | **standing** | amends 0104 decision 4; built as accounts/ in harnesses; 3 widened by 0171 |
| [0109](0109-banda-sets-no-limits-on-agents-and-a-person-s-stop-always-ends.md) | Banda sets no limits on Agents, and a Person's Stop always ends | **standing** | decision 4, the Stop that ends after a minute, not built yet |
| [0118](0118-a-new-thread-is-named-once-after-its-first-turn.md) | A new Thread is named once, after its first turn | done | amends 0077 decision 2 |
| [0122](0122-an-agent-knows-which-machine-its-person-writes-from.md) | An Agent knows which machine its Person writes from | **standing** |  |
| [0140](0140-a-harness-is-set-up-in-steps-the-engine-runs-in-one-sheet.md) | A Harness is set up in steps the engine runs, in one sheet | **standing** | replaces 0059 decisions 5, 6, amends 4; 6, 7, 8 amended 2026-12-14 (#3369, #3378): a calm sheet and row, Details closed |
| [0156](0156-memory-is-the-person-s-in-files-and-the-agent-stays-unnamed.md) | Memory is the Person's, in files, and the Agent stays unnamed | **standing** | keeps 0006 decision 4; touches 0032, 0046, 0078; nothing built; machines, pruning and the frontmatter left open; decision 5's road and a first form of 9 taken by 0165 |
| [0158](0158-an-account-is-a-login-banda-knows-in-a-folder-banda-keeps.md) | An Account is a login Banda knows, in a folder Banda keeps | **standing** | amends 0176 (Omarchy) decisions 1, 2, 5 and 0141's folders; keeps 0104, 0108; step 1 built; decision 5 amended by 0167 (the picker names logins of other machines) |
| [0167](0167-a-login-is-the-person-s-on-every-machine-and-one-module-answers-for-accounts.md) | A login is the Person's on every machine, and one module answers for Accounts | **standing** | builds on 0158, amends its decision 5; the carrier of a login is 0174; nothing built; its plan is #2363 |
| [0174](0174-a-machine-says-its-logins-in-the-network-s-log.md) | A machine says its logins in the network's log | **standing** | decides 0167's carrier of a login; adds an entry to 0164's log; nothing built; step 6 of #2363 |
| [0186](0186-an-account-is-signed-in-by-one-door-and-its-entry-is-written-by-its-module.md) | An Account is signed in by one door, and its entry's keys are its module's | **standing** | builds on 0167; amends 0108 decision 5 (the ways to sign in); nothing built |
| [0221](0221-limits-are-joined-by-a-subscription-known-from-the-sign-in.md) | Limits are joined by a subscription known from the sign-in, never by an address | **standing** | changes 0213 (2) and 0120 (5), the address that joins two readings, which came with 0055 (1); keeps 0203 (3); built |
| [0181](0181-quiet-is-the-person-s-on-every-machine-said-in-the-network-s-log.md) | Quiet is the Person's on every machine, said in the network's log | **standing** | adds an entry `quiet` to 0164's log; makes 0098's decision 21 and 0099's decision 7 the Person's across machines; amends 0056 (1); built: the entry, `network.quiet`, the engine's pushes held, the window and tabs on it (#2745); an Agent sets its Person's by 0162 (5) |
| [0182](0182-a-machine-says-a-word-of-its-own-on-the-road-between-machines-by-its-proved-key.md) | A machine says a word of its own on the road between machines, by its proved key | **standing** | amends 0166 (6) and 0106 (4, the close kept while away); nothing built; P1-8b (#2751); 2 amended 2026-12-17 (#2897): the Panes a machine said stand here are kept until it is removed |
| [0185](0185-arc-is-a-kind-of-task-one-made-at-once-more-by-the-persons-gesture-free-as-any-trusted-agent.md) | Arc is a kind of Task: one made at once, more by the Person's gesture, free as any trusted Agent | **standing** | decides 0166 (10); 4's memory made exact on 2026-12-15 (`memory/arcs/<arc>/`, in the Project's data, #2748); its window and phone (fork 8) come as an amendment with #2742; slice A (`tasks` with `waits`) built; the kind, the wake and the window not yet; 2, 3, 4 and forks 1b, 8 amended by 0187 (one main Arc, the window and the phone); #2748; 5, 6 and 8 amended by 0207 (the Arc reads the Tasks it hears; `[arc] tells`); 7 and slice 2 amended by 0220 (an Arc is told only while it subscribed); its 2, 3 and 4 bind as first written since 0227, not built yet |
| [0187](0187-a-person-has-one-main-arc-and-the-arcs-under-it-are-one-folder-of-chats.md) | A Person has one main Arc, and the Arcs under it are one folder of chats | **standing** | amends 0185 (2, 3, 4; decides its forks 1b and 8); the main Arc and its election built; decision 1 says since 2026-12-13 that of two mains met the lower ID stays (central, #3206); 3 amended by 0220 (whom a fact wakes); #2742, #2748; 1 to 7 replaced by 0227 (no main Arc, no election; not built yet), of 8 the folder's sum; 8's rest and 9 stand |
| [0191](0191-a-question-says-what-it-is-about-outlives-its-turn-and-is-shown-by-reference.md) | A Question says what it is about, outlives its turn, and is shown by reference | **standing** | adds to 0058 (6); 0185 (5) stands: an Arc answers none; slice 1 (the record, `agents.ask`, the card) is #3409; an Arc reading and showing one comes with #2748 |
| [0207](0207-an-arc-reads-what-its-tasks-do-and-tells-by-itself-only-what-its-person-chose.md) | An Arc reads what its Tasks do, and tells by itself only what its Person chose | **standing** | decision 3 amended by 0208; accepted by Roma 2026-12-20; amends 0185 (5: an Arc reads the Tasks of the Projects it hears; 6 and 8: `[arc] tells`, what needs me by default); Roma chose B on #4582; not built yet: #4631 (read), #4630 (`[arc] tells`), #4632 (the skill); #2748 |
| [0208](0208-an-arc-starts-tasks-in-the-projects-it-hears-and-hears-the-end-of-one-whose-question-it-brought.md) | An Arc starts Tasks in the Projects it hears, and hears the end of one whose Question it brought | **standing** | Roma's two answers of 2026-12-21; amends 0185 (5) and 0207 (3: the engine sets the Arc's wait as a Question it brought is answered); not built yet: #4670 (start), #4673 (the wait); #2748 |
| [0220](0220-an-arc-is-told-of-other-tasks-only-while-it-asked-to-be.md) | An Arc is told of other Tasks only while it asked to be | **standing** | accepted by Roma 2026-12-25; amends 0185 (7, slice 2) and 0187 (3), with one exception to 0168 (1); not built yet: #5372; #2748; 3 replaced by 0227 (the first Arc has `person` from its start; not built yet) |
| [0224](0224-an-arcs-goals-are-documents-to-come-back-to.md) | An Arc's goals are documents to come back to | **standing** | by Roma's word of 2026-12-27; adds to 0185 (4); leaves 0163 as it is; not built yet: #5615; #2748 |
| [0227](0227-every-arc-is-equal-and-the-person-makes-and-places-them.md) | Every Arc is equal, and the Person makes and places them | **standing** | accepted by Roma 2026-12-28, to be built after Banda UI; amends 0187 (1 to 8), 0220 (3) and brings back 0185 (2 to 4); not built yet; #2748 |
| [0200](0200-a-task-runs-in-its-agents-own-modes-by-the-agents-own-names.md) | A Task runs in its Agent's own modes, by the Agent's own names | **standing** | changes 0003 (9, 10) and 0144 (1); accepted by Roma 2026-12-17 (#3818); not built yet |

### The Thread

The Thread's Pane and the Message box, as the Person sees them.

| ADR | It says | State | Note |
| --- | --- | --- | --- |
| [0010](0010-the-thread-pane-reads-as-t3-codes.md) | The Thread Pane reads as T3 Code's | done | decision 5 replaced by 0058; 8 amended by 0094; edit and fork came with 0027 |
| [0015](0015-the-composer-is-a-prompt-editor-as-in-t3-code.md) | The composer is a prompt editor, as in T3 Code | done | its look changed by 0031 |
| [0031](0031-the-composer-is-a-quiet-card-as-in-t3-code.md) | The composer is a quiet card, as in T3 Code | done | decisions 3, 6 since changed by 0114; Ultracode label by 0103 |
| [0051](0051-thread-web-links-open-in-banda.md) | A Thread's web links open in Banda | done |  |
| [0058](0058-the-thread-reads-as-a-quiet-document.md) | The Thread reads as a quiet document | done | decisions 4 and 8 amended by 0103; 6, first point, replaced by 0199 in the new window; 1's sizes and 2's wide prose amended by 0228 |
| [0063](0063-paths-notes-and-a-right-click-work-in-the-thread.md) | Paths, notes and a right click work in the Thread | done | decision 6 Run amended by 0106 |
| [0091](0091-the-thread-is-built-from-entries-and-lines-each-in-a-file-of-its-own.md) | The Thread is built from entries and lines, each in a file of its own | done | code layout of the Thread Pane: entries, lines, context; a border test holds it |
| [0094](0094-a-thread-opens-where-what-the-person-has-not-seen-begins.md) | A Thread opens where what the Person has not seen begins | done | three scroll rules, each held by a window test |
| [0114](0114-a-new-thread-says-whom-it-writes-to-and-where-and-the-message-box-says-who-and-how.md) | A new Thread says whom it writes to and where, and the Message box says who and how | done | start phrase, who and how pickers, agents.toml [models]; amends 0031 decisions 3, 6 |
| [0193](0193-what-a-reply-shows-is-looked-at-in-quick-look-and-kept-as-a-pane.md) | What a reply shows is looked at in Quick Look and kept as a Pane | **standing** | amends 0037 (6), adds to 0073 (7); nothing built (#3467) |
| [0199](0199-in-the-new-window-a-question-stands-in-the-chat-and-a-line-over-the-composer-counts-them.md) | In the new window a Question stands in the chat, and a line over the composer counts them | **standing** | replaces 0058 (6), first point, for the new window; the docked place goes with the old one (#2742); #3805; 0210 amends decision 2 |
| [0210](0210-the-line-goes-straight-to-a-question-that-waits-alone.md) | The line goes straight to a Question that waits alone | **standing** | amends 0199 (2) in the new window |

### The window

The Tiling, the sidebar, the bar, the menu, the keys, Settings, and the client.

| ADR | It says | State | Note |
| --- | --- | --- | --- |
| [0005](0005-a-hackable-tiling-workspace.md) | A hackable tiling workspace: one list of actions, calm tiles, modules on an open contract | **standing** | changed by 0025 (3, 5), 0026 (6), 0098 (8), 0024 (9), 0068 (10), 0062 (12, 13) |
| [0008](0008-the-sidebar-is-arranged-by-a-file.md) | The sidebar is arranged by a file: presets, defaults, and the Person's own keys | **standing** | sidebar.toml stays; rows, states, presets (4, 5) replaced by 0098; view menu moved by 0067 |
| [0009](0009-banda-sounds-when-the-work-calls.md) | Banda sounds when the work calls for its Person | done | played by the notifications module since 0056 |
| [0011](0011-banda-calls-its-person-where-they-look.md) | Banda calls its Person where they look | **standing** | changed by 0087, 0096 (1), 0048, 0056 (2), 0086 (3, 6), 0079 (5), 0198 (2, 3); a terminal calls by it too, 0161 |
| [0016](0016-settings-is-a-window-that-edits-the-files.md) | Settings is a Pane that edits the files | **standing** | built as a Pane; decision 5 changed by 0083; start defaults moved by 0040; decisions 3, 4, 6, 8 changed by 0149 |
| [0149](0149-settings-show-what-a-person-changes-and-the-files-keep-the-rest.md) | Settings show what a Person changes, and the files keep the rest | **standing** | changes 0016 decisions 3, 4, 8 and 0100 decision 6; built whole (steps 1–4), and tidied by the settings refactor (#2296) |
| [0017](0017-alt-space-opens-the-banda-menu.md) | Alt+Space opens the Banda menu: one place to find and run everything | done | decision 3 changed by 0067 and 0098; sources (step 5) built by 0022 |
| [0020](0020-the-windows-main-process-is-written-in-effect.md) | The window's main process is written in Effect | **standing** | its rules are in AGENTS.md; bridge table added by 0028 |
| [0024](0024-the-bar-is-quiet-and-modules-put-widgets-on-its-right.md) | The bar is quiet, and modules put widgets on its right | **standing** | changed by 0043 (4, 5.2), 0044 (5.3), 0064 (4), 0087 (3), 0035 (middle), 0076 (5.4) |
| [0025](0025-the-workspaces-live-in-the-engine-and-the-mouse-works-them-as-niris.md) | The workspaces live in the engine, and the mouse works them as niri's | **standing** | changed by 0062, 0101 (1), 0065 (columns), 0079, 0102 (flow), 0052, 0054 (overview). 0188 keeps the engine arrangement and retires the Strip and its gestures (#5010) |
| [0028](0028-the-desktop-bridge-is-one-table.md) | The desktop bridge is one table | **standing** | decisions 1, 4 changed by 0089: the table lives in client/desktop |
| [0035](0035-the-bar-s-middle-counts-who-waits-and-who-works.md) | The bar's middle counts who waits and who works | done | decision 3's order changed by 0087; now the bar widget sidebar.counts |
| [0048](0048-the-toasts-are-sonner-s-and-a-bell-shows-the-last-ones-again.md) | The toasts are Sonner's, and a bell shows the last ones again | done | decision 2 dropped and telling moved to the notifications module by 0056; 4: a terminal toasts too, 0161; 3 amended 2026-12-19 (Roma): one bell on the Bar, the Window's, holds Quiet and the last notices (#4436) |
| [0053](0053-no-space-threads-follow-the-sidebar-preset.md) | No Space Threads follow the sidebar preset | done | changed 0046 decision 2; No Space is called No Project since 0069 |
| [0054](0054-the-selected-pane-keeps-its-frame-through-the-overview-zoom.md) | The selected Pane keeps its frame through the overview zoom | done | Changed 0025 decision 7. The Strip zoom retired with the old overview (0188, #5010) |
| [0056](0056-the-notifications-module-tells-the-person.md) | The notifications module tells the Person | **standing** | decision 1: who is told moves to the host per 0062 and 0081, step by step (P1-6); the engine holds its pushes in Quiet per 0181 |
| [0196](0196-who-is-told-of-a-call-and-on-which-device-is-decided-on-the-machine.md) | Who is told of a call, and on which device, is decided on the machine | **standing** | amends 0056 (1) and 0124 (10): the agents module says what calls, the `notifications` engine part decides for each device, the window keeps how; "in front" is each Person's own; every device told with none in front, both with two; a terminal's calls never pushed; P1-6 (#2745): (a) and (b) built, (c) next; 7's example corrected 2026-12-16 |
| [0198](0198-each-question-of-a-task-is-told-of-as-it-is-asked.md) | Each Question of a Task is told of as it is asked | **standing** | amends 0011 (2, 3): a second Question is told of while the first waits, by a notice of its own; built (#3760) |
| [0204](0204-a-phone-is-told-through-a-gateway-that-is-a-push-service.md) | A phone is told through a gateway that is a push service | **standing** | makes 0081 (6) exact for a native phone and adds a device's kind to 0124's SE7: the gateway speaks Web Push (RFC 8030, 8291, 8292) and sees a token and a blob, the phone opens the message, the engine's push unchanged; Banda's own gateway is not offered, its calls are public; Android by FCM first, iOS with the Apple account; tried against a stand-in only, on no phone; #4462 |
| [0064](0064-the-bar-s-widgets-move-with-alt.md) | The bar's widgets move with Alt | done | Alt here is the mod since 0068; decision 1: Roma's Edit bar of 2026-12-10 for the new window (#3920); decision 3: Roma's choice of 2026-12-17, every widget can go off the new window's Bar (#3920) |
| [0065](0065-columns-group-the-deck-moves-to-alt-t-and-an-agents-panes-are-its-group.md) | Columns group, the Deck moves to Alt+T, and an Agent's Panes are its Group | **standing** | decision 9 changed by 0079, 0087 and 0102; decision 7 extended by 0134. 0188 retires the Deck controls and keeps the Group and stored columns (#5010) |
| [0066](0066-the-pane-header-is-banda-s-with-a-capsule-and-the-pane-menu.md) | The Pane header is Banda's, with a capsule and the Pane menu | **standing** | decision 4 changed by 0077; decision 6 header in the manifest partly built |
| [0067](0067-the-sidebar-s-foot-holds-settings-keys-theme-and-view.md) | The sidebar's foot holds the settings, the keys, the theme and the view | done | decisions 3 and 4 (header, foot) amended by 0098 decisions 19 to 21 |
| [0068](0068-the-mod-is-the-person-s-and-every-key-shows-as-it-is-pressed.md) | The mod is the Person's, and every key shows as it is pressed | **standing** | decision 2: the look makes the keys real since 0071 |
| [0070](0070-a-project-has-a-sign-found-in-its-folder-or-picked-by-hand.md) | A Project has a sign, found in its folder or picked by hand | done | sign kept by the engine in project.json |
| [0071](0071-every-key-is-an-action-s-and-the-person-an-agent-and-an-app-bind-it-alike.md) | Every key is an action's, and the Person, an Agent and an App bind it alike | **standing** | decision 2 changed by 0087; 0127 lets an Agent run actions, not only bind |
| [0079](0079-the-flow-is-free-row-or-solo-and-alt-u-follows-the-sidebar.md) | The Flow is free, a row or solo, and Alt+U follows the sidebar | done | Flow built; solo changed by 0102, 0127; Flow split by 0087; its menu moved by 0098. 0188 removes the Flow picker and keeps the engine operations (#5010) |
| [0087](0087-the-window-holds-the-areas-the-tiling-the-panes-and-here-is-their-context.md) | The Window holds the areas, the Tiling the Panes, Apps fill them, and Here is their context | **standing** | 1, 10 amended by 0101; 12 by 0096; placing built by 0110, 0127; plan unfinished |
| [0089](0089-desktop-web-and-phone-share-one-client-core.md) | Desktop, web and phone share one client core | **standing** | decision 6 changed by 0096, 0101; 2, 9 amended by 0106; 8 by 0101, 0103; 4, 8 by 0202 |
| [0202](0202-the-phone-is-a-native-frame-and-a-pane-in-it-is-the-page.md) | The phone is a native frame, and a Pane in it is the page | **standing** | amends 0089 (4, 8), settles 0177 (4) for the phone, makes 0124 (5) exact for it; plan #2993; measured on one Android phone, nothing on iOS; not built |
| [0211](0211-the-project-sign-follows-the-mark-in-sections.md) | The Project Sign follows the Mark in sections | **standing** | amends 0206 (1) |
| [0206](0206-the-section-list-keeps-a-tasks-first-line-clear.md) | The section list keeps a Task's first line clear | **standing** | amends 0098 (3, 8, 9), 0163 (5) and 0168 (step 3), amended by 0211 (1) |
| [0098](0098-the-sidebar-is-the-persons-inbox-of-their-agents-work.md) | The sidebar is the Person's inbox of their Agents' work | **standing** | amended in place 2026-11-12 to 14: no search, no New Thread; decision 3 by 0107; decisions 19 and 27 by 0143 (the head, Panes as rows); 26 by 0168 (Waits on); 21 by 0181 (Quiet is the Person's on every machine), and amended 2026-12-19 (Roma): Quiet is the Bar's bell's, not the foot's (#4436); section cards amended by 0206 |
| [0099](0099-the-mark-says-whose-turn-it-is-and-what-the-agent-does.md) | The Mark says whose turn it is and what the Agent does | **standing** | decisions 2, 3, 11 amended by 0103; 10 by 0107; 4 by 0117; 1, 9 by 0161 (a terminal's call); 7 by 0181 (Quiet is the Person's on every machine) |
| [0102](0102-in-the-row-and-solo-a-project-has-its-own-workspace-and-free-workspaces-hold-the-rest.md) | In the row and solo, a Project has its own workspace, and free workspaces hold the rest | **standing** | decisions 3.2, 3.3, 4 changed by 0134 (own Group goes); placing carried out by 0110; decision 5 amended 2026-12-02 (the Sheet stands in the centre) and 2026-12-04 (its scrim lies over the whole window, blurred; it stands in the window's centre, 68rem by 48rem) |
| [0110](0110-where-a-pane-opens-is-one-rule-in-the-workspaces-module.md) | Where a Pane opens is one rule, in the `workspaces` module | **standing** | open question answered by 0134; decision 10 carried on by 0127 |
| [0127](0127-the-window-shows-and-asks-and-each-thing-has-one-place.md) | The window shows and asks, and each thing has one place | **standing** | six rules in docs/window.md; per-device arrangement built (#1973); decision 6 intent not built yet; decision 5 carried on by 0143 |
| [0134](0134-a-thread-s-group-holds-what-its-thread-opens-and-the-person-s-keys-open-beside-it.md) | A Thread's Group holds what its Thread opens, and the Person's keys open beside it | **standing** | changes 0102 decisions 3, 4 and 0065 decision 7; BANDA_PANE built; an Agent's `banda files` opens as its Agent's (#1814) |
| [0135](0135-every-pane-behaves-by-the-same-laws-and-one-short-table.md) | Every Pane behaves by the same laws and one short table | **standing** | carries on 0110 and 0127 decision 4; adds the focus, the screen and what a close leaves; step 1 next |
| [0136](0136-banda-s-icon-is-in-the-tray-on-linux-and-windows-and-a-closed-window-hides-where-a-tray-host-is-known.md) | Banda's icon is in the tray on Linux and Windows, and a closed window hides where a tray host is known | **standing** | amends 0086 decisions 3, 4; the icon and its menu, the tray host's answer, closing hides and Windows' one notice built; untried on a real tray host and on Windows; plan in #1870 |
| [0143](0143-the-sidebar-is-one-list-of-tasks-and-panes-and-holds-search-and-plus.md) | The sidebar is one list of Tasks and Panes, and holds Search and + | **standing** | amends 0098 (19, 27) and 0127 (5); 3 amended by 0161 (a calling Pane's Mark); not built yet: stages in #2036 |
| [0188](0188-the-new-window-is-built-beside-the-old-one-behind-a-switch-and-the-old-one-goes-after.md) | The new window is built beside the old one, behind a switch, and the old one goes after | **standing** | #2742 and #5010 complete the switch and removal (1–4, 6, 7). Workspaces stay in the engine (5). |

### One App each

The browser, the terminal, Files, Git, pull requests, problems, usage.

| ADR | It says | State | Note |
| --- | --- | --- | --- |
| [0013](0013-the-browser-is-chromium-in-a-pane.md) | The browser is Chromium in a Pane, for the Person and every Agent | **standing** | changed by 0029 (3), 0083 (2, 7), 0060 (8), 0068, 0071 (5), 0088 (1); 4 amended 2026-12-14 (tabs in a row of their own, the default, #291) |
| [0029](0029-an-agent-drives-a-tab-with-banda-s-own-tools-beside-its-thread.md) | An Agent drives a tab with Banda's own tools, beside its Thread | **standing** | decision 1 reversed by 0083, pages to host by 0062; dialogs 0060; handoff card 0049; decision 2 amended 2026-12-14 (#3065, P1-7): the road goes to a device that can, where the Person is |
| [0034](0034-development-is-modules-in-panes-beside-the-thread-as-in-t3-code.md) | Development is modules in Panes beside the Thread, as in T3 Code | **standing** | decision 5 replaced by 0073; 2 amended by 0082, 0201; 3 by 0083, 0084, 0201; steps 7, 9 not built; decision 10 replaced by 0209; decision 11's worktree per Thread is 0145 |
| [0039](0039-banda-keeps-its-problems-and-shares-them-only-when-asked.md) | Banda keeps its problems, and shares them only when asked | **standing** | telling goes through 0056's notifications; first-run funnel not built; 0160 adds a search's words to what `problems` sends; 0172: an issue with no GitHub goes through `sharing` |
| [0043](0043-the-bar-shows-how-much-of-the-limits-is-spent-and-a-pane-counts-the-usage.md) | The bar shows how much of the limits is spent, and a Pane counts the usage | **standing** | decision 2: host reads the token (0062, 0082); decisions 5, 6 changed by 0055; 6 added to by 0213, amended by 0216 |
| [0044](0044-the-bar-shows-the-servers-started-in-banda.md) | The bar shows the servers started in Banda | **standing** | decision 3 amended by 0084 for isolated Projects |
| [0047](0047-the-terminal-has-its-own-file-and-writes-in-jetbrains-mono-off-linux.md) | The terminal has its own file, and writes in JetBrains Mono off Linux | done | terminal.toml, JetBrains Mono shipped, box glyphs drawn |
| [0161](0161-a-terminal-calls-its-person-as-an-agent-does.md) | A terminal calls its Person as an Agent does | **standing** | a long command's end, the bell, OSC 9/777/99 and 7501 call through 0011; amends 0143 (3), 0099 (1, 9), 0048 (4); prompt jumps; 6 amended 2026-12-17: a Project that waits calls through the Mark too (#3898); nothing built (#1833 step 4b) |
| [0175](0175-a-terminal-outlives-the-engine-in-a-holder-that-decides-nothing.md) | A terminal outlives the engine, in a holder that decides nothing | **standing** | amends 0086 (3, 6); closes #462; #1833 step 6; steps 1–4 built on Linux, step 5 on macOS, where the holder is the engine's child that leaves its session as it starts (`setsid`, on Linux too where no user manager answers) rather than a launchd job, so launchd's stop of the engine's group leaves it, and untried there by hand; Windows waits for terminals there (0090); decision 5 hands over on any stop but Quit, and each record stays with its terminal in the holder's memory, not the state folder, so no output lands on disk; after a crash the holder waits 5 minutes for the next engine; each holder's socket and unit are named by its protocol version and when it started (`hold-v4.<when>.sock`, `<folder>-hold-v4-<when>`), so a holder of another version is never met and ends by its own wait; an engine owns every holder of its version and drains each but one of its build (build id); an update waits for no terminal in a holder; Quit's question about terminals waits for Roma |
| [0049](0049-the-handoff-card-sits-at-the-foot-of-the-page.md) | The handoff card sits at the foot of the page | done |  |
| [0055](0055-the-limits-widget-has-looks-and-usage-counts-by-account.md) | The limits widget has looks, and Usage counts by account | done | decision 1 accounts and decision 4 colours changed by 0078 and 0093; decision 4 and the popover's rows and foot replaced by 0216; decision 1's address by 0221; decision 2's looks and colours amended by 0223 |
| [0060](0060-the-browser-owns-its-page-dialogs.md) | The browser owns its page dialogs | done | amended 0013 no-preload rule and 0029 decision 3; before-unload left out |
| [0061](0061-agents-can-request-bounded-browser-screenshots.md) | Agents can request bounded browser screenshots | **standing** |  |
| [0155](0155-an-agent-sees-the-screen-of-its-machine.md) | An Agent sees the screen of its machine | **standing** | `screen.shot`, taken by the engine, every Agent's, each picture shown in its Task; built on Linux with `grim` (`platform/screen`); not built: the line in the Task, the switch's row in Settings, `window`, the portal, macOS, Windows |
| [0073](0073-files-is-a-finder-with-quick-look-for-any-folder.md) | Files is a Finder with Quick Look, for any folder | **standing** | decision 9 amended by 0103; 5, 10, 13 by 0106; 10 by 0120; 7 used by 0193 for a reply's blocks |
| [0076](0076-a-thread-s-pull-requests-are-watched-and-the-bar-shows-whose-turn-it-is.md) | A Thread's pull requests are watched, and the bar shows whose turn it is | **standing** | links, reader and widget built; Auto-fix watch not built yet, built by 0159, which drops `watch_pull_request`; 8's `pulls.pull` taken by 0154 |
| [0159](0159-a-task-waits-on-a-fact-and-banda-tells-its-agent.md) | A Task waits on a fact, and Banda tells its Agent | **standing** | carries out 0074 (11) and 0076 (4); amends 0074 (10); the watch, its news and `agents_waits` built; 2, 4 and 5 amended by 0168 (a wait is no Later, the watch's turn calls no one) |
| [0168](0168-a-task-whose-agent-waits-on-a-fact-waits-on-it-apart-from-the-persons-turn.md) | A Task whose Agent waits on a fact waits on it apart from the Person's turn | **standing** | amends 0159 (2, 4, 5), 0166 (5), 0098 (26); built: the place, its label, the sidebar's row, a wait's time (6, amended: the Agent reports, no "Woke") and the skill's words; section cards amended by 0206; one exception to 1 by 0220 (an Arc with subscriptions alone stands Open) |
| [0212](0212-a-wait-on-another-projects-task-has-a-number.md) | A wait on another Project's Task has a number | **standing** | specifies 0166 decision 5 for late news, refusals and older peers (#4875) |
| [0169](0169-the-engine-says-where-a-task-stands-and-how-its-mark-looks.md) | The engine says where a Task stands and how its Mark looks | **standing** | amends 0005 (8), 0098 (26), 0099 (2), 0163 (6), 0168 (8); step 2 is #2373 |
| [0154](0154-a-pr-an-issue-or-a-commit-of-the-project-opens-in-banda.md) | A PR, an issue or a commit of the Project opens in Banda | **standing** | builds 0034 decisions 6, 7; takes 0076's `pulls.pull`; not built yet |
| [0201](0201-a-commit-from-the-diff-takes-what-is-staged.md) | A commit from the Diff takes what is staged | **standing** | amends 0034 (2, 3) |
| [0160](0160-an-agent-tells-banda-what-gets-in-the-way-as-it-works.md) | An Agent tells Banda what gets in the way, as it works | **standing** | builds on 0039 decision 3; built (the brief, `find_issues`, the `problems` topic); decision 4, the list of drafts, withdrawn by Roma on 2026-12-07 |
| [0172](0172-an-issue-reaches-banda-without-a-github-account.md) | An issue reaches Banda without a GitHub account | **standing** | amends 0039 decisions 3, 4; step 1 built (`issue.handed`, the `issue` event, the card's word); the triage Agent not yet |

### Look

Themes, glass, tokens, Banda UI, and motion.

| ADR | It says | State | Note |
| --- | --- | --- | --- |
| [0007](0007-the-look-a-palette-from-omarchy-and-the-tiles-in-one-file.md) | The look: a palette from Omarchy, and the tiles' gaps, borders and motion in one file | **standing** | changed by 0080 (2, 7), 0075 (8), 0088 (9), 0100, 0083 (10); step 6 dropped |
| [0023](0023-a-glass-desk-that-banda-draws-and-tiles-that-float-over-it.md) | A glass desk that Banda draws, and tiles that float over it | done | glass source changed by 0030; tile opacity and gaps by 0075 |
| [0030](0030-the-glass-is-the-systems-on-macos-and-windows-and-banda-draws-it-on-linux.md) | The glass is the system's on macOS and Windows, and Banda draws it on Linux | **standing** | decision 1 extended by 0111 (density measured over the wallpaper) |
| [0036](0036-shadcn-on-glass-is-the-texts-own-colour-thinned.md) | shadcn on glass is the text's own colour, thinned | done | values are now the defaults of 0080's glass tokens |
| [0052](0052-the-overview-takes-the-desk-s-material-and-theme.md) | The overview takes the desk's material and theme | done | The Strip overview retired under 0188 (#5010) |
| [0075](0075-three-themes-macos-omarchy-and-banda-each-bring-their-shape.md) | Three themes, macOS, Omarchy and Banda, each bring their shape | done | decisions 2, 6, 7 changed by 0080, itself amended by 0100 |
| [0080](0080-a-theme-extends-another-and-says-little-and-every-client-draws-the-same-tokens.md) | A theme extends another and says little, and every client draws the same tokens | **standing** | 1, 4, 8, 9, 10, steps amended by 0100; 1 by 0101; 6, 7 by 0113 |
| [0088](0088-motion-runs-on-the-compositor-and-content-takes-its-size-once.md) | Motion runs on the compositor, and content takes its size once | **standing** | 1, 2 amended and 9 replaced by 0117; 11 amended by 0101; later steps not built |
| [0100](0100-the-look-splits-in-three-and-each-platform-has-a-banda-theme-that-follows-it.md) | The look splits in three, and each platform has a Banda theme that follows it | **standing** | decisions 1, 2, 5 amended by 0101; 1 by 0146 (the web); 8 by 0111; 6 by 0149 (the other keys are no rows); theme.css not built yet |
| [0146](0146-a-device-with-no-machine-of-its-own-shows-the-look-of-the-machine-that-serves-it.md) | A device with no machine of its own shows the look of the machine that serves it | **standing** | amends 0100 decision 1 (where the web works a theme out) and 0101 decision 2 (E5); decision 2 built (`look.read`, `look.themes`, `look.changed`); decision 3 built (the device names Hyprland's socket and its desktop, the desktop window follows its machine's engine, and main's `banda look` child and `banda look --with-parent` are gone); decision 4 built (a browser tab and the phone follow `look.read`, solid) |
| [0107](0107-a-working-mark-takes-the-group-plate-s-blue-muted.md) | A working Mark takes the Group plate's blue, muted | done |  |
| [0111](0111-the-desk-s-density-is-measured-over-the-wallpaper-banda-draws.md) | The desk's density is measured over the wallpaper Banda draws | done | Linux only; amends 0100 decision 8 and adds to 0030 decision 1 |
| [0113](0113-banda-ui-is-one-vocabulary-the-window-and-every-app-draw-with.md) | Banda UI is one vocabulary the Window and every App draw with, and a check holds it | **standing** | check and names built; catalogue page and the SDK parts (decision 12) not built yet; 3 and 7 amended by 0228 |
| [0117](0117-what-loops-forever-steps-twelve-times-a-second.md) | What loops forever steps twelve times a second | **standing** | supersedes 0088 decision 9; changes the gates of 0088 and 0099 |
| [0228](0228-banda-ui-has-two-sizes-of-words-and-one-set-of-measures.md) | Banda UI has two sizes of words and one set of measures | proposed | amends 0113 (3, 7) and 0058 (1, 2); the lock for lengths is #5714's step 3 |

### Release

Shipping, updates, the licence, and banda.so.

| ADR | It says | State | Note |
| --- | --- | --- | --- |
| [0033](0033-banda-ships-as-stable-and-dev-for-linux-and-macos.md) | Banda ships as Stable and Dev, for Linux and macOS | **standing** | decisions 3, 4 replaced by 0092; 6 amended by 0121, settled by 0205; 8 by 0059; updates 0119 |
| [0038](0038-banda-is-open-source-under-apache-2-0.md) | Banda is open source under Apache-2.0 | **standing** |  |
| [0041](0041-banda-updates-itself-and-says-so-on-the-bar.md) | Banda updates itself, and says so on the bar | replaced | by 0119 (updates module); widget by 0072 and 0131 |
| [0045](0045-banda-dev-updates-now-from-the-bar.md) | Banda Dev updates now, from the bar | done | Dev's Update now; waits for Threads since 0072, moved by 0119; the widget stays on Banda's bar too since 2026-12-23, as Roma asked |
| [0072](0072-the-update-names-its-version-waits-for-the-threads-and-says-it-updated.md) | The update names its version, waits for the Threads, and says it updated | done | decisions 1, 4, 5 changed by 0092; 3 by 0106; 5 by 0131; moved by 0119 |
| [0092](0092-every-merge-is-a-banda-dev-banda-is-promoted-from-it-once-a-day-and-one-number-names-both.md) | Every merge is a Banda Dev, Banda is promoted from it once a day, and one number names both | **standing** | decision 12 (updates) moved to the engine by 0119 ; decision 7 replaced and 5, 9 amended by 0141; 9 by 0194 |
| [0141](0141-banda-is-promoted-on-roma-s-word-a-person-reads-one-number-and-each-app-has-its-own-command.md) | Banda is promoted on Roma's word, a Person reads one number, and each app has its own command | **standing** | replaces 0092 decision 7; amends its 5, 9 and step 6; nothing built yet; one `harnesses.toml` and Accounts for both apps by 0158; decision 2 amended and 3 replaced by 0194 |
| [0194](0194-banda-is-promoted-by-itself-each-morning-from-the-newest-dev-that-held.md) | Banda is promoted by itself each morning, from the newest Dev that held | **standing** | amends 0141 decision 2, replaces its 3; amends 0092 decision 9 |
| [0119](0119-each-machine-updates-its-own-banda-in-one-updates-module.md) | Each machine updates its own Banda, in one `updates` module | **standing** | decisions 2, 3, 7 amended by 0131; 2, 3, 4 by 0137; Mac app part built by 0121 |
| [0121](0121-a-mac-s-banda-updates-its-app-through-brew-until-it-is-signed.md) | A Mac's Banda updates its app through brew, until it is signed | done | temporary: replaced by 0205 once a signed Stable has updated a Mac by itself |
| [0205](0205-a-mac-s-banda-signed-with-a-developer-id-updates-itself.md) | A Mac's Banda signed with a Developer ID updates itself | **standing** | accepted 2026-12-20; replaces 0121 and settles 0033 (6) once a signed Stable has updated a Mac; the signing wiring built (#4442), no account yet; #3095 |
| [0128](0128-banda-so-is-a-static-astro-site-on-vercel-drawn-with-banda-ui.md) | banda.so is a static Astro site on Vercel, drawn with Banda UI | **standing** | decision 4 replaced by 0130; 1 amended by 0133; 3 set aside for home by 0129 |
| [0129](0129-banda-so-s-home-is-a-gallery-wall-and-a-night-desk.md) | banda.so's home is a gallery wall and a night desk | done |  |
| [0130](0130-vercel-builds-banda-so-from-the-repository-root.md) | Vercel builds banda.so from the repository's root | done | decision 2 narrowed by 0133 |
| [0131](0131-updates-are-one-quiet-list-and-banda-update-is-a-program-of-its-own.md) | Updates are one quiet list, and `banda-update` is a program of its own | **standing** | amends 0119 and 0072; decisions 1, 3 amended by 0137, 1 by 0218; step 4, the app's download in `banda-update`, not taken up (0137) |
| [0137](0137-a-machine-s-update-is-one-state-and-one-update-the-app-s-with-the-engine-s.md) | A machine's update is one state and one Update, the app's with the engine's | **standing** | amends 0119 and 0131; decision 3 amended by 0218; steps 3b, 3c and 4 not built yet |
| [0215](0215-an-update-that-waits-for-the-agents-cuts-none.md) | An Update that waits for the Agents cuts none | **standing** | amends 0086 decision 6; decision 2 amended by 0222 |
| [0218](0218-the-update-widget-has-one-line-and-one-button-for-every-machine.md) | The update widget has one line and one button for every machine | **standing** | amends 0131 decision 1 and 0137 decision 3; built |
| [0222](0222-an-update-stops-holding-turns-where-the-agents-never-pause.md) | An Update stops holding turns where the Agents never pause | **standing** | amends 0086 decision 6 and 0215 decision 2; built |
| [0133](0133-banda-so-counts-its-visits-with-vercel-and-builds-from-what-it-reads.md) | banda.so counts its visits with Vercel, and builds only from what it reads | done | Vercel Web Analytics; build list narrowed to files the site reads |
