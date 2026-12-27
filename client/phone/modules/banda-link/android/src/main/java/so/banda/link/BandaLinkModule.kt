package so.banda.link

import android.app.NotificationManager
import android.util.Log
import androidx.core.app.NotificationManagerCompat
import com.google.firebase.messaging.FirebaseMessaging
import expo.modules.kotlin.Promise
import expo.modules.kotlin.exception.CodedException
import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition
import java.io.File
import java.util.concurrent.atomic.AtomicReference
import so.banda.link.uniffi.Hears
import so.banda.link.uniffi.LinkException
import so.banda.link.uniffi.linkClose
import so.banda.link.uniffi.linkHmac
import so.banda.link.uniffi.linkMachine
import so.banda.link.uniffi.linkOpen
import so.banda.link.uniffi.linkPause
import so.banda.link.uniffi.linkPushSays
import so.banda.link.uniffi.linkPushRelease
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
 * where the device's seed and its keys for pushes are kept, a text kept by
 * name, and the system's push service: its token, and where a notice's tap
 * goes (`Pushes`).
 */
class BandaLinkModule : Module() {
  private val pendingTap = AtomicReference<android.content.Intent?>(null)
  // This module alone replaces the pairing. Machines waking together
  // shouldn't each read and fingerprint the same file.
  private var pairing: String? = null

  private fun files(): File =
    requireNotNull(appContext.reactContext) { "no React context" }.filesDir

  /** A name with no folder in it: what is kept lies in the app's folder alone. */
  private fun kept(name: String): File {
    require(name.matches(Regex("[\\w.-]+")) && name != "device.seed" &&
        !name.endsWith(".keys") && !name.endsWith(".next")) {
      "no such name: $name"
    }
    return File(files(), name)
  }

  override fun definition() = ModuleDefinition {
    Name("BandaLink")

    Events("onLink", "onPushTapped", "onPushToken")

    OnStartObserving("onPushToken") {
      Pushes.changed = { sendEvent("onPushToken", emptyMap<String, Any>()) }
    }
    OnStopObserving("onPushToken") { Pushes.changed = null }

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

    Function("open") { socket: Int, address: String, invitation: String? ->
      linked { linkOpen(socket.toULong(), address, invitation) }
    }

    Function("send") { socket: Int, text: String -> linkSend(socket.toULong(), text) }

    Function("close") { socket: Int -> linkClose(socket.toULong()) }

    // Off the JavaScript thread: it waits on the network a second at most.
    AsyncFunction("pause") { -> linkPause() }

    Function("sign") { message: String -> linked { linkSign(message) } }

    Function("verify") { key: String, message: String, sig: String -> linkVerify(key, message, sig) }

    Function("hmac") { secret: String, message: String -> linked { linkHmac(secret, message) } }

    Function("random") { length: Int -> linked { linkRandom(length.toUInt()) } }

    // The gateway a push comes through, named as the app was built; none
    // where the build was given no push service, and pushes are then off.
    Function("pushGateway") { ->
      val has = Pushes.has(requireNotNull(appContext.reactContext))
      if (!has) Log.i("Banda", "pushes are off: this build has no push service")
      BuildConfig.PUSH_GATEWAY.takeIf { has && it.isNotEmpty() }
    }

    Function("pushAllowed") { ->
      NotificationManagerCompat.from(requireNotNull(appContext.reactContext)).areNotificationsEnabled()
    }

    Function("pushScope") { ->
      synchronized(PushKeys) {
        pairing ?: PushKeys.scope(files()).also { pairing = it }
      }
    }

    // Only the configured gateway can be the audience of a return.
    AsyncFunction("pushRelease") { scope: String ->
      val keys = checkNotNull(PushKeys.kept(files(), scope))
      linked { linkPushRelease(keys, BuildConfig.PUSH_GATEWAY, System.currentTimeMillis() / 1000) }
    }

    AsyncFunction("pushToken") { promise: Promise ->
      FirebaseMessaging.getInstance().token.addOnCompleteListener { asked ->
        if (asked.isSuccessful) promise.resolve(asked.result)
        else promise.reject(LinkCodedException("ERR_PUSH_TOKEN", "the system gave no token for pushes", asked.exception))
      }
    }

    AsyncFunction("pushSays") { scope: String -> linked { linkPushSays(PushKeys.of(files(), scope)) } }

    // Where the tap that brought the app up goes, once.
    Function("pushTapped") { ->
      val intent = pendingTap.getAndSet(null) ?: appContext.currentActivity?.intent
      intent?.let { Pushes.tapped(it, files()) }
    }

    OnNewIntent { intent ->
      if (Pushes.opens(intent)) {
        pendingTap.set(intent)
        sendEvent("onPushTapped", emptyMap<String, Any>())
      }
    }

    Function("read") { name: String -> kept(name).takeIf { it.isFile }?.readText() }

    Function("write") { name: String, text: String ->
      // Whole or not at all, as a pairing cut short reads as none.
      val file = kept(name)
      val next = File(files(), "$name.next")
      next.writeText(text)
      fun replace() {
        if (!next.renameTo(file)) throw IllegalStateException("$name could not be kept")
      }
      if (name != PushKeys.PAIRING) replace()
      else synchronized(PushKeys) {
        replace()
        pairing = null
        pendingTap.set(null)
        // Only a successful replacement clears the old Person's notices.
        // A system service error after the rename cannot undo pairing.
        runCatching { appContext.reactContext?.getSystemService(NotificationManager::class.java)?.cancelAll() }
        Unit
      }
    }
  }
}
