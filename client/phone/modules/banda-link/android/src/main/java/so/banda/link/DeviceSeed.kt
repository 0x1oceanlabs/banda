package so.banda.link

import java.io.File
import java.security.SecureRandom

/**
 * The device's Ed25519 seed (ADR 0202, decision 5). The Keystore holds no
 * Ed25519 key, so the seed lies in the app's own folder, sealed by an
 * AES-GCM key that never leaves the Keystore. A seed that no longer opens,
 * as after the app's data came back without its key, is made anew: the
 * phone is then a device no machine has paired. Only that makes one: the
 * file is not there, is cut short, or its seal is not this key's. Any
 * other failure of the Keystore or the read fails the start, and the seed
 * kept stays: a passing fault must not make the phone another device.
 */
internal object DeviceSeed {
  private val seed = SealedFile("so.banda.device-seed", "device.seed")
  fun of(files: File): ByteArray = seed.of(files, 32) {
    ByteArray(32).also { SecureRandom().nextBytes(it) }
  }
}
