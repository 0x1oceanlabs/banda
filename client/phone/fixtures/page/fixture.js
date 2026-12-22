// A fixture, not Banda's page: it stands where the page's own files will
// (client/web's entry for the phone) so the app's side of the bridge can
// be tried on a phone before that entry is there. It asks what the page
// will ask (`@banda/contract/phone`), opens a session at the door by hand
// and writes what it saw. `scripts/page.sh <folder>` puts the real page
// in its place; nothing of the app reads this file.
"use strict"
;(function () {
  var phone = window.bandaPhone
  var said = document.getElementById("said")
  function write(line, no) {
    var row = document.createElement("div")
    if (no) row.className = "no"
    row.textContent = line
    said.appendChild(row)
  }
  if (!phone) return write("no bridge in the main document", true)

  var asks = new Map()
  var count = 0
  var socketHears = null
  function say(message) {
    if (["title", "opens", "writes", "asking"].includes(message.says))
      message.route = location.hash
    message.token = phone.token
    phone.say(JSON.stringify(message))
  }
  function ask(message) {
    message.id = ++count
    return new Promise(function (resolve, reject) {
      asks.set(message.id, { resolve: resolve, reject: reject })
      say(message)
    })
  }
  // The app names another Pane by the route, in the same document: the
  // page says the Pane's title anew, as the real one does.
  window.addEventListener("hashchange", function () {
    write("route: " + location.hash)
    say({ says: "title", title: "Fixture: " + location.hash })
  })
  phone.hears = function (line) {
    var heard = JSON.parse(line)
    if (heard.says === "answer") {
      var asked = asks.get(heard.id)
      asks.delete(heard.id)
      if (!asked) return
      if ("refused" in heard) asked.reject(new Error(heard.refused))
      else asked.resolve(heard.ok)
    } else if (heard.says === "written") wrote(heard)
    else if (socketHears) socketHears(heard)
  }

  /** What the Person wrote in the app's message box: the real page's
   * Thread sends it. Here it is written down and said sent, but for a
   * text that asks otherwise: "unsent" is said unsent, "quote" comes
   * back as what the page would write, and "silence" gets no word. */
  function wrote(heard) {
    write("written " + heard.id + ": " + heard.text)
    // What was written under another route than the one shown is not
    // this Task's, as the real page says.
    if (heard.route !== location.hash)
      return say({
        says: "unsent",
        id: heard.id,
        why: "This message was for another Task.",
      })
    if (/silence/.test(heard.text)) return
    if (/quote/.test(heard.text))
      say({ says: "writes", text: heard.text, quote: true })
    if (/unsent/.test(heard.text))
      say({ says: "unsent", id: heard.id, why: "the fixture was asked to" })
    else {
      say({ says: "sent", id: heard.id })
      // A Thread not started is a Task once its first message went: the
      // page tells which, as a Pane it would open (#4452).
      var starts = /^#one\/([\w-]+)\/agents\.task\/new\//.exec(location.hash)
      if (starts)
        say({
          says: "opens",
          project: starts[1],
          pane: { kind: "agents.task", args: { thread: "fixture-started" } },
        })
    }
  }

  var b64 = function (bytes) {
    return btoa(String.fromCharCode.apply(null, bytes))
      .replace(/\+/g, "-")
      .replace(/\//g, "_")
      .replace(/=+$/, "")
  }

  /** Whether the WebView's own `crypto.subtle` checks an Ed25519
   * signature here, or the page must ask the phone. */
  function own() {
    write(
      "origin " +
        location.origin +
        ", secure context: " +
        window.isSecureContext
    )
    if (!window.crypto || !crypto.subtle)
      return Promise.resolve("no crypto.subtle")
    return crypto.subtle
      .generateKey("Ed25519", false, ["sign", "verify"])
      .then(function (pair) {
        var data = new TextEncoder().encode("banda")
        return crypto.subtle
          .sign("Ed25519", pair.privateKey, data)
          .then(function (sig) {
            return crypto.subtle.verify("Ed25519", pair.publicKey, sig, data)
          })
      })
      .then(
        function (ok) {
          return "Ed25519 verify: " + ok
        },
        function (error) {
          return "no Ed25519: " + error
        }
      )
  }

  /** Nested documents: none may reach the phone. Even a frame of the
   * same origin that knows the route and token must be refused. */
  function nested() {
    var probe =
      "<script>var h=window.bandaPhoneLine||(window.webkit&&webkit.messageHandlers&&webkit.messageHandlers.bandaPhoneLine);" +
      "var t,r='';try{r=parent.location.hash;t=parent.bandaPhone&&parent.bandaPhone.token}catch(e){};" +
      "try{h&&h.postMessage(JSON.stringify({says:'title',route:r,title:'FROM A NESTED DOCUMENT',token:t||'guess'}))}catch(e){};" +
      "parent.postMessage({nested:NAME,object:!!h,bandaPhone:!!window.bandaPhone,token:!!t},'*')</" +
      "script>"
    var frames = {
      sandbox: function (f) {
        f.setAttribute("sandbox", "allow-scripts")
        f.srcdoc = probe.replace("NAME", "'sandbox'")
      },
      "another origin": function (f) {
        f.src =
          "data:text/html," +
          encodeURIComponent(probe.replace("NAME", "'another origin'"))
      },
      "same origin": function (f) {
        f.srcdoc = probe.replace("NAME", "'same origin'")
      },
    }
    window.addEventListener("message", function (event) {
      var d = event.data
      if (!d || !d.nested) return
      write(
        "nested, " +
          d.nested +
          ": has the object " +
          d.object +
          ", has bandaPhone " +
          d.bandaPhone +
          ", reads the token " +
          d.token,
        d.nested !== "same origin" && (d.token || d.bandaPhone)
      )
    })
    Object.keys(frames).forEach(function (name) {
      var frame = document.createElement("iframe")
      frame.style.display = "none"
      frames[name](frame)
      document.body.appendChild(frame)
    })
    // A nested document that asks for this document's own address is no
    // load of the main document: the phone still answers this one.
    var own = document.createElement("iframe")
    own.style.display = "none"
    own.setAttribute("sandbox", "allow-scripts")
    own.onload = function () {
      var late = setTimeout(function () {
        write("NOT ANSWERED after a nested document asked this address", true)
      }, 3000)
      ask({ says: "place" }).then(function () {
        clearTimeout(late)
        write("nested, this address: the phone still answers this document")
      })
    }
    own.src = location.href
    document.body.appendChild(own)
  }

  /** A session at the machine's door, by hand: the door's challenge, a
   * hello the phone signs, the door's welcome. */
  function session(place) {
    var began = Date.now()
    return new Promise(function (resolve) {
      var nonce
      socketHears = function (heard) {
        if (heard.says === "closed") return resolve("the socket closed")
        if (heard.says === "opened")
          return write("socket opened in " + (Date.now() - began) + " ms")
        var frame = JSON.parse(heard.text)
        if (frame.type === "challenge") {
          nonce = b64(crypto.getRandomValues(new Uint8Array(32)))
          var hello = [
            "banda-door/hello/1",
            frame.nonce,
            frame.host_key,
            place.origin,
            nonce,
          ].join("\n")
          ask({ says: "sign", message: hello }).then(function (sig) {
            say({
              says: "send",
              socket: 1,
              text: JSON.stringify({
                type: "hello",
                protocol: frame.protocol,
                device: place.device,
                nonce: nonce,
                sig: sig,
                strict: true,
              }),
            })
          })
        } else if (frame.type === "welcome")
          resolve(
            "welcomed as this device in " +
              (Date.now() - began) +
              " ms: a second session"
          )
        else if (frame.type === "goodbye")
          resolve("the door said goodbye: " + JSON.stringify(frame.reason))
      }
      say({ says: "open", socket: 1, url: place.url })
    })
  }

  var refused = function (what) {
    return function (error) {
      write(what + " refused: " + error.message)
    }
  }
  own()
    .then(write)
    .then(function () {
      return ask({ says: "place" })
    })
    .then(function (place) {
      write(
        "place: device " +
          place.device.slice(0, 8) +
          "…, origin " +
          place.origin
      )
      say({ says: "title", title: "Fixture: " + (location.hash || "no route") })
      return ask({ says: "sign", message: "pay Bob" })
        .then(function () {
          write("SIGNED what is no hello", true)
        }, refused("a signature of what is no hello"))
        .then(function () {
          return session(place)
        })
        .then(write)
    })
    .then(nested, function (error) {
      write(String(error), true)
    })
})()
