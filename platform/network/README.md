# Network

`platform/network`, a part of the platform: the Person's machines and
devices as one network (ADR 0164). It was `devices` until then, and its
methods answer by `devices.*` too (`was` in its `app.toml`), as a
window, a CLI or a machine of a build from before asks by that name;
those of this build ask by `network.*`. The devices this machine lets in
at its door, and the host key it proves itself to them by (ADR 0124): a
desktop's window, a browser, a phone or a CLI on another machine, each by a
key of its own that never leaves it. Only the Person pairs or removes one,
and a device removed loses its sessions at once. A program's own
`network.add` does not pair it again: only the Person's gesture says
`again`, as `banda devices add --again`, an invitation, a code allowed at
the door, the window's pairing on the other machines after one of them,
and its pairing of a machine's own window as that machine is brought in
do (#4646). A machine's own window, its development page too, pairs
itself as ever. The machine's log says
the removal, `removed` with the device for its subject: a fact the
workspaces hear to let go of that device's arrangement.
It is said once for each device and each other machine of the network
that is here no more, by whichever road: removed here or on another
machine, with the Person it was of, or as this machine left the network
(`engine/src/went.rs`). A machine's subject is the ID it was at this
machine's door (`DeviceId::of_machine`). `network.remove` says it in its
own change, by its caller; the rest, and what went while the engine was
stopped, is said by the machine's owner. A device the network knows by
another ID now, as a network joined or a machine that paired it apart has
it, has not gone: its ID before is said as the device goes. That its ID
changed is the part's other fact, `id_changed` {now}, with the ID before
for its subject, said once for each change. The workspaces hear it, and
take the device's arrangement to the new ID. Both facts are this
machine's own: no other machine hears them. They and `met` (below) are
declared once, as `Fact` in `engine/src/lib.rs`: their kinds, version
and payloads, which the contract's `network/Fact.ts` is written from.

A pairing or removal made here writes one line in `engine.log`, for
the owner's devices (`engine/src/pairing.rs`) and for a member's
(`engine/src/invited.rs`). So does each proved hello refused as revoked.
The line gives the device ID, name and kind, and who acted, by device
ID or as the console, the door or a change of membership. It includes
no key. Asking to pair the same device again makes no second record
or line (#3037).

Who is paired is the network's log (ADR 0164; `engine/src/log.rs`),
`network.json` in the state: entries this machine signs with its host
key, each naming those it follows by their hashes. Its first entry
begins the network, as the machine's owner is; a device joins by an
`add` and goes by a `remove`; the devices are the log read through. A
removal wins over an `add` of its key that does not follow it, as one
written on a machine apart; paired again after it, the device is
another.

The window carries the network between the machines it reaches
(`client/web/src/devices/network.ts`): a machine it adds and the one it
is on become one network (`unite`), and a device it lets in or removes
on one is handed to the others by the log (`share`). Remove, in a
machine's row of Settings → Machines, asks how far: from this window,
where it stays in the network, or from the network for good, as one lost
or stolen (`expel`: `network.remove_machine` here, then the log to the
machines the window reaches, the removed one too). A machine from before
the network is paired by key as before.

Another of the Person's machines joins the network in two calls, which a
device that reaches both carries: `network.admit` here, by its host key,
then `network.join` there, with the log `admit` answered. The machine
that joins keeps this log from then on, adds the devices it had to it,
and puts its own aside as `network.<time>.left`, by the time of its last
entry. A device the network
had already is, at this door too, the device the network says: the
sessions this machine's devices had end a moment after `join` answered,
and each comes in again as that. Its own window stays its own, by a
`window` entry it signs. From then on both sign, and a device of the
network is let in at either door: one that asks at a door that does not
know its ID is told it at once. `network.take` hands one
machine the entries the other has, and answers the log it has then, so
the two come to the same; a removal a machine learns of so holds there at
once, with what the device invited and where its pushes went. A device two
machines paired while apart is one by one id once their logs meet, and
each keeps under it what it handed the device, where its pushes go and
the invitations it made; a subscription said by the id it had before
lands under that one too (#3712). A machine that joins a network that
has one of its devices adds it there by the id it had too, as two logs
meeting do. A `hello` by an id a device had is let in as the device it
stands for now, by that device's own key (`Devices::stands_for`, #4698).
Only what follows the log's first
entry, signed, is taken, and more than a log holds is refused.

`network.unite` takes those steps itself (`joining.rs`, #3381): the
engine of the window's machine asks the other machine on the session
the window's device holds there (`network.hold`), as that device, and
the one alone in its network joins the other's. Each run starts from
both logs, so one cut between two steps is ended by asking again, and it
holds no lock across them. It waits at most two pings for that hold to
be live, and says at once one away or refused there; a step the other
machine does not answer in time is said as `at`, for the next ask. There it asks only
`network.list`, `admit`, `join` and `take`, which every engine since the
last Stable answers.

`network.shown` is the network for whoever may read, the tool `network`
and so `banda network`: the machines with their names and doors, the
devices with their names and kinds, and the relay `machine.toml` names,
and no key (`engine/src/shown.rs`). A device joined at a door keeps
that relay from it, and one joined through the relay keeps the door.
An Agent reads it;
only the Person changes the network. One who only reads this machine is
answered its own row and its relay.

The machines share the log themselves too (`meeting.rs`; ADR 0164,
decision 6): as the log changes here, at the start and every ten
minutes, this machine comes to the door of each other member that says
one, and says `network.meet` with the log it has, which takes it as
`take` does and answers the log there. It comes by its host key, as the
device that key makes it (`DeviceId::of_machine`), and the door lets it in
as a guest in no Project, for a minute: `network.meet` is all it
reaches, and the method refuses every caller that is no machine of the
network. The engine gives the road, the doors the log says, with TLS
(`engine/src/meet.rs`), and after them the other machine's host key at
this machine's relay (`Paired::by_key`), so two machines that serve no
door still meet (#2828). Each round tells the road the network's other
machines (`Doors::others_are`), and the road tells the kernel the version
each says as it welcomes this one: what waits for a machine whose Banda
was older goes once it is newer, and ends once it is in the network no
more (ADR 0183, decision 5). It dials from this machine's own endpoint at
its own relay, as a second endpoint with the same key would push the
first out: it reaches a machine dialled at the same relay, and one at
another relay only by a direct path. It keeps one connection to each, and
calls at once wait for the one dial that makes it (#5607), for as long as
that machine is of the network: as it is removed, the connection closes, a
dial under way stops, and it is told so by a connection of its own. The
door holds a machine of the network in the pool of its devices only while
it is one: removed, it is a stranger at once, and its connections end. A
machine not met at its last try, or that a road to it found away since
(`at_member` in the engine,
which a command brought to its Projects takes), is in `network.unmet`, with since when and why in words: the relay
refuses this machine's key, or the other does not answer by its key there
(asleep, or at another relay, which the log says but the meeting does
not read yet, #3045), or this machine names no relay; it goes once they meet (#2831).
Then the machine's log says `met` with that machine for its subject, and
this one tells it so as it meets it (`network.meet`'s `again`), so its
log says `met` too, once: what did not reach either meanwhile, as an
Arc's wake, is caught up (#3170). `network.remove_machine`, on another machine of the
network, removes a machine: it signs nothing its removal did not see,
its key is admitted no more, nor its own window (the device whose
`window_of` it is, the CLI's too), nor what it was expected as, and the
sessions of each end as each machine takes the removal. The machines
that have it meet the removed one once more with the log up to its
removal, beside their rounds, the last removed a few at most for thirty
days, until it answers, which an engine that starts again forgets;
they take nothing it answers. Once it learns of it, it begins a network
of its own, by a new ID and with its owner's own beside it, as a machine
that joins says it (`Paired::carry_said`), so it and the one it left go
by two. One write moves it from the one to the other: where it stops or
the disk refuses before that, it is told again. No machine removes
itself, the last is not removed, one in a network with others joins no
second one, and of two that remove
each other while apart the one longer in the network stays. A device's
key is no machine's, and a machine's no device's: a removal names its
member by the key alone. A device's session acts as the owner of the machine it is on: the
network names the Person by its first machine's. A
machine that kept its devices in `devices.json` before writes its log
from it once, and puts that file aside as `devices.moved`. A device
reaches the network's other machines by `network.machines`: each member
that says a door or a relay, at the first door it says in the log, as
the device it is here, with nobody handing it. A device asks for itself alone; a program
on the machine, which is no device, names the one it asks for, and is
told more: each machine's `row`, the name of the row of this machine's
`hosts.toml` it is, and the machines only a row's ssh reaches, with no
door and no relay (#5301; `engine/src/bringing/whose.rs`). A row is the
machine it proved by the ssh it has now; where that proved none, the one
at the row's door, else the one handed by its name. The list is
said again as `hosts.toml` changes, and goes by the rows last read while
it does not read. What a
device was handed besides
(`network.hand`), in `handed.json`, is for machines from before the
network and members that say no road: a member that says one is said
once, by the name the device was handed it by. A handed door fills a
missing door. A handed or learned relay fills a gap only until that
member first names a relay in the log. If it later withdraws the relay,
the old address stays out even if it was the last road (#3086).
A machine the network removed is handed to none any more.
A machine is handed with its door, its relay or both, and one
with no door is no road for a page: `door` is optional (#3045).
`handed.json` keeps a door as text, empty for none, so an engine from
before reads the file whole after a rollback (`handed.rs`). It keeps no
relay, so a machine handed by its relay alone has no road once it writes
the file, and is reached by none until it is handed again. `network.unhand` lets a
device go of one it was handed, as the Person removes it from a window.
What a device was handed is its own, whatever id the log says it by: the
id the network joined has it by (`join`), or another add of its key, as two
machines paired it apart (`log::Member::also`), or an add a machine
removed wrote that its removal did not see, which counts for nothing
else (#3712). One removed is let go of, and has none as it is paired
again: an add that removal did not come before gives it nothing.
A hold asks a machine outside the network what roads it has
(`network.shown` there) if the device was handed a road short or brings
the machine by ssh. Its answer replaces the last one in `said.json` by
host key, including when it gives up a road. If the read fails the last
answer stands. What a window handed it proved, or the Person wrote, so
that wins. Only a hold writes `said.json`, which keeps the first door
and relay of machines handed or brought (#3045, #3877).

A device this machine has not paired asks at its door, and the Person
allows it by its code; or they make an invitation first
(`network.invite`, ADR 0152), a secret for one device and five minutes,
and the device that proves it holds it is paired with no one asked.
The command answers what the invitation is told by, never its secret,
as its receipt keeps its answer thirty days: its maker reads the secret
and its links by that id with `network.invitation`, a `call`, while it
waits to be used, from memory (#3115).
Where machine.toml names a relay, the invitation's first link is at
that relay (ADR 0177, decision 5), and `network.list` says the relay.
Which link is the relay's the answer says itself (`relay_link`), as the
relay may be set or changed since a window read it (#5382).
Where that relay is known to lack the invitation's pass (there was no
room for it, or the relay takes none), the door's link on the tailnet
comes first, as the first is the one handed over (#5168), and the answer
says so (`relay_refuses`), for the dialog to warn where no door is served
(#5174). The relay's word is waited for four seconds; with none, the
door's comes first only where there was no room for the pass.
With no relay named and no door served there is no link to hand: either
call is refused, and says what would give one, or that Tailscale did
not say where the door is served (#5132).
An invitation with no role is for a device of whoever makes it, which
any member may, and no viewer (#3418): the method's right is `Read`,
and it asks `Write` of its caller. The kernel asks it again of its maker
as the device comes (`Came::by`), so one a member made before they became
a viewer lets none in. One with a role, `admin` or `member`
(`viewer` is refused for now), which only an admin offers, brings a
Person new to this machine (ADR 0179, decision 15), by the name it gives them, needed with a role
(trimmed, `MEMBER_NAME_MOST` characters at most). Its maker drops one
no device used with `network.uninvite`, and only an admin one with a
role. While the kernel is asked whether the device it paired may come in,
that waits for the kernel's word: refused as the device is in, or dropped.
Its time may run out meanwhile: who waits hears that word all the same, and
one whose device came in so is kept five minutes more from it. With no word
in ten seconds it answers `busy`; the invitation opens for no one again all
the same. A device that asks again meanwhile hears the same
word. Until that word the device's record has a mark
(`engine/src/invited/pending.rs`): no list names it, nothing comes in by its
key, and the window does not say it joined. It is in memory alone till then,
so a no holds though a file does not write, and neither a start nor an older
Banda finds a device the kernel had yet to take in. A further device of a
member's is in its file before it hears it is paired; where that does not
write, it is not in and may ask again. A Person new here is a member by the
kernel's yes alone: a file that does not write is tried again until it does,
and where the machine stops before their device is in it, they are one with
no device, to be removed and invited anew. The
network's log is the owner's own network: a device of another member, and
the one a new member comes in on, are kept apart in `members-devices.json`
in the state, with the member each acts as (`person` in `network.list`,
which names the owner on the owner's devices too, #2869), and removed as any
device is.
`network.list` (Settings), removing one and asking again by its key see
them, and each takes its own Person's pushes and says where they look
(ADR 0196, decision 7); nothing else of the owner's network does:
`network.shown` says the owner's devices to the owner, and to any other
Person their own alone. `network.mine` (`Read`) is a Person's own part,
what Settings → Devices shows one who is no admin: their devices, the
invitations of theirs that let one in, which of their devices take
pushes, and the doors and relay an invitation's links carry
(`engine/src/mine.rs`, #4105). `network.remove_own` (`Write`) removes a
device of the caller's own as `network.remove` does, whose it is said by
the Person the call is signed in as; another Person's is answered
`not_yours` and stays an admin's to remove (#4121); the device whose
session asks is kept, `this_device`, and `network.mine` and `network.list`
name it, `calling` (#4158). `network.remove` keeps it too, and both
answers say what the caller may remove, `removable`, by the same rules
(#4169); `network.list` says whether the caller makes the recovery
phrase, `makes_recovery`, the owner alone (#4210). Only
the owner writes the network's log: another admin's `network.add` and
`allow` pair a device of their own, kept apart so, and the rest that
writes it (`admit`, `join`, `take`, `remove_machine`, `hand`, `unhand`,
removing one of the owner's devices) is refused them. A
member's device that brings its own Banda's network comes in as the
Person that network is (#2771, `engine/src/invited/network.rs`): the
door asks it for that network once the invitation's proof holds
(`Asked::network`). A log cannot say it is the newest, so the device
brings it with its own machine's word that it is of that network now
(`network.vouch`, `engine/src/vouching.rs`): that machine's signature
over the nonce this door gave on this connection, this door's host key,
the device's key and that very log, so it opens nothing else, and no
clock is read. That machine says it by what it knows of its network now
(#5198). It gives it only to the device whose session asks, where it is
one of its owner's network, keeps nothing of it, and refuses a network
over 1 MiB, more than the door takes. The module checks the word, reads
the log with its one reader (`Log::brought`), and takes neither without
the other (`vouching::said`): the network's Person is the member's ID,
and the host key that signed its first entry their root. This machine
must know that ID by no other root, a member's now or before
(`Devices::members`). One it knows by another, as of a Person who set
their Banda up anew, is refused, and its invitation keeps that ID and
root (`network.list`'s `claimed`): the admin who made it reads so in its
dialog, frees the ID (`members.free`) and lets that network in
(`network.let_in`), by that invitation alone and until its time is out
(#5175). The kernel's word and the invitation's are both needed, so a
freed ID comes in by no other invitation.
However a network is refused, the device hears one sentence that names
no one, and the third refused spends the invitation. One that
waits for an admin is none of the three, however often its device asks,
and nothing it brings is read till then; it counts by another device's
key. Another such before it is let in spends the invitation, as nobody
could tell the two apart. One let in whose ID a member has by the time it
comes, or that the kernel does not take in, waits for an admin again; one
whose device only lost its connection stays let in. A device that
brings none, a browser or a phone, comes in as a Person new here, by an
ID the module makes, as before. The desktop's window brings its own by an
invitation's link (`ask`'s `brings`, `sdk/contract/src/door.ts`): its
machine's word is there before the `ask` goes, and where it is not, or the
door is older, nothing is asked and the invitation is as it was. The
window says why, and the Person may join anyway, as someone new: a link
does not say whether it is for a device of its maker's own, which comes in
as theirs either way. **All this is
built and off**: a door asks for a network from protocol 4
(`vouching::asked_for`), a window brings one from the same, and every
Banda says 3 until the rest of #2771 is in. The kernel takes them in as a member
before the device hears it is paired (`engine/src/invited.rs`); one the
kernel does not take in, as their inviter is no admin by then, leaves no
record, and the invitation waits again. The door tells the module who
the members are, by every name and whom each names, as it starts and as they
change (`Devices::members`): a Person who is none loses their devices here and
the invitations they made, unless the kernel is taking them in now; a
restart catches up by itself. Only the
owner's proof (`Owner`) writes the network's log. The log's first entry
names the network's Person (`begun`), the same on every machine of it;
the module says it to the kernel (`Devices::whose_network`), as a
second name of this machine's owner, who keeps the PersonId this machine
minted (ADR 0179, decisions 8 and 19). A file of the members' devices that does not read
is put aside as `members-devices.unread`, and said in the log. A machine expected for a move
stands as the Person who expected it (`person` in its record).
`network.list` says which device each invitation let in (`invited`, by
the invitation's `id`), while the machine still keeps it: the window
that made one reads there who came by it, never guessing by who made it.
`waits` names the invitations that may let one in still, `network.mine`'s
those the caller made: an invitation in neither list lets no one in any
more, whatever ended it, and the window says so (#5281). An engine from
before it says no `waits`, and the window then says nothing of it.

Where `serve-door` in machine.toml says so, the module serves this
machine's door on the tailnet with `tailscale serve`, on its channel's
port (`served_port`, ADR 0152, decision 4): only on a port that is free
or goes to its door already, and it takes down only what it served, as
`served-door.json` in the state says. `network.serving` streams how it
stands: wanted, asking, where, or why not (`engine/src/served.rs`).

Where `relay` in machine.toml names one, the module keeps this machine
dialled by its host key there (ADR 0177): an iroh endpoint whose secret
is the host key, at that relay and on no lookup service, speaking
`banda/door/1`. The addresses `answer_at_key` reports say where this
endpoint listens locally. The two-machine test waits for both endpoints
to connect to the test relay before the first dial (#3720).
Each stream a device opens on it goes to the door as one
more pipe, through the kernel's port (`devices::pipes`), so the door does
not know it came this way (`engine/src/relayed.rs`). Its relay's list does not bound
who dials it, as a direct path reaches it too, so it holds a bounded
number of connections, told apart by whose the key that dials is
(#2710), and none takes another's room. The owner's devices, with the
other machines of the network, have 256, members' devices 256 of their
own, each 4 a key. The passes of this machine's open invitations have 16
and any other key 16, each one a key, for no longer than pairing takes
(five minutes, and half a minute more), unless it pairs on it; one
whose invitation went counts with the strangers from then, where they have
room, and ends 15 s later. Those in
their handshake, whose key is not proved yet, are held apart: 64 at once
of each of the four, as the relay names the key, and 8 of one key. One
that comes straight, from an address, counts with the strangers, and
where their room is full it is left unanswered, not refused, so a device
that dials by its relay too still comes in by that. Each has 5 s to
open. A connection carries 16 streams at once, a device's 128 once its
key is known, and no others, one whose other side is gone ends after 30
s, and a device the machine removes loses its connections at once. This
crate is the one that names iroh, which `kernel/tests/architecture.rs`
holds.

The relay lets in whoever its network vouches for (ADR 0177, decision 6, as
amended 2026-12-21): each machine tells its relay the host keys of the
machines that sign for its network, the keys of its devices not removed and
those of its own members' devices (#5168), and only a network's first
machine is listed on the relay by hand (the list in `engine/src/vouched.rs`,
told by `relayed.rs`). It tells on a short connection of its own, by its
host key and relay protocol 3 alone, with the list as the token; the relay's
refusal says whether it took it, and the connection the endpoint holds goes
on. It tells each time the endpoint comes to its relay, and as the list
changes while it is there, one telling at a time; a list not taken is told
again after a wait that grows from a second to a minute. When the relay says
the list came too soon, the machine collects the changes for a second and
tells it the latest list once. The keys go only to Banda's relay, over
`https`, or to a relay at a loopback or tailnet address, and never a part of
a list: past 64 machines or 448 devices it tells nothing, and its log says
the network is too large for its relay. A relay with no check of Banda's,
which lets the telling in, is told once each time this machine comes to it.

An invitation, whoever it is for, names its pass separately
from the devices while it is open (#4960, `engine/src/invited.rs`).
HKDF-SHA256 makes the Ed25519 key from the secret, with no salt and
the info `banda-relay-pass/1` (`banda_link::pass_seed`). The device makes
the same key and dials by it. The pass reaches each machine of that
network through the relay as a stranger alone. At the door the device
asks by its own key. The pass is never paired.

Before giving out the link, `network.invitation`
(`engine/src/invited/link.rs`) waits up to four seconds for the relay the
link names to take this pass (#5120). That includes the time spent looking
up doors on the tailnet. Where there is no room for the pass there is no
such wait. The limit keeps the tailnet usable when the relay is down. The
maker gets the secret only if the invitation is still open after the wait.

A list with passes gives each pass the time its invitation has left,
so the relay needs no clock of the machine's. The relay keeps them in
memory alone and forgets them by then even where the inviting machine
is down. Where an older relay cannot read that list, the machine goes
on telling it the machines and devices alone, including removals. Only
a device already on that relay's list can take an invitation through
it (ADR 0214, decision 5).

The door takes no first ask in the last fifteen seconds of an
invitation. Once the device is paired, and the Person it brings is a
member, the door waits up to fifteen seconds for its relay to take the
device's key before it says so (`Devices::reaches`), and less near the
end, so the answer reaches the device while its pass still works. A
device whose answer was lost all the same, or that left as the door
waited, is in: it comes by its own key, which the relay has by then, or
by the same link again, and the door tells it who it is. The machine
stops naming the pass when the device comes in by its own key or its
invitation expires, whichever comes first. Devices have priority. A
waiting invitation needs room for its pass and for the device it lets
in. The log says once when passes are left out. A device they are for
pairs over the machine's tailnet. Eight invitations are open at once, as
many as the relay takes passes. Six of them at most are for members' own
further devices, and four of one member's, so these keep neither the
owner nor an admin who brings a Person from inviting, nor one member
another.

A member's device is named to the relay by the machine it is paired with
alone, while it is paired there, and is in no network's log (#5168).
Members' devices come after the network's own and leave sixteen of the 448
places for the open invitations, the longest paired first: they never make
the list too large, and one left out comes in over the machine's tailnet, as
its log says once. The relay lets a key in before it knows whom it dials, so
such a device can dial the network's other machines. Their doors take it for
a stranger: it can ask to join, its `hello` proves no device there, and no
method answers it. Refused at the relay, a device reads what to do by how it
goes there: as a new one, to a machine outside its own network, or by an
invitation, which is `not_found` and shows no key to put in a list (`refused`
in `engine/src/dialled.rs`, #5168).

A Project's file is sealed here (ADR 0184, decision 5;
`engine/src/sealed.rs`): `Paired` is the kernel's `Sealer`, and seals with
age to the recovery phrase the log's last `recovery` entry says, by `at`:
a new one's `at` is past the one held, whatever this machine's clock
says, and a machine carries it into a log it joins or begins where that
one says none.
`network.phrase` makes a phrase, 24 words (BIP 39) shown once and kept
nowhere, which give an X25519 key by HKDF-SHA256; a `call`, so no receipt
keeps them. It holds once the Person says they kept the words:
`network.keep_phrase` with its public half writes the log's entry, and
only for the phrase shown last, which the engine holds in memory alone.
A phrase shown and not kept seals nothing, and the next backup shows one
anew (#3272). Where one is kept, `network.phrase` is refused unless it
asks `new`, so a second window never replaces it (#3231). `network.list`
says when the one held was made (`recovery`, its entry's `at`), never its
words. A file opens by the words it was sealed to, whatever their
case and spaces: a new phrase opens the files sealed from then on, and
those sealed before open by the old one alone, so a Person who changes
it keeps the old words too while those files matter. The phrase is the
first recipient. Each device of the network is one too, by a key of
its own for the seal alone, never the key it is known by (decision 5,
amended): an X25519 key it makes, whose public half it says with
`network.seal_key` as its page first reaches each machine, 32 bytes as
base64url, as every key in Banda goes (the engine reads it as an age
recipient as it seals), kept as its `seal` entry in
the log, the last by `at` holding: written only where it changed, and
a new one an hour after the last at most, so no device fills the log.
One this Banda does not read is left out, not a refusal of every file. A device that said none is no
recipient yet, and one removed is none from then on. That is the
owner's file. A team member's is sealed to their own phrase and devices
and to each admin's devices (#3049): a member makes a phrase of their
own by `network.phrase`. Their devices' seal keys are on their records
kept apart from the log, and their phrase's public half in
`members-keys.json`, which this machine alone keeps, and lets go of as
they are removed (#4643): a file sealed to it opens by its words still.
A device opens a file by that key, which never leaves it: its page
unwraps the file's key from the stanza `projects.sealed_to` says
(`client/web/src/devices/seal.ts`, the one place of the window with a
cipher) and hands the engine that key alone, by which it opens the file
for `projects.restore`, 16 bytes as base64url, which this crate reads;
age holds the key to the header's MAC, so a wrong one is refused in
words. The page loads its cipher only as it opens a file. The window's screens that do so are not built
yet (#2949). A Project moved to another machine is sealed to that
machine's own seal key alone: an X25519 key made from its host key's
seed by HKDF, by a label no other key made from it has
(`MACHINE_SALT`, `MACHINE_FOR`), which it says only in `network.expect`'s
answer (`seal`) and opens by as the file lands (ADR 0184, decision 7). age's post-quantum recipients seal to none but their
own kind, so the phrase's key is age's classic X25519, as a browser's
would be. This crate is the one that names age too.

The other way, `network.dial` dials another machine by its host key for
this machine's window, which speaks no iroh (ADR 0177, decision 4): it
answers a port of the loopback, one for each machine for the engine's
run, and carries each TCP connection made there as one stream to that
machine's door (`engine/src/dialled.rs`). Asking for the port again
leaves the connection in use by the page, the hold or the Quiet alone.
Once idle, it is closed on the next dial so a stale connection cannot
delay the next go (#2773). It dials by the device key
main hands it the seed of, never the host key, from one endpoint for
each device key and relay, made at the first dial, whose relay's last
word is kept: a dial waits up to five seconds for it, and is refused
(`forbidden`, with the relay's own reason) where the relay refuses
that key. Once it said so, each dial after asks it again from an
endpoint made anew, as iroh's own asks only after a backoff, so a key
the relay's list took in since is let in at the next dial; a relay that
says nothing in five seconds still refuses. A device not paired there
yet hands the invitation's secret as `pass`, and is dialled by the pass
key it makes in place of its own (`Pass`); that endpoint and its port go
as long as pairing takes after the last dial by it, by when its
invitation is used or out of time. If the relay refuses the pass, the
device tries its own key, which a relay with a list of its own may hold.

An invitation through a listed device key also gets a loopback port
of its own for as long as the pass lasts (#5112). A refusal on the
ordinary port after removal stays in force. The window reads the
machine's name and asks to pair on separate streams of the one
connection the door allows a stranger. They can share a busy connection.
A connection opened for the invitation closes with its last stream.
The door still checks the invitation.

The seed is held in memory alone, and prints nothing of itself (`Seed`), nor does
the secret. Only a
program on the machine dials: its line is marked `here`
(`Call::asked_here`);
a `call`, so no receipt keeps a hash of it.

The one go to another machine is `going::first_road` (#3045; card 2 of
the architecture review of 2026-12-12). It takes each road in order: the
doors on the tailnet first, each bounded by `DOOR_WITHIN`, then the
machine's key at its relay, whose door has as long to answer the hello,
then ssh, bounded by two minutes, in which the Person may answer their
agent. Its caller makes the pipe and says the hello (`Ways`). Only a goodbye `revoked`, which the hello takes only signed by
the machine's host key, ends the go as refused. Any other answer goes on
to the next road: no answer, `forbidden`, an unsigned goodbye, or another
machine's word at a stale name. Every go goes by it: a device's, the
Quiet's carry, and this machine's own (`Paired::as_machine`, 3b-2), by its
host key, to the machines of its network (`engine/src/meet.rs`,
`peers.rs`) and to a Task's move (`reach.rs`), by ssh too
(`ssh::BySsh`, #3380); the window's own ssh is its hold's
(`network.bring`, below). A move comes there once:
the session its carry came by is kept a minute for the Person's words
and the guest's leave (`reach.rs`, `Kept`), so ssh asks the Person's
agent once. A move that came by no road is tried again while one may come
yet (`Roads::there`, #3185). This machine's go keeps no state; where no
road after a door's refusal answered, that door's word stands, as a move and the meeting read it. A
machine's hello takes an unsigned goodbye as the door's word, as engines
to Stable 0.2697 sign none; a device's takes only a signed one. The
engine lends the hello once, `going::Hello`: who comes
(`Coming`) says it as the window's page or as this machine, and the door
that said welcome comes back (`Welcomed`), whose session the engine takes
back as its own client (`engine/src/hello.rs`).
A go says each step to whoever watches it (`Ways::said`, `Step`): a road
tried, then its welcome, its refusal by code and words, or why no answer
came, each in the milliseconds it took. `network.ping` is that go asked
now (#3043, 3c), streamed as those steps and then where it left the one
that went: as the window's device, by the key it last dialled by here in
this run, or as this machine (`as_machine`), to a machine named as the
network names it, never an address of the caller's. It keeps nothing: no
reach is written, and its relay road is a connection of its own
(`Dialler::ping_pipe`, `Paired::ping_by_key`, an `Owned` pipe), closed as it ends, never
the one kept for the page or the log. Its right is a go's, Administer,
and a pass reaches it (`pass`): an admin's Agent, in a Project they
trust, calls it with `banda call network.ping '{"machine":"devbox"}'`.
It is asked on this machine alone: a device at the door goes as itself.
The window's key is the one its last dial here went by, until main goes
by the engine's go alone (1c PR 4).

`network.hold` keeps a machine reached for whoever hears it (1c PR 4,
`holding.rs`): one hold for each machine held, shared by all who hear
it, which ends as the last of them goes. It goes as the window's
device, by the seed its caller names, by the one go `network.dial`
goes (`Paired::go_as`), and streams where it holds (`Held`): the reach,
the engine's address on this machine while live (the door's, or the
relay's port), and why it last went anew, said with the road it holds
after. A live road is watched by its own session's ping every 5 s, some
1.2 KB a minute, and by its close: a session that closes, or two pings
unanswered, ends it. Its hello says `pongs`: at that machine's door, a
hold gone silent for a minute ends too (#3382). The rule against flapping: a road that ended is an
away there, and the next go waits as `Reaches` waits, 1 s doubling to
10 s, counted on across a road that held less than a minute
(`HELD_LONG`), for every go to that machine; a relay road that ended
has its connection closed, so the next go dials anew. The dialler alone
closes it, as the last `Lease` on it goes: a road through the relay holds
one, and hands it to the next where only the record changed. Where a relay is
there, the door on the tailnet is asked again after 10 s, doubling to 5
minutes, and after one that held less than a minute, by the one go's
door road (`Paired::door_as`): the hold moves there once it says
welcome, and ends refused where it refuses the device. If the machine
had no door when it was joined, the hold uses the same wait to ask
`network.shown` on its live relay session (#2768). For a network member,
an address there prompts a read of `network.log` on that session. Only
the signed log gives the member a new address. An unanswered check
leaves the relay up. A hold with no door drops the wait for any door
since withdrawn. The next go tries a newly learned door first.
A door that ends where a relay is there, however long it held, goes
to the relay at once, with no away said. A machine that
refused it is asked no more until the Person asks again. A change of
this device's record about that machine ends its road with no wait.
If a join replaces the hold before the next go, the replacement
inherits neither the old live road nor an away for that change (#5045).
It keeps no machine awake: a ping goes only while a session is open. Its right is
Administer, and only this machine's window asks it (`here`).

`kernel/tests/architecture.rs` holds that the engine implements no other
trait of this crate but the lists' (`network-traits-in-engine`), and that
only the relay's adapter, `dialled.rs` and `relayed.rs`, names iroh here
(`iroh-outside-adapter`).

`network.dial` with no relay is a device's go to a machine it reaches,
by that machine's host key alone (#3045; `engine/src/going.rs`): the
device is the one whose key the seed is. One acting call is the window's
road to another machine, local only and Administer, and a call: it
answers the run's live state (`reach`, and `port` where the relay
carries it), which a receipt would replay stale.
- **Roads.** The device's record gives the roads: the door on the
  tailnet first, then the relay. The engine gives the hello: the app's
  origin, signed by the device's seed, which must be that device's key.
- **One state.** One `Reach` is kept per device key and host key:
  `connecting`, `live { road }`, `away { why }` or
  `refused { code, why }`. `network.machines` gives each machine with
  the calling device's own `reach`, and none before its own go.
  Both `network.machines` and a hold follow the device by its key: a
  join that gives it another id here moves neither. Where the device's
  hold is live there by the door or the relay, a go answers the hold's
  road and dials nothing, `retry` or not, so a go of its own neither
  starts that state anew nor says away over it (#3274).
- **Refused.** Only the door's own goodbye `revoked`, signed by its host
  key over the hello it answers, is `refused`; another refusal of its
  waits as an away does. The same signed removal ends a live hold as
  refused (#3036). A go and the device's relay connections wait for a
  Person's `retry`. A carry of the Quiet that hears the door revoke
  the session stops there, even during the call (#5035). A row with an
  ssh login can still pair it anew as below. After a new invitation,
  a member may still know this device's old ID. On a retry after the
  signed refusal it can try the new ID for the same key at the
  same machine to fetch the signed log (#5056). Only the log can
  confirm that ID and let the hold go live. Until then the refusal
  stands. If the engine restarts with a hand for an ID the member
  has yet to confirm, its first go using that ID checks the log too.
  Where the log still names the old address, the first go tries it.
  If it fails, a retry can try a different address in the new hand
  under the same check. A hold can also reopen between admission
  and a first join. The machine joining still knows this device by
  its own ID then. The engine checks that pairing in the machine's
  own signed log and keeps the two networks separate until the join.
  A relay's refusal says no removal, so an invitation can renew a row
  that is only away (#5166). The go, or ssh, that then hears the door
  refuse the old ID goes once more at once, by the ID handed since.
- **This device's ID there** (#5208) may have been said twice, by ssh
  (`brought.json`) and by a window after an invitation (`handed.json`).
  Every road, ssh too, says hello by the later one, as that machine makes
  them by its clock, and by the other where the door refuses it. To a
  member its door and relay go by the log's, and ssh by its own word
  first. Only an ID a door let in replaces the
  other (`Paired::known_as`), so a word nobody proved erases nothing. Ssh
  asleep since the door said a removal over the forward goes again, at
  the hold's next go, once another ID was handed.
- **Away.** A relay's refusal, a connection closed with `GONE`, or no
  answer is `away`. A go dials it again only after a wait that doubles
  from one second to ten; a connection the page or the Quiet asks
  for is not held by that wait. Two goes to one machine at once are one:
  the second hears `connecting`.

The engine's program starts `ssh` in one place, `platform/network/engine/src/ssh.rs`
(#3380): for a row of `hosts.toml`, by its name, what a `banda` there
says, a pipe to its door, and a line: `ssh -N -L` from a loopback port
here, which that ssh's own process listens on (`listens.rs`), to one
there. A Task's move, the window's machines and the CLI's (`banda pair`,
`banda --host`) go by one that
asks nothing, lent the session's ssh agent where the engine has none, and
that ends with it. Where ssh goes
is a `Row`, which only that file makes: a call's name finds one or none,
and an address the Person typed is checked as a row's is.
`kernel/tests/architecture.rs` holds that no other file starts one. The
window starts none: it makes the arguments of one the Person sits at in a
Terminal, with the same options, held by
`platform/network/engine/fixtures/ssh.json`.

`network.bring` brings a machine of `hosts.toml`, by its row's name, and
holds the window there while it is heard (`engine/src/bringing.rs`,
#3380). A row not brought yet is asked by ssh how its Banda runs, which
is started where it may be; the window is paired there by the login, and
the host key it said and the device are kept in `brought.json`, so it is
asked so once. While the row goes to that same ssh address, the device
that brought it reaches it by the roads the machine says it has. The
pairing stays in `brought.json` and puts nothing in `handed.json`. A
machine known to the network goes by its log, even after removal.
It is held as `network.hold` holds any machine, with ssh as the last road (`engine/src/by_row.rs`): asked 3 s after the others, or as they
come to nothing, beside them, as it may wait for the Person, with waits
of its own, 2 s doubling to a minute; each window that brings it has it
go now. A line stays as the record here changes or the door there closes
its session, as once the two became one network: what the page asks there
is not cut. The first welcome is taken, and a
road by ssh goes to the door on the tailnet once that answers, as one by
a relay does. An engine stopped there as asked is started only by the
Person's gesture (`start`), which stands until it was live; one that
went otherwise is started. A door
that knows the window no more, or by another id since the two became one
network (#3352), pairs it once more by the login. A host key another row
proved is refused: the window has one key at every door. If the door
confirms a removal and ssh also refuses, the window keeps the signed
removal, which a fresh invitation ends in the same row. The door can sign the same
answer over the ssh forward. A pairing conflict from the login alone
cannot confirm a removal (#5056). Its word is
`Held`'s, with Tailscale's sign-in link while ssh waits for it
(`sign_in`) and `stopped`. Each ssh of `bring` waits ten minutes for that
sign-in, the line's too: once it is live, the hold's own pings, not
ssh's, end the line of a machine gone silent. Only the Person's gesture on this machine
brings one: the method is `here`, has no pass and takes the key of this
machine's own window, or of a `banda` CLI the Person paired here, so no
Agent and no device at the door has this machine start an ssh.

The CLI is a device of this machine, kind `cli`, from no page
(`engine/src/there.rs` of the program, #3380, E): it adds itself once,
and `banda pair` and `banda --host` are `network.bring` by its key, which
pairs it there by the login as a CLI and holds it there as the window, its
hold's session coming from no page. The CLI then says hello at the
address the hold gives, as that device. What a `banda` from before kept in
`cli-hosts.json` is handed to the engine once (`was`), and an engine from
before E, which refuses the CLI's key, leaves `--host` the door through
ssh that file kept.

What else the Person asks of a machine by ssh is the engine's too
(`engine/src/trying.rs`, #3380), each a method of the same kind:
`network.try_ssh` says what is at an address and starts nothing there;
`network.install` runs `scripts/install.sh` there, the copy this engine
carries, for its own channel and version, and goes on though no window
hears its lines (`network.installing`) until it ends or
`network.cancel_install`; `network.stop_there` stops the Banda of a row;
and `network.open_port` has a port of a row's machine open on this
machine's loopback while it is heard, the same port where it is free. It
waits for no sign-in, and its ssh ends after some 15 s of silence.

A machine says where its door is served in the network's log, an entry
`doors` it signs (ADR 0164, decision 8): asked of Tailscale as the
serving settles, written only where the log says otherwise, and said
again in a network it joins. The same entry says the relay its
`machine.toml` names, as an origin, said again as it changes; an entry
from before says none (ADR 0164, decision 3, as amended 2026-12-12).
`network.members` streams the network's machines, each with its host
key, name, doors and relay, to whoever may read this machine; one who
only reads is told of this machine alone. The page
this machine serves may connect to those doors. `network.machines` gives
a device each machine it reaches with its relay too: the member's, else
the one it was handed by (`network.hand`), kept as an origin.

A machine that joined says the ID its owner goes by on it, an entry `owner`:
the one it minted before, which the Projects it began keep wherever they are
moved (#5215); and the ID of each network it began itself after another
removed it. It says it as it joins, or as it next starts where it joined
before there was one (`Log::say_owner`). The entry counts while the machine
signs, of itself alone, and stays once it is removed; no machine takes
another's along to a network it joins or begins next. The kernel hears each
(`Devices::whose_network`), the network's own first, those there are
before any Project opens (#5272).

A machine says the logins its Harnesses hold in the log too, an entry
`logins` (ADR 0174): who, at which Harness, and what its Account is
called and drawn as and when it was named, never a token, a folder or an end. The harnesses
module says them through `Paired::say_logins`, written as the doors are,
and reads every machine's through `Paired::logins`; this module only
keeps them.

The Person's Quiet is an entry too, `quiet` (ADR 0181;
`engine/src/quiet.rs`): until when, or until turned off, and when it was
set. Any machine says it, and the last by `at` holds on every machine.
`network.quiet` sets it, from a window, a tab or the CLI, and writes it
only where it changes what the log says, while the log is under half
full; past that it holds on this machine alone, and `here_only` says so.
`network.quieted` says it now and as it changes, for `notifications` to
read: this module is the log's one writer. Both act on the caller's own
Quiet, a right of their own (`Read`, ADR 0179 decision 14's third
column): the owner's, by the ID this machine minted or the network's
Person, goes through the log as above; any other member's, a viewer's
too, is kept on this machine alone, in `members-quiet.json` (put aside
as `members-quiet.unread` where it does not read), and silences them and
no one else (ADR 0181, decision 5). Whose Quiet a call acts on, the
kernel says (`Call::own`), so the network's Person is the owner wherever
its table of names says so. An Agent's is its Person's, as they do with
the bell (ADR 0162): it reads theirs anywhere, and sets it where they
trust its Project; the module takes only the road that Person's Quiet
goes. A member taken out loses theirs as their devices go
(`Devices::members`), and what they read of it ends.
Whether a call is pushed to a Person's devices is the `notifications`
module's to decide ([ADR 0196](../../docs/adr/0196-who-is-told-of-a-call-and-on-which-device-is-decided-on-the-machine.md)):
this module (`engine/src/front.rs`) gives it the facts by Person, whose each device that takes
pushes is (`Paired::pushed`), whether they look at Banda on one of theirs
(`Paired::looking`) and whether their Quiet holds (`Paired::quiet_holds`),
and sends the push (`Paired::push`). Both ends use
`banda_link::push_record` for the Web Push record key and nonce. The
VAPID header comes from `banda_link::vapid`, also used by a phone
returning its endpoint to the push service (ADR 0204).

One bell sets Quiet on the team machines too (#2867). The hold
(`network.hold`) registers a team's machine as the device it is there,
by the machine's name: through its relay as it keeps the relay's port,
and live at its door on the tailnet by `Dialler::team_at`
(`network.team_door` says the same, a call only a program on the
machine makes, marked `here`; main calls it no more). Either way such a
machine is a `TeamDoor` (`Paired::team_doors`), with the door on the
tailnet it is live at now, forgotten once its relay is dialled again; the engine goes there
first, and through the relay line where that door did not take the
Quiet or there is none, by the one go (`first_road`). This module
(`engine/src/carry.rs`) follows the Person's Quiet and sets it at each
team door as that device, by the key whose seed main handed; the engine
says the door's hello (`engine/src/hello.rs` of the `banda` crate,
`Client::at_door` with the app's origin, as the device was paired from
the window's page). It carries the `at` the Quiet was set at:
`network.quiet` takes an optional `at`, up to a day past the machine's
clock, and a Quiet carried so holds only if it is newer than the one
held there. Machines of this machine's own network are not carried to:
its log carries it there. `Quieted.carried` says, beside the Quiet
carried, how it stands at each: `holds`; `later`, where a Quiet set
there since holds; `missed`, asked again once each time a connection to
it is made again; or `refused` with its words (a Banda there from
before S3d, or the Person is no member there now; not asked again for
that Quiet, as a refusal that may pass later is `missed`).

What it does not hold:

- a team machine the window has not reached through its relay or at its
  door on the tailnet since the engine started gets nothing until it
  does: one reached by an ssh forward alone is not, and the seed is never
  written;
- a door on the tailnet is taken as main says it, checked only for its
  form (`door_at`): its hello proves the host key there, and a wrong one
  costs a try before the relay;
- nothing is read back: a Quiet turned off at the team machine's door,
  from a phone, is not learned by the Person's own engine, whose bell
  still says it until it ends; a carry sent again after it loses to its
  newer `at`;
- an engine there from between S3d and #2867 takes a carried Quiet as
  set now, as it knows no `at`: there a carry sent again can turn on a
  Quiet turned off at its door since.

`network.nearby` lists the other computers of the tailnet whose door, on
that same port, answers with a Banda engine's line: each one's name, door
and host key, a suggestion and never a trust (ADR 0152, decision 5;
`engine/src/nearby.rs`). Add a machine shows them; a click asks at that
door.

Another of the Person's machines that brings a Task or a Project here is
a guest (ADR 0125): `network.expect` lets its host key in for one move
into one Project, a day at most, and the kernel holds it to the methods a
move needs. Each move is a guest of its own (#3717). A Project's move asks
`moves: true`: only that guest reaches the kernel's methods of a move,
`projects.take_piece`, `arrive` and `landed` (#3596). Whether the machine
signs for the network, by the key its door proved, says how the Project
lands: one from outside the network lands as a restored one.

## Where things are

- **`engine/`**, its part in the engine. The head of `engine/src/lib.rs`
  says what it does and why, and its `methods!` table there is its contract.
- **`app.toml`**, what no code says ([how a module declares
  itself](../../apps/README.md)).

The dial's settings (the ALPN, an endpoint's bounds, how long a dial
waits) are not written here: `engine/` reads them from the link,
[`platform/link`](../link/src/lib.rs), the leaf a phone's frame dials a
door with (ADR 0202, decisions 4 and 9), so a door and what dials it
cannot differ. The link takes nothing of this module.

## Checks

`engine/tests/architecture.rs` holds the module's internal borders
(`scripts/check.sh borders`): every file in `engine/src/` belongs to one
bounded context (`core`, `membership`, `reach`, `provision`, or `push`),
`network-core-files` and cross-context module edges
(`network-context-edges`) only fall, the signed log (`log.rs`) names no
other module of the crate, and `push.rs` stays isolated from the other
contexts.

## Its decisions

[The index](../../docs/adr/README.md) says which of them still bind.

- [ADR 0124](../../docs/adr/0124-every-client-reaches-every-machine-by-one-road-at-its-door-by-its-own-key.md): Every client reaches every machine by one road: at its door, by its own key
- [ADR 0125](../../docs/adr/0125-the-engines-carry-a-task-s-move-and-the-window-may-close.md): The engines carry a Task's move, and the window may close
- [ADR 0152](../../docs/adr/0152-a-device-joins-a-machine-by-asking-at-its-door-and-an-invitation-carries-the-door.md): A device joins a machine by asking at its door, and an invitation carries the door
- [ADR 0164](../../docs/adr/0164-the-person-s-machines-and-devices-are-one-network-kept-in-a-signed-log-on-every-machine.md): The Person's machines and devices are one network, kept in a signed log on every machine
- [ADR 0202](../../docs/adr/0202-the-phone-is-a-native-frame-and-a-pane-in-it-is-the-page.md): The phone is a native frame, and a Pane in it is the page

[The architecture](../../docs/architecture.md#modules) is the map this page
is one part of. A change to this part changes this page in the same PR.
