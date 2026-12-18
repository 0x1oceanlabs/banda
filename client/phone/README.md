# The phone's frame

Banda on a phone: a native frame, one code for iOS and Android, written
with Expo and React Native
([ADR 0202](../../docs/adr/0202-the-phone-is-a-native-frame-and-a-pane-in-it-is-the-page.md)).
The frame draws the phone's own screens; a Pane in it will be the page
(`client/web`'s one Pane with no shell). Today it pairs with a machine by
an invitation and shows the live list of that machine's Tasks.

## What is where

| Part | What it does |
| --- | --- |
| `src/start.ts` | The start: the link, and the client set on its ports. A link that does not start is said, and started when the Person asks again |
| `src/link.ts` | The client's ports on the link: `runsOn` takes its socket, its checks and its origin from here. No word of the protocol |
| `src/pairing.ts` | Reads an invitation's link, asks at the door with the contract's `askAtDoor`, keeps the pairing |
| `src/tasks.ts` | Each Project's `agents.tasks`, read again as its Agents say anything. A row is the contract's `ListedThread`: the frame keeps no model of a Task |
| `src/words.ts`, `src/look.ts` | The frame's own words for where a Task stands and why there is no link, and its colours |
| `src/frame.tsx` | The screens: pair, then the Tasks |
| `modules/banda-link` | The native module over `platform/link/ffi`: one call of the crate each, and where the device's seed is kept |

The client is the window's: the same `Engine` of `@banda/contract` and the
same `@banda/core`, read where they lie in the repository. A retry, a lost
answer and a subscription's return are theirs, written once.

The device's key is an Ed25519 seed. On Android it lies in the app's folder
sealed by an AES-GCM key of the Keystore; on iOS it is an item of the
Keychain, this device's alone. The pairing (the device, the host key, the
machine's address) is a text in the app's folder, and is no secret.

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

A Task as the page, the message box, the mock's three screens, what the
frame does when the system takes its sockets away, notifications, a
scanned invitation (it is pasted), a release's version said at the door:
the slices of #2993.
