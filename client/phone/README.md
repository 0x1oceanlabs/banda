# The phone's frame

Banda on a phone: a native frame, one code for iOS and Android, written
with Expo and React Native
([ADR 0202](../../docs/adr/0202-the-phone-is-a-native-frame-and-a-pane-in-it-is-the-page.md)).
The frame draws the phone's own screens; a Pane in it is the page
(`client/web`'s one Pane with no shell). Today it pairs with a machine by
an invitation, shows the live list of that machine's Tasks, and opens a
Task as the page under a bar of its own.

## What is where

| Part | What it does |
| --- | --- |
| `src/start.ts` | The start: the link, and the client set on its ports. A link that does not start is said, and started when the Person asks again |
| `src/link.ts` | The client's ports on the link: `runsOn` takes its socket, its checks and its origin from here. No word of the protocol |
| `src/pairing.ts` | Reads an invitation's link, asks at the door with the contract's `askAtDoor`, keeps the pairing |
| `src/tasks.ts` | Each Project's `agents.tasks`, read again as its Agents say anything. A row is the contract's `ListedThread`: the frame keeps no model of a Task |
| `src/words.ts` | The frame's own words: what a row says, how long ago, where a Task stands, why there is no link |
| `src/look.ts` | The look, written once (#4494): the Banda look's colours for the system's light and dark, its type scale and lengths. A test refuses a colour or a length anywhere else in the frame |
| `src/glass.tsx` | Glass, the control layer's material, and never the content's: the system's Liquid Glass where the phone has it (`expo-glass-effect`), a solid material where it does not, Android among them |
| `src/icons.tsx`, `src/marks.ts` | The frame's few icons, and Banda's Mark by the state it shows. `scripts/marks.mjs` writes the Marks from the kit's drawing (`docs/design/kit/mark.js`), and a test holds them to it |
| `src/frame.tsx` | The screens: pair, then the machine's screens side by side, the list of Tasks and a Task beside it, paged by a swipe |
| `src/screens.ts` | The list's groups and a row's Mark, by where the engine says a Task stands (`stands`), and what the second screen holds (the Task chosen, else the first that waits, else the latest; or a Task being started), the count beside its back, and the page's route to it |
| `src/task.tsx` | The second screen: the frame's bar, with the title the page says, over the page, over the message box. One view of the page serves every Task: its route changes |
| `src/message.tsx`, `src/box.ts` | The message box and its rule: what is written, what is on its way, what did not go. The page sends it (`Bridge.written`): the frame asks the machine to send nothing, and a test holds that |
| `src/losses.ts`, `src/drafts.ts` | Behind, the phone has no link (ADR 0202, decision 7): the app's state pauses the link, which then closes each socket asked of it, the frame's and the page's alike, and in front the frame's session dials at once. What is written and not sent is kept by Task in a file of the app's own, so it outlives the app; the phone sends none of it later by itself (#4457) |
| `src/push.ts` | Pushes (#4462): how they stand on this phone, the address Banda's gateway gives for the system's token and the device's push key, and the same `Subscription` a browser says to each machine (`network.push_to`). Who is told and the words are the machine's |
| `src/page.ts` | The app's side of the bridge to the page (`@banda/contract/phone`): its place, its hello's signature, its sockets on the link, and what the Person wrote, told to the page |
| `modules/banda-link` | The native module over `platform/link/ffi`: one call of the crate each, and where the device's seed is kept |
| `modules/banda-page` | The page's native view: a WebView of the app's own, which serves the page's files from the app and hears its main document alone |
| `fixtures/page` | A fixture that stands for the page's files and only tries the bridge (`BANDA_PAGE=fixtures/page`) |

The client is the window's: the same `Engine` of `@banda/contract` and the
same `@banda/core`, read where they lie in the repository. A retry, a lost
answer and a subscription's return are theirs, written once.

The device's key is an Ed25519 seed. On Android it lies in the app's folder
sealed by an AES-GCM key of the Keystore; on iOS it is an item of the
Keychain, this device's alone. The pairing (the device, the host key, the
machine's address) is a text in the app's folder, and is no secret.

## Pushes

A machine pushes to a phone as it does to a browser: a body sealed to keys
the device made (RFC 8291), signed with the device's push key, to an
address the device named. A browser has that address from its own push
service. A phone has the system's (FCM on Android), which takes messages
only from who holds its project's key: Banda's gateway, a push service as
RFC 8030 has one, which carries the sealed bytes and cannot open them
(ADR 0081, decision 6; its code is Banda Cloud's, ADR 0180).

- **The keys** are made and read by the link alone (`platform/link`,
  `push`), and kept as the seed is: on Android a text in the app's folder
  sealed by a key of the Keystore (`PushKeys.kt`). The frame has only
  what a machine is told of them.
- **A push is opened where it lands,** with the app not running: on
  Android in the handler of a data message (`Pushes.kt`), by the link's
  one function. It shows in the machine's own words, under the push's
  tag, and takes back what the same Task shows that calls no more, as
  the page's worker does in a browser. One that does not open shows as
  "A Task needs you".
- **The tap** goes to the push's Task, on the second screen (`tapped`).
- **The Person is asked once,** on the screen a paired phone first shows,
  and the system asks only from its button.

A build takes pushes only where it is given both: `BANDA_PUSH_GATEWAY`,
the gateway's origin, and `BANDA_GOOGLE_SERVICES`, the path of the
Firebase project's `google-services.json`. That file is never in the
repository: a path inside it fails the build. With either unset the app
builds all the same, takes no pushes, asks the Person nothing, and says
so in its log alone. iOS takes none yet.

## The page in the frame

The page is a second session of the same device (ADR 0202, decisions 3 to
6). It has no key and no link: across the bridge it asks the app where its
engine is, for its hello's signature and for its sockets, and the app
carries a socket's text without reading it. What crosses is written once,
in `@banda/contract/phone`. The app's side holds five rules, each with a
test in `src/page.test.ts`:

- **The device's key signs one thing for the page:** its hello to the door
  of the machine the phone paired with, from the link's origin
  (`helloTo`). The page never pairs.
- **A socket opens to that machine alone,** on the link's one connection
  to it, beside the frame's own session.
- **One origin is said at the door,** the link's (`ORIGIN`), by the frame's
  sessions and the page's. It is not the document's own.
- **Only the main document is heard.** The native view serves the page's
  files from the app at one origin of its own (Android:
  `https://page.banda.invalid` by a request it answers itself; iOS: the
  scheme `banda-page`), never from `file://`. Each load of the main
  document has a new token, made before its scripts by one the WebView
  runs as the document begins, and said to the app by the main frame
  alone. The view hands on what the main frame alone
  wrote, and writes back only to the document whose token a line was
  meant for. A load, or the renderer's death, ends the sockets and asks
  of the document before. No link takes the view to another origin: one
  that would is refused, in this slice with no word.
- **A renderer that died is the frame's to bring back.** The view says
  so and shows nothing more; the Task's screen makes a new view, when the
  app is in front, and after three deaths in a row says so and asks
  (`deaths` in `src/page.ts`).

In the page, the bridge is `window.bandaPhone`, there before any of its
scripts: `token`, `say(line)` to write a line to the app, and `hears`,
which the page sets to take a line from it.

`scripts/page.sh <android|ios> [folder]` copies the page as built into
that system's app; with no folder it builds `client/web` and takes its `dist`, the page's one build.
The sources' maps and the window's release channels stay out of the app.

## Outside the pnpm workspace

`pnpm-workspace.yaml` leaves this package out (`!client/phone`), and it has
a lockfile of its own: in the workspace, React Native's tree changed what
23 other packages resolve (#4307). Two things follow.

- **Its install runs under the repository's settings.** pnpm reads the
  root's `pnpm-workspace.yaml` from here, so the supply-chain policy,
  `allowBuilds` and the overrides are one text. The package has no
  `pnpm-workspace.yaml`, `.npmrc` or `pnpm` field of its own, and
  `src/architecture.test.ts` refuses one.
- **The root's `pnpm -r` does not reach it.** `scripts/check.sh ts` installs
  it and runs its types and tests after the workspace's. The root's
  prettier and eslint do cover its files.

`metro.config.js` makes every `react` in the bundle the frame's one: the
core's bindings would take the window's from their own folder.

## Checks

`pnpm typecheck` and `pnpm test` here, after the repository's own
`pnpm install`. The tests run the real `askAtDoor` and the ports over a
link with no phone under it (`src/testing.ts`), and hold the borders: the
frame imports `@banda/contract` and `@banda/core` and nothing of the page,
the window or a module's Pane, and names no iroh.

## Building an app

No app is built in CI. By hand, on a server and not a laptop:

```sh
client/phone/scripts/android.sh              # an arm64 release APK, debug-signed
client/phone/scripts/ios-device.sh UDID TEAM # on a Mac, in its own terminal
client/phone/scripts/ios-run.sh UDID         # starts it there; over ssh too
client/phone/scripts/ios-sim.sh UDID         # the simulator, signed ad hoc; over ssh too
```

Each builds the link first (`link-android.sh`, `link-ios.sh`) into the
native module's `prebuilt/`, then writes the native project from `app.json`
(`expo prebuild`): `android/` and `ios/` are never kept.

## Not here yet

The third screen, a Task's tabs (#3573), the Agent's picker of a new
Task, what the frame does when the system takes its sockets away, notifications, a
scanned invitation (it is pasted), a release's version said at the door:
the slices of #2993.
