package so.banda.link

import android.util.Base64
import java.io.File
import java.security.MessageDigest
import so.banda.link.uniffi.linkPushKeys

/**
 * The device's keys for pushes (#4462), kept as its seed is (`DeviceSeed`):
 * a text the link made and alone reads, in the app's own folder, sealed by
 * an AES-GCM key that never leaves the Keystore. Keys that no longer open
 * are made anew: the frame then says the new ones to each machine as its
 * link opens, and a push sealed to the old ones shows with no words.
 */
internal object PushKeys {
  const val PAIRING = "paired.json"

  // The frame alone knows the format. A replacement becomes effective
  // at the atomic rename, even if Android stops the app just afterwards.
  fun scope(files: File): String? {
    val pairing = File(files, PAIRING)
    if (!pairing.isFile) return null
    val id = MessageDigest.getInstance("SHA-256").digest(pairing.readBytes())
    return Base64.encodeToString(id, Base64.NO_WRAP or Base64.URL_SAFE or Base64.NO_PADDING)
  }

  private fun keys(scope: String): SealedFile {
    // The trial build used one file. Use it only to sign its return.
    require(scope.isEmpty() || scope.matches(Regex("[\\w-]{43}")))
    val name = if (scope.isEmpty()) "push.keys" else "push-$scope.keys"
    return SealedFile("so.banda.push-keys", name)
  }

  @Synchronized
  fun kept(files: File, scope: String): String? = keys(scope).kept(files)?.toString(Charsets.UTF_8)

  @Synchronized
  fun of(files: File, scope: String): String {
    check(scope == scope(files))
    return keys(scope).of(files) { linkPushKeys().toByteArray(Charsets.UTF_8) }.toString(Charsets.UTF_8)
  }
}
