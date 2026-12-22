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

/**
 * One file sealed under one alias of the Android Keystore (ADR 0202).
 * A missing or unreadable seal means no value. A passing fault of the
 * Keystore or storage must never replace a device's identity.
 */
internal class SealedFile(private val alias: String, private val name: String) {
  private val NONCE = 12
  private val TAG = 16

  private fun key(create: Boolean): SecretKey? {
    val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
    (store.getKey(alias, null) as? SecretKey)?.let { return it }
    if (!create) return null
    val spec = KeyGenParameterSpec.Builder(
      alias,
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

  private fun read(file: File, key: SecretKey, size: Int?): ByteArray? {
    if (!file.isFile) return null
    val all = file.readBytes()
    val length = all.size - NONCE - TAG
    if (length <= 0 || (size != null && length != size)) return null
    return try {
      val cipher = Cipher.getInstance("AES/GCM/NoPadding")
      cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG * 8, all, 0, NONCE))
      cipher.doFinal(all, NONCE, all.size - NONCE)
    } catch (_: AEADBadTagException) {
      // The file came back without the key that sealed it.
      null
    }
  }

  /** A push handler may open a file, never make a key. */
  @Synchronized
  fun kept(files: File): ByteArray? =
    key(create = false)?.let { read(File(files, name), it, null) }

  @Synchronized
  fun of(files: File, size: Int? = null, make: () -> ByteArray): ByteArray {
    val file = File(files, name)
    val key = checkNotNull(key(create = true))
    read(file, key, size)?.let { return it }
    val bytes = make()
    val cipher = Cipher.getInstance("AES/GCM/NoPadding")
    cipher.init(Cipher.ENCRYPT_MODE, key)
    val next = File(files, "$name.next")
    next.writeBytes(cipher.iv + cipher.doFinal(bytes))
    check(next.renameTo(file)) { "$name could not be kept" }
    return bytes
  }
}
