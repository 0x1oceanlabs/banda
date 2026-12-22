# Clock

`apps/clock`, an App. The Bar can show the day and time using this
device's clock and language. Click the clock for a calendar with week
numbers. The clock starts in the Edit bar tray (#2742, row 57). Drag it
onto the Bar to show it. A saved position for `clock.now` still works
unless the same file also lists it in `[bar]` `off`.

## Where things are

- **`pane/`**, its part in the page: one `defineModule` in
  `pane/src/index.ts`, with its Panes, actions and widgets.
- **`app.toml`**, what no code says ([how a module declares
  itself](../../apps/README.md)).

[The architecture](../../docs/architecture.md#modules) is the map this page
is one part of. A change to this part changes this page in the same PR.
