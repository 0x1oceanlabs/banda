// The page's worker in a browser (ADR 0124, decision 10; SE7): it shows
// what a machine pushed to this device while the page is not open, and
// brings the page up on a tap, at what the push told of. It keeps no file
// of the page: the door
// serves those, as ever. The browser has opened the push already, with
// the keys this device handed the machine.

self.addEventListener("install", () => self.skipWaiting())
self.addEventListener("activate", (event) =>
  event.waitUntil(self.clients.claim())
)

self.addEventListener("push", (event) => {
  // What the devices module's `Pushed` has.
  let said = {}
  try {
    said = event.data?.json() ?? {}
  } catch {
    // A push that does not read still shows: the browser asks for one.
  }
  event.waitUntil(
    takeBack(said).then(() =>
      self.registration.showNotification(said.title ?? "Banda", {
        body: said.body,
        tag: said.tag,
        icon: "./icon-192.png",
        data: { to: said.to, by: said.calls?.[0], at: said.at },
      })
    )
  )
})

// Takes back what this device shows of the push's Task, under `<Task>` or
// `<Task>:<call>`, that calls no more as the machine sent it: it was
// answered. What was shown of a later moment stays, as a push may come
// late; and so does all where the machine does not say what calls. One
// under the push's own tag is replaced by it, so it is not closed first.
async function takeBack({ tag, calls, at }) {
  if (!tag || !calls) return
  const taskOf = (tag) => tag.split(":")[0]
  const shown = await self.registration.getNotifications()
  for (const one of shown) {
    const { by, at: since } = one.data ?? {}
    if (
      one.tag !== tag &&
      taskOf(one.tag) === taskOf(tag) &&
      by &&
      !calls.includes(by) &&
      since < at
    )
      one.close()
  }
}

self.addEventListener("notificationclick", (event) => {
  event.notification.close()
  const to = event.notification.data?.to
  event.waitUntil(
    (async () => {
      const pages = await self.clients.matchAll({
        type: "window",
        includeUncontrolled: true,
      })
      const page = pages[0]
      if (!page) return self.clients.openWindow(to ?? "./")
      // The page goes there itself (`PushTap.tsx`): it is not loaded
      // again for it.
      page.postMessage({ to })
      return page.focus()
    })()
  )
})
