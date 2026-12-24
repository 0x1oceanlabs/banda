<!-- Written by `cargo test -p banda-sharing` from platform/sharing/engine/src/events.rs and network.md: do not edit. -->

# What Banda sends

Banda reports nothing about you or your work unless you turn it on, in the first run's question or in Settings → Sharing (ADR 0039), or press Send on an issue with no GitHub to file it (ADR 0172). Then it sends these events to PostHog in the US, and no others. Each is kept on your computer first, and Settings → Sharing → "Sent by Banda" shows its exact JSON. A Banda run from a checkout, CI and the tests never send, nor a run with `BANDA_SHARING=0`.

What no event holds: a Task's title or words, prompts, answers, paths, addresses, a Project's name, git, the time of day, your IP; but what an issue says, you read and sent.

## What Banda fetches, whatever Sharing says

Banda fetches these by itself. Each server sees your address, as with any download. None is told anything of your Projects, and from version 0.5811.0 none is told an ID. Until then the window's updater sends GitHub a random ID of the install when a new version is out.

| What | From | When | What it tells | How to turn it off |
|---|---|---|---|---|
| Banda's newest version | `api.github.com`; a newer version, from GitHub's downloads | A minute after a start, then hourly. Not where your Linux's package manager updates Banda | Banda's version, and as it downloads, your system | Settings → Machines → **Restart for updates**: Off |
| The ad blocker's lists | `raw.githubusercontent.com` | As the window starts and while it is open, before you open a page, when it has none or they are over a day old | Nothing about Banda or you | Settings → Browser → **Block ads and trackers** |
| A spelling dictionary | Google's `gvt1.com` | On Linux, as the window starts, when it keeps none for your language. Perhaps on Windows too, for a language the system cannot check | Your system's language, and the versions of Banda and Chromium | Settings → Browser → **Check spelling** |

## What Banda asks for once you use it

Banda asks for these by itself too, but only once the thing is there: a Project, an Agent signed in, a second machine. What you or your Agents ask for outright, such as a page opened, a `git push` or an App installed, is not listed, nor what an Agent's own program sends its provider.

| What | To whom | When | What it tells | With whose sign-in | How to turn it off |
|---|---|---|---|---|---|
| New commits of a Project's branch | The Project's own git remote | Every 30 seconds while a window shows its git status, up to 15 minutes apart while that fails; and as a Task starts in a Copy | Which repository and branch | Yours, as git has it; on Linux, for a Project you trust at github.com, your token from `gh` | No setting |
| A Task's pull requests, and what a number in it such as `#12` names | GitHub | While a window is open, or a Task waits on one: every minute, or every five once nothing changed for half an hour. Once more as its Project opens, a Turn starts or ends, or a push goes. A number, as it is shown | Which repository, pull requests and numbers | Yours, from `gh` | No setting |
| How much of your plan is spent | Anthropic for Claude Code. For Codex and Antigravity CLI their own program is asked, which asks its provider | Every 15 minutes while a window is open, for each Agent signed in on this machine, used in Banda or not; with none open, while it works | Your account | The Agent's own | `read = false` under `[limits]` in `harnesses.toml` |
| Updates of the browser extensions you added | Google | As the window starts, then every few hours | The extensions' IDs, your system, Chromium's version, and a random ID of this run of the window | None | No setting |
| Homebrew's update, on a Mac where Banda updates through Homebrew | Homebrew and GitHub | When a new version of Banda is out | What Homebrew tells | None | Settings → Machines → **Restart for updates**: Off |
| The Chromium your Agents' tabs run in | Google's storage | On the first use, and again when an update of Banda brings a newer one | Which version | None | No setting |
| The ad blocker's lists for your Agents' tabs | GitHub, at `raw.githubusercontent.com` | As an Agent opens its first tab, when the machine has none or they are over a day old | Nothing about Banda or you | None | `blocker = false` in that machine's `browser.toml`, which Settings → Browser → **Block ads and trackers** writes in a window on it; under `[agents]`, for Agents' tabs alone |
| Notices to a phone or a browser | The push service that device named: a browser's own, or for a phone Banda's gateway, which hands it to Google | When Banda tells you something and you are not looking | Which device, and that something came; what it says is sealed to the device | A key of the device's | Turn notices off on the device |
| A phone's address for its notices | Banda's gateway | While its notices are on: as the app starts, and about once a day | The phone's push token from Google, and its public push key | A key of the phone's | Turn notices off on the phone |
| The machines near, which Add a machine offers | Each computer online on your tailnet | As Settings → Machines opens | Nothing but the request | None | No setting |
| A machine you added, shown in the window | That machine: over your tailnet, through its relay, or by ssh at the address you gave | While a window is open | What the window shows of it, and what you do there | The device's key; for ssh, your own | Settings → Machines → **Remove…** |
| What your machines tell each other | Your other machines, over your tailnet or a relay. A team's machine you joined is told your Quiet alone | As it changes, and every 10 minutes | Your machines and paired devices; the accounts your Agents are signed in to, by name and email, never a token; your Quiet; the public keys that seal your backups; and the messages their Tasks send each other | The machine's key | Settings → Machines → **Remove…** → From your network, for good |
| Machines reached through a relay | The relay set for the machine, and the one each machine you added is reached at | While Banda runs | The keys and addresses of the machines and the devices paired with them, and when and how much they talk; not what they say | The machine's key | Take the relay out of `machine.toml`; for another machine's, remove that machine |

## Every event

| Field | What it is |
|---|---|
| `api_key` | Banda's PostHog project's token. It is public: with it anyone can send, no one can read. |
| `event` | The event's name. |
| `distinct_id` | The random ID, made when sharing turns on and erased when it all turns off. It is not you. |
| `properties.$process_person_profile` | Always `false`: PostHog keeps no profile of a person. |
| `properties.$geoip_disable` | Always `true`: PostHog derives no place from the address. |
| `properties.version` | Banda's version. |
| `properties.commit` | The commit of Banda's source that version was built from. |
| `properties.date` | That commit's date. |
| `properties.channel` | `stable` or `dev`. |
| `properties.os` | `linux`, `macos` or `windows`. |

## `$exception`

While **Send problem reports** is on: a Problem, once per fingerprint, version and day.

| Field | What it is |
|---|---|
| `properties.$exception_fingerprint` | What tells this Problem from another, from its kind, message and frames. |
| `properties.$exception_list` | What broke: its type, its message with paths and addresses taken out, and its frames, as Banda's own files and lines. |
| `properties.source` | Which part of Banda broke: `page`, `main`, `engine` or `crash`. |

An example:

```json
{
  "api_key": "phc_tf7tVXvPn4DyjtNhwGFYggUcKiyfS4ZWYbhgeBuCem7e",
  "distinct_id": "<a random ID>",
  "event": "$exception",
  "properties": {
    "$exception_fingerprint": "3124d1bf35ad",
    "$exception_list": [
      {
        "mechanism": {
          "handled": false,
          "synthetic": false
        },
        "stacktrace": {
          "frames": [
            {
              "filename": "client/web/src/browser/Tabs.tsx",
              "function": "Tabs",
              "in_app": true,
              "lineno": 41,
              "platform": "custom"
            }
          ],
          "type": "raw"
        },
        "type": "TypeError",
        "value": "Cannot read properties of undefined (reading 'tabs')"
      }
    ],
    "$geoip_disable": true,
    "$process_person_profile": false,
    "channel": "stable",
    "commit": "4f1c2d3e5a6b7c8d9e0f1a2b3c4d5e6f7a8b9c0d",
    "date": "2026-11-03",
    "os": "linux",
    "source": "page",
    "version": "0.2.0"
  }
}
```

## `day`

While **Send usage counts** is on: once a day, the UTC day before, if it was on all that day and something was counted.

| Field | What it is |
|---|---|
| `timestamp` | That day's midnight, UTC: when it went says no time of day. |
| `properties.day` | The day it counts. |
| `properties.locale` | The system's language and the country in it, from your settings. |
| `properties.country` | The country in the locale. |
| `properties.threads` | The Tasks started that day, by Agent. |
| `properties.turns` | The Turns started that day. |
| `properties.panes` | The Panes opened that day, by kind. |
| `properties.projects` | How many Projects there are. |
| `properties.workspaces` | How many workspaces hold a Pane. |

An example:

```json
{
  "api_key": "phc_tf7tVXvPn4DyjtNhwGFYggUcKiyfS4ZWYbhgeBuCem7e",
  "distinct_id": "<a random ID>",
  "event": "day",
  "properties": {
    "$geoip_disable": true,
    "$process_person_profile": false,
    "channel": "stable",
    "commit": "4f1c2d3e5a6b7c8d9e0f1a2b3c4d5e6f7a8b9c0d",
    "country": "DE",
    "date": "2026-11-03",
    "day": "2026-11-03",
    "locale": "de_DE",
    "os": "linux",
    "panes": {
      "agents.task": 6,
      "terminal.terminal": 3
    },
    "projects": 2,
    "threads": {
      "claude": 4,
      "codex": 1
    },
    "turns": 31,
    "version": "0.2.0",
    "workspaces": 3
  },
  "timestamp": "2026-11-03T00:00:00Z"
}
```

## `issue`

When you press **Send** on an issue your Agent drafted and there is no `gh` signed in to file it on GitHub: it goes to Banda's team instead, whatever is on, with a random ID of its own (ADR 0172).

| Field | What it is |
|---|---|
| `properties.title` | The issue's title, as you sent it. |
| `properties.body` | The issue's text, as you sent it. |
| `properties.fingerprint` | The Problem it is about, or empty for an issue about none. |
| `properties.comment_on` | The issue on GitHub it adds to, or `null` for a new one. |

An example:

```json
{
  "api_key": "phc_tf7tVXvPn4DyjtNhwGFYggUcKiyfS4ZWYbhgeBuCem7e",
  "distinct_id": "<a random ID of its own>",
  "event": "issue",
  "properties": {
    "$geoip_disable": true,
    "$process_person_profile": false,
    "body": "What was wanted: … What I met: … What would help: …\n\nDrafted by an Agent in Banda 0.2.0, linux",
    "channel": "stable",
    "comment_on": null,
    "commit": "4f1c2d3e5a6b7c8d9e0f1a2b3c4d5e6f7a8b9c0d",
    "date": "2026-11-03",
    "fingerprint": "",
    "os": "linux",
    "title": "banda call takes the params of another method and says nothing",
    "version": "0.2.0"
  }
}
```
