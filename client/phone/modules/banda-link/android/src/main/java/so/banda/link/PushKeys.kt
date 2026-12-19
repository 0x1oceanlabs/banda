package so.banda.link

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.io.File
import java.security.KeyStore
import javax.crypto.AEADBadTagException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import so.banda.link.uniffi.linkPushKeys

/**
 * The device's keys for pushes (#4462), kept as its seed is (`DeviceSeed`):
 * a text the link made and alone reads, in the app's own folder, sealed by
 * an AES-GCM key that never leaves the Keystore. Keys that no longer open
 * are made anew: the frame then says the new ones to each machine as its
 * link opens, and a push sealed to the old ones shows with no words.
 */
internal object PushKeys {
  private const val ALIAS = "so.banda.push-keys"
  private const val SEALED = "push.keys"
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

  /** The keys kept, if there are any that open: a push's handler makes none. */
  @Synchronized
  fun kept(files: File): String? {
    val sealed = File(files, SEALED)
    if (!sealed.isFile) return null
    val all = sealed.readBytes()
    if (all.size <= NONCE + TAG) return null
    return try {
      val cipher = Cipher.getInstance("AES/GCM/NoPadding")
      cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(TAG * 8, all, 0, NONCE))
      String(cipher.doFinal(all, NONCE, all.size - NONCE), Charsets.UTF_8)
    } catch (_: AEADBadTagException) {
      // Not this Keystore's key.
      null
    }
  }

  /** The keys, made on first use. */
  @Synchronized
  fun of(files: File): String {
    kept(files)?.let { return it }
    val keys = linkPushKeys()
    val cipher = Cipher.getInstance("AES/GCM/NoPadding")
    cipher.init(Cipher.ENCRYPT_MODE, key())
    // Whole or not at all, as the seed.
    val next = File(files, "$SEALED.next")
    next.writeBytes(cipher.iv + cipher.doFinal(keys.toByteArray(Charsets.UTF_8)))
    if (!next.renameTo(File(files, SEALED))) {
      throw IllegalStateException("the keys for pushes could not be kept")
    }
    return keys
  }
}
