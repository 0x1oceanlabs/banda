package so.banda.link

import java.io.File
import so.banda.link.uniffi.linkPushKeys

/**
 * The device's keys for pushes (#4462), kept as its seed is (`DeviceSeed`):
 * a text the link made and alone reads, in the app's own folder, sealed by
 * an AES-GCM key that never leaves the Keystore. Keys that no longer open
 * are made anew: the frame then says the new ones to each machine as its
 * link opens, and a push sealed to the old ones shows with no words.
 */
internal object PushKeys {
  private val keys = SealedFile("so.banda.push-keys", "push.keys")
  fun kept(files: File): String? = keys.kept(files)?.toString(Charsets.UTF_8)
  fun of(files: File): String =
    keys.of(files) { linkPushKeys().toByteArray(Charsets.UTF_8) }.toString(Charsets.UTF_8)
}
