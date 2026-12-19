package so.banda.link

import expo.modules.kotlin.exception.CodedException
import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition
import java.io.File
import so.banda.link.uniffi.Hears
import so.banda.link.uniffi.LinkException
import so.banda.link.uniffi.linkClose
import so.banda.link.uniffi.linkHmac
import so.banda.link.uniffi.linkMachine
import so.banda.link.uniffi.linkOpen
import so.banda.link.uniffi.linkPause
import so.banda.link.uniffi.linkRandom
import so.banda.link.uniffi.linkSend
import so.banda.link.uniffi.linkSign
import so.banda.link.uniffi.linkStart
import so.banda.link.uniffi.linkVerify

/** What JavaScript catches: `error.code` names the link's error. */
class LinkCodedException(code: String, message: String?, cause: Throwable?) :
  CodedException(code, message, cause)

private inline fun <T> linked(call: () -> T): T =
  try {
    call()
  } catch (error: LinkException) {
    val code = when (error) {
      is LinkException.NotStarted -> "ERR_LINK_NOT_STARTED"
      is LinkException.Failed -> "ERR_LINK_FAILED"
    }
    throw LinkCodedException(code, error.message, error)
  }

/**
 * The Expo module around `banda-link-ffi`'s UniFFI bindings. It owns no
 * rule: each function is one call of the crate, with JavaScript's types on
 * one side and the bindings' on the other. What is the phone's own is here:
 * where the device's seed is kept, and a text kept by name.
 */
class BandaLinkModule : Module() {
  private fun files(): File =
    requireNotNull(appContext.reactContext) { "no React context" }.filesDir

  /** A name with no folder in it: what is kept lies in the app's folder alone. */
  private fun kept(name: String): File {
    require(name.matches(Regex("[\\w.-]+")) && name != "device.seed") { "no such name: $name" }
    return File(files(), name)
  }

  override fun definition() = ModuleDefinition {
    Name("BandaLink")

    Events("onLink")

    // May be called again: a JavaScript reload makes a new module while the
    // native library stays loaded, and the link starts anew under it.
    Function("start") { origin: String ->
      val hears = object : Hears {
        // Called on a thread of the link's runtime. Nothing may be thrown
        // back into it: a callback's failure would end the process.
        private fun say(socket: ULong, ev: String, more: Pair<String, String>) {
          try {
            sendEvent("onLink", mapOf("socket" to socket.toDouble(), "ev" to ev, more))
          } catch (_: Throwable) {
            // JavaScript is gone (a reload): no one hears.
          }
        }

        override fun onOpen(socket: ULong, road: String) = say(socket, "open", "road" to road)

        override fun onText(socket: ULong, text: String) = say(socket, "text", "text" to text)

        override fun onClosed(socket: ULong, why: String) = say(socket, "closed", "why" to why)
      }
      AndroidContext.install(requireNotNull(appContext.reactContext).applicationContext)
      linked { linkStart(DeviceSeed.of(files()), origin, hears) }
    }

    Function("machine") { hostKey: String, relay: String -> linked { linkMachine(hostKey, relay) } }

    Function("open") { socket: Int, address: String -> linked { linkOpen(socket.toULong(), address) } }

    Function("send") { socket: Int, text: String -> linkSend(socket.toULong(), text) }

    Function("close") { socket: Int -> linkClose(socket.toULong()) }

    // Off the JavaScript thread: it waits on the network a second at most.
    AsyncFunction("pause") { -> linkPause() }

    Function("sign") { message: String -> linked { linkSign(message) } }

    Function("verify") { key: String, message: String, sig: String -> linkVerify(key, message, sig) }

    Function("hmac") { secret: String, message: String -> linked { linkHmac(secret, message) } }

    Function("random") { length: Int -> linked { linkRandom(length.toUInt()) } }

    Function("read") { name: String -> kept(name).takeIf { it.isFile }?.readText() }

    Function("write") { name: String, text: String ->
      // Whole or not at all, as a pairing cut short reads as none.
      val file = kept(name)
      val next = File(files(), "$name.next")
      next.writeText(text)
      if (!next.renameTo(file)) throw IllegalStateException("$name could not be kept")
    }
  }
}
