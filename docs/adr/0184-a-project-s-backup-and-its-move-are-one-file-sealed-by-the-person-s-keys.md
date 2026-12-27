---
status: accepted
date: 2026-12-11
---

# A Project's backup and its move are one file, sealed by the Person's keys

_It serves [what we build](../what-we-build.md), principle 6 (everything can
run on the Person's own machines) and principle 9 (where the work runs makes
no difference), and story 6 (no server of one's own): a Person can leave a
machine with their work, survive a dead disk, and later keep the same file
in Banda Cloud. It is step P2-6 of the server track's plan (#2567), issue
#2949. It makes exact ADR 0085, decision 11 (a backup and a move are one
artefact), and gives ADR 0081's "the log of a Project, sealed, in object
storage" its file._

ADR 0085 decided that a backup and a move are one artefact: a SQLite
online backup of the store, a git bundle of the folder with `refs/banda/*`,
and the data folders, with a move fenced by `project.handed_off{to, epoch}`.
Nothing of it is built. A team's server is the first place that needs it:
without a backup, a team cannot be promised that it can leave, or that a
dead disk costs nothing.

Roma chose, on 2026-12-11 (#2949):

- **"По Project"**: the first slice backs up and moves one Project; a
  whole machine is a second slice, in the same file.
- **"Устройства + фраза"**: the file is sealed to the keys of the Person's
  devices and to a recovery phrase shown once; on a team's machine, to its
  admins' devices too. In his words: "бэкап был зашифрованный, и
  расшифровывался ключами пользователя".
- **"Не переносить"**: a Harness's sign-ins and the keychain's secrets do
  not go in the file; after a restore, the Person signs in to the Harness
  again.

The form was agreed with the cloud track's lead, whose plan (#2569) had no
other form or key, on the same day.

## Decision

1. **One file, one Project.** A backup is one file that holds one
   Project. A move ships the same file. A whole machine is later the same
   file with all of its Projects and the machine's own part (decision 3),
   not another format.

2. **What a Project's file holds.**
   - `store.sqlite3`: the Project's store, by SQLite's online backup, so
     every App's tables come back whole, with the Questions, the receipts
     and the outbox (ADR 0085, decision 11).
   - `folder.bundle`: `git bundle --all` of the Project's folder, with
     `refs/banda/*`. Its work not committed, its files new and the files
     git ignores are one snapshot commit on `HEAD`, as a Thread's move
     carries them, under `refs/banda/backup/*` while the bundle is
     written and only then: the Person's folder, index and refs are left
     as they were. For each of its Copies, its branch is in the bundle,
     and its work not committed a snapshot of its own. A folder git
     ignores (`node_modules/`, `target/`), which a build makes again, and
     an ignored file over 100 MB stay out; so do the commits of a
     repository inside it, a submodule or not, and the objects of the
     files git LFS keeps, which come from their remotes. Work not
     committed under any `filter` goes as its bytes are. What stays out
     is said to the Person, by its path, as the file is made. Every stash
     goes. Not carried, and not said each time: the branches' upstreams,
     the repository's own config, its hooks and `info/exclude`. A folder
     that is no git repository is a tar.
   - `data/`: the rest of the Project's data folder, as its Apps keep it:
     `images/`, `files/`, the Harnesses' sessions (`sessions/`, which a
     Task goes on from), `visuals/`, `titles/` and what else an App keeps
     there, but for `browser/` and the store's own files.
   - It does **not** hold: the Agents' browser profile (`browser/`), which
     never moves (ADR 0083, decision 4); the engine's passes
     (`passes.sqlite3`) and `run.json`; a Harness's sign-ins and the
     keychain's secrets (Roma). The secrets a Person keeps in their own
     folder, as `.env`, do go: they are the Project's, and the file is
     sealed to the Person's keys.

   _Made exact on 2026-12-11, before anything was built: the first text
   named only `images/` and `files/`, and a Task could not go on without
   its Harness's session._

   _Made exact again on 2026-12-11, as the folder was built (#3052, the
   central session's call): it said a tar of each Copy's changes beside
   the bundle; they are snapshot commits in it, on the road a Thread's
   move takes, and what git ignores, and what stays out and why, is now
   said._

   _Made exact a third time on 2026-12-12, as central's reading of the
   folder found it short (#3052): work under any filter goes as its
   bytes are, and only LFS's committed objects stay out; every stash
   goes; and what does not go and is not said each time is named._

   _Made exact on 2026-12-23 (#4467): a Harness that keeps its sessions in
   a home of its own, as Codex, has nothing in the data folder. The
   journals of the sessions this Project's Tasks go on in are in the file
   too, among `sessions/`, and no other of that home's. Its sign-in stays
   out, as Roma chose._

   _Made exact on 2026-12-27: what an App keeps in the data folder for one
   machine alone stays there, as `browser/` does, and what a file holds by
   such a name does not land. `git-fetched/`, the repository Banda's own
   fetch signs in from, is one: a cache, made again at the next fetch. An
   App names them in its `app.toml` (`stays`)._

3. **What a machine's file adds, in the second slice.** `machine.sqlite3`,
   the network's log, its devices and members, and the machine's half of
   `~/.config/banda` (ADR 0081's split). It holds the host key's **public**
   half only, never its secret: a machine restored with a live one's key
   would be two machines of one key, at the relay, at the door and in the
   network's log. A restored machine is a new machine, let in by an
   invitation as any is (on a machine bound to Banda Cloud, a new Bind).
   "The same machine after its disk died" is an explicit step of its own,
   later: its old key is removed from the network first.

4. **The format.** A tar stream compressed with zstd, whose first entry is
   `manifest.json`: the format's version, when it was made, the Banda that
   made it, the machine's public host key, and for each Project its id,
   its name, its `epoch` and the head of its log. Names and the manifest
   are inside the seal. A Banda refuses a file of a newer format's major
   version, and says which Banda reads it.

5. **Sealed by the Person's keys, with age.** The whole stream is
   encrypted with [age](https://age-encryption.org), to these recipients:
   - each device of the Person, by its seal key (below);
   - a recovery key derived from a phrase of words shown to the Person
     once, the first time they back up: the phrase gives an X25519 key by
     a KDF, which is an ordinary recipient beside the devices (age does
     not mix a passphrase recipient with others);
   - on a team's machine, each device of its admins too.

   The phrase's public half, the recipient, is an entry of the network's
   log (`recovery`, beside those of ADR 0164, decision 3), so every
   machine of the Person seals to the same phrase and none keeps it apart;
   a new phrase replaces it for the files made after. The phrase itself is
   kept nowhere: Banda shows it and forgets it.

   A device seals with a key of its own for that alone, never with the
   key it is known by (Roma, 2026-12-11: "A. Второй ключ"). The key a
   device proves itself by at a door (ADR 0124, decision 1) is Ed25519,
   and a browser's cannot leave its WebCrypto store, so it can be no age
   recipient; nor is it given a second meaning. So each device makes a
   second key, X25519, for the seal alone, whose private half never
   leaves it either: in the WebCrypto store of the page that is the
   device, not extractable, a browser's and a desktop window's alike, a
   phone's in its own store. Its public half is the device's entry in the network's log,
   `seal`, which a machine writes as the device says it over its own
   session.

   A device paired before it had a seal key makes one and says it the
   next time it comes in. Until then it is no recipient, and a file made
   meanwhile is not refused for it: the device is told it has nothing to
   open that file with yet, and how to have it, open Banda there once.

   A device's keys never leave the device: the device that restores opens
   the file's key with its seal key and hands the engine that file's key
   alone, over its session, and the engine reads the rest. The recipients
   are those of the moment the file is made. A device removed later can still open
   the files made before; taking that away means sealing them again, which
   is not built now. Losing every device and the phrase loses the file:
   nobody, Banda Cloud included, holds a key to it.

   _Amended on 2026-12-11, after this ADR merged: it said "each device,
   by its key"; Roma chose a second key per device, for the seal alone.
   A desktop window keeps it in its page's WebCrypto store, as a
   browser does, no longer in main's file (#2949, step 2b)._

6. **A restore.** A file is restored on a machine by one of its
   recipients. The Project comes back under its own id where no machine of
   the Person's network holds it, or where its last event hands it to this
   machine; where another machine still holds it, it comes as a new
   Project with a new id, a copy. Its Tasks are as they were, at rest; a
   turn that ran when the file was made is not run again. Where it lands
   its paths are this machine's: its folder and Copies where this machine
   puts them, and what its messages name by an absolute path in its data
   folder, as a kept file, is read there.

7. **A move.** A move is ADR 0085's, decision 11, with this file: every
   App of the Project says it can move; the source writes
   `project.handed_off{to, epoch}` as the last event of the Project's log,
   seals the file to the target machine's host key, and ships it through
   the target's door. The target opens only a file whose last event names
   it. From then on the source refuses every write to the Project, and
   says where it went. `projects.move --check` says what stays behind and
   refuses a target whose Apps are older.

   _Made exact on 2026-12-12, as the move was begun (#3064, central's
   word):_
   - **The target's own seal key.** The file is sealed to the target
     machine's own seal key: an X25519 key made from its host key's seed by
     HKDF, with a label no other key made from the seed has. It is not
     sealed to the host key itself, as age's ssh recipient would, so the
     host key serves one purpose.
     - The target says its public half only in `network.expect`'s answer,
       over a door whose host key is pinned.
     - A new host key makes a new seal key. That is no loss: a move's file
       lives for the minutes of the move and is kept nowhere.
   - **The fence.** It lives in the Project's own log: `project.handed_off
     {to, name, epoch}`, `project.taken_back {epoch}`, and
     `project.arrived {epoch}`, which the target writes as the file lands.
     - The last of the three says whether the store refuses every module's
       write. Writes are refused once the Project's modules picked up
       their work as it opened. The outbox takes no effect to run while
       it holds, and a Project is not handed on while one runs.
     - A move's file lands only on its target. A Person's own backup of a
       Project handed on lands anywhere they restore it: their way back
       where a move never arrived. It takes the Project back at the next
       epoch, as taking it back does, so a copy of the move is the older
       wherever the two meet.
     - The epoch is the highest any of them says.
     - _Added on 2026-12-16 (#3578, Roma's word):_ where the target never
       answers, a Person who is an admin of this machine lifts the fence
       by `projects.keep_here`, and no Agent does. The target is not
       asked: a copy that arrived there goes on apart.
   - **The right.** A backup is `Manage` on the Project: it copies, and
     takes nothing away. A move is `Administer` on this machine and on the
     target: it takes a Project off one machine and puts it on another,
     which is each machine's admin's call.

8. **Banda Cloud keeps the file as it is** (ADR 0081). Its account gives
   the right to put and take the sealed bytes of one's own objects, and is
   no key. Beside each object Cloud keeps, in the clear, only the
   Project's id, when it was made, its size and the machine's public host
   key; the rest is inside the seal. Cloud also sees how many files a
   Project has, how big and how often they come. A log kept piece by
   piece, in place of whole files, is later.

   **The machine puts its file into Cloud itself** (Roma, 2026-12-11:
   "Машина"), with no device at hand: it asks `api`, signing the request
   with its host key as it does at Bind, for a one-time link to put the
   sealed bytes into storage, and the bytes go there past `api`. This is a
   fourth time a machine speaks to `api`, beside Bind, Unbind and a new
   relay (ADR 0178, decision 3, amended here). How the calls look, and
   their checks, is the cloud track's (#2569), as its lead's
   [note](https://github.com/0x1oceanlabs/banda/issues/2569#issuecomment-7623742789)
   says.

   _Added on 2026-12-11, after this ADR merged: it stood under "Not
   decided here" until Roma answered._

9. **The checks.** A test in `ci` makes a Project with Tasks on engine A,
   backs it up, restores it on a fresh engine B, and has the fake agent go
   on in the same Task; a move's source refuses a write after
   `handed_off`. A slice is tried by hand on two machines, arc and devbox,
   before it is called done.

## Not decided here

- Backups on a schedule, and how many are kept.
- Sealing old files again when a device is removed.
- How the window shows the recovery phrase: a mock comes first.

## Not chosen

- **A passphrase as the only key** (age's scrypt recipient): one secret to
  type each time, and it cannot sit beside the devices' keys.
- **The devices' keys only:** losing every device would lose every backup.
- **The host key's secret in the machine's file:** two machines of one key
  once the old one comes back.
- **The Harness's sign-ins in the file:** they are the provider's
  credentials, kept by the keychain or the Harness; a new sign-in costs a
  minute.
