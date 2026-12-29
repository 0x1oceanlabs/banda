# Bytes

`platform/bytes`: the engine serves a file's bytes to a Pane by a token,
from the machine that has the file (ADR 0106, decision 6).
[The architecture](../../docs/architecture.md#modules) is the map this
page is one part of. A change to this part changes this page in the same
PR.

## What it does

The bytes behind those URLs are the engine's (`platform/bytes`; ADR
0106, decision 6). A Pane asks the engine of its session for a token,
`bytes.issue {path, use}`, with the right and the reach `files.read`
asks: held to the Project's folder unless its caller reaches the
machine's own, by the kernel's one rule (`Reach`,
`Call::reaches_whole`). A module's own file (`Bytes::page`,
`Bytes::file`) is its own to give, and asks no wall. None of them gives
an Agent a token (`for_a_window`). One function in
`@banda/ui/hooks/use-file-url` makes the URL that names it, as the
device port says (`Device.bytes`, P1-3): on the
desktop `app://files/<token>`, or `app://preview/<token>` for a page; in
a browser `<door>/b/<token>` and `<door>/p/<token>` at the door of the
machine whose engine gave it, the one that served the page or one it was
handed. Only the device's desktop adapter names `app://` in the page
(`client/web/src/architecture.test.ts`). Main relays those two hosts to the engine's `GET /b/<token>` and
`GET /p/<token>` (`relay` in `@banda/desktop-kit`), passing on only the
range and what tells a frame's navigation from a page's fetch, and
gives back the engine's answer as it came: main reads no file and finds
no Project's folder (`client/desktop/src/architecture.test.ts` holds it
to that). A token serves the one file it was given for, by its real
path, device and inode, through no link, for an hour or until the
engine restarts; `useFileUrl` keeps the Pane's path, never the URL, and
asks again before the hour ends and once the engine's boot changes.
Byte ranges let players seek without reading the whole file. The engine
serves any file, typed by its extension: text as plain text, so an HTML
file never runs, and what it does not know as bytes, each never sniffed
and sandboxed. No frame shows the byte host. The page reads its ranges
with `fetch`, as a PDF is read: the `app` scheme allows CORS, the engine
answers any origin, and the page's `connect-src` names the host.

Main also relays `app://files/<machine>/<token>` and
`app://preview/<machine>/<token>` to the engine of the machine they
name, `<machine>` being this device's name for it in `hosts.toml`,
through its forward as it listens now, so a link goes on working when
ssh comes back on a new port (`client/desktop/src/bytes.ts`). Such a
request waits while its machine is away, as a read may, and goes once
it is back; it never has a refused machine tried again, which only the
Person opening it does. The page knows which machine each session is:
`KeptHosts` hands each host's engine to `relayBytesFrom` with its name
as it makes it, and the device puts that name in the URL, which is never
kept (ADR 0106, law 2). So Files' previewers, Quick Look and a Thread's
media draw another machine's files from that machine. "Save a copy to
this Mac" is the window's `file.save-copy`, on a row of another
machine's in Files: the file's session gives the token, and the device's
`save_file` (`files.save` on the bridge) shows the system's save
dialog, then fetches the bytes by that URL and writes them whole where
the Person picked. It goes now or says why not, so a machine that is
away is told at once. Quick Look's Save of what a reply shows that is
no file, a table's CSV, a message's picture, a diagram, is the window's
`bytes.save`: the page hands the same `files.save` the bytes it holds, as
a `data:` URL of 50 MB at most, and no machine is asked.

A page among the Person's files, HTML or an SVG document, is shown by
the sandbox host, `app://preview` (ADR 0073, decision 5), by a token
given for a page. The engine answers a frame's navigation only, never a
page's fetch nor a picture (Electron's handler hears no `Sec-Fetch-*`,
so a navigation is what asks to be upgraded and names no origin), and
its response sandboxes the page whatever the frame says: `sandbox
allow-scripts`, never `allow-same-origin`, with `default-src 'none'`,
pictures inline or from the byte host, inline styles and scripts, and no
frame of its own. The page's `frame-src` names it, the one host a frame
shows.

At a door, `/p/` and `/b/` share their address with Banda's own page,
which holds its pairing and opens the API. No file there runs in that
origin: a page at `/p/` has no origin of its own (its sandbox, sent
however it is opened), and one opened by its address, by a browser that
says so (`Sec-Fetch-Dest`), gets nothing; a file at `/b/` runs no script.
A page's pictures come from `/b/` of the door it came from by `'self'`,
which Chromium matches by the page's address though its origin is no
one's (probed in Chromium 156; WebKit untried). Nothing a request says,
its `Host` neither, goes into a policy. The page served at a door
shows the bytes and pages of the other machines it was handed, as it
connects to them (`engine/src/page.rs`).

A module's own page may be given with a dress (`Bytes::page` and
`Dress`), as agents gives a Visual's: it is read whole at each serve,
with no range, the dress put in, and served under the module's policy in
place of the page's own, so a page kept long ago wears today's dress.
A module's own file it keeps with no extension, as agents keeps a
message's image, is given with the kind the module says it is
(`Bytes::file`: a picture, a video or a sound, at `/b/` for an hour).

Bytes go up the same way, beside the API rather than through it, so a
picture or a file is never base64 in a call (P4-2, #3135). The module
that takes them gives a ticket in its own command, with the right that
command asks and at most the size it allows (`Bytes::ticket`: a token
of 256 bits, one use, one Project, one Person, for an hour; for a
window, never an Agent, as the route is outside the fence). The device
sends the bytes with `PUT /u/<token>`, which any origin may, as the token
is the whole right: a browser at the door, the desktop through its host
`app://upload/[<machine>/]<token>`, which main relays to that machine's
engine as the bytes come (`@banda/desktop-kit`'s `files.ts`); they land in the Project's data, `received/`, under
a name the module makes, written to a `.part` and renamed once whole, so
a body cut short or past the size leaves nothing. The module then takes
them once by the same Project, Person and use, within
the hour after they landed, and the file goes. What no one takes goes
then, and so does a file older than an hour that a restart left.

A file the Person drops, on a Thread or on a terminal, is kept in one
place, whatever it was dropped on (#4600): `bytes.keep {name, data |
bytes}` puts it in the Project's data, `files/<ID>/<name>`, out of
the Project's folder and so out of git, and answers its absolute path,
which a message writes as `@path` and a terminal types (`kept.rs`).
`bytes.upload {size}` gives the window the ticket its bytes go up by, for
exactly that many bytes. A short upload fails, as does a long one. A
full disk or quota answers 507. There is no file size ceiling. The
engine moves the synced file from `received/` without reading it back
or writing a second copy. A preview or a model can have its own limits.
Inline base64, as an Agent sends, still has to fit one API message.
A Thread's session reads that folder as an extra root, and a move of a Task carries the
kept files its messages name. Nothing removes a kept file but its
Project's removal (#4604). The page keeps a dropped file by one helper,
`keepFile` in `@banda/ui/lib/upload`, the Thread's and the terminal's;
against an engine from before `bytes.keep` it calls `agents.keep`, which
is `bytes.keep` under its old name and gives its ticket by
`agents.upload {use: keep}`, for a window from before it too.
