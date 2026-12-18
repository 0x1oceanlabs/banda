package so.banda.link

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.io.File
import java.security.KeyStore
import java.security.SecureRandom
import javax.crypto.AEADBadTagException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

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
  private const val ALIAS = "so.banda.device-seed"
  private const val SEALED = "device.seed"
  private const val NONCE = 12
  private const val TAG = 16

  private fun key(): SecretKey {
    val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
    (store.getKey(ALIAS, null) as? SecretKey)?.let { return it }
    val spec = KeyGenParameterSpec.Builder(
      ALIAS,
      KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
    )
      .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
      .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
      .setKeySize(256)
      .build()
    return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
      .apply { init(spec) }
      .generateKey()
  }

  fun of(files: File): ByteArray {
    val sealed = File(files, SEALED)
    val key = key()
    if (sealed.isFile) {
      val all = sealed.readBytes()
      if (all.size == NONCE + 32 + TAG) {
        try {
          val cipher = Cipher.getInstance("AES/GCM/NoPadding")
          cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG * 8, all, 0, NONCE))
          return cipher.doFinal(all, NONCE, all.size - NONCE)
        } catch (_: AEADBadTagException) {
          // Not this Keystore's key: a new seed takes its place below.
        }
      }
    }
    val seed = ByteArray(32).also { SecureRandom().nextBytes(it) }
    val cipher = Cipher.getInstance("AES/GCM/NoPadding")
    cipher.init(Cipher.ENCRYPT_MODE, key)
    // Whole or not at all: a seed cut short would read as another device.
    val next = File(files, "$SEALED.next")
    next.writeBytes(cipher.iv + cipher.doFinal(seed))
    if (!next.renameTo(sealed)) throw IllegalStateException("the device's seed could not be kept")
    return seed
  }
}
