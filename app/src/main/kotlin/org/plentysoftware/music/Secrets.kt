package org.plentysoftware.music

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Sign-ins kept on the phone (server tokens and passwords, song finder and Music Assistant keys) are locked with a key
 * that lives in Android's keystore and never leaves this phone, so a copy of the app's files on its own is no use.
 * Values from before this (plain text) still read, and are locked the next time they're saved.
 */
object Secrets {
    private const val ALIAS = "plenty_music_secrets"
    private const val PREFIX = "ks1:"

    private fun key(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getEntry(ALIAS, null) as? KeyStore.SecretKeyEntry)?.let { return it.secretKey }
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        gen.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).setKeySize(256).build()
        )
        return gen.generateKey()
    }

    fun isLocked(v: String) = v.startsWith(PREFIX)

    /** Locks a value. Empty stays empty; if the keystore can't be used, the value is kept as it was. */
    fun lock(plain: String): String {
        if (plain.isEmpty() || isLocked(plain)) return plain
        return try {
            val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, key()) }
            PREFIX + Base64.encodeToString(c.iv + c.doFinal(plain.toByteArray()), Base64.NO_WRAP)
        } catch (_: Exception) {
            plain
        }
    }

    /** Opens a value made by [lock] (a plain value comes back as it is). Empty if it can't be opened. */
    private val opened = java.util.concurrent.ConcurrentHashMap<String, String>()

    fun open(v: String): String {
        if (!isLocked(v)) return v
        opened[v]?.let { return it }
        return try {
            val sealed = Base64.decode(v.removePrefix(PREFIX), Base64.NO_WRAP)
            val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, sealed, 0, 12)) }
            String(c.doFinal(sealed, 12, sealed.size - 12)).also { opened[v] = it }
        } catch (_: Exception) {
            ""
        }
    }

    fun lock(a: Account) = a.copy(token = lock(a.token), password = lock(a.password))
    fun open(a: Account) = a.copy(token = open(a.token), password = open(a.password))
}
