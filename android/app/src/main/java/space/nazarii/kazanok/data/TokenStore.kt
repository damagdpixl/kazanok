package space.nazarii.kazanok.data

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Bearer token at rest: AES-256-GCM under a key that never leaves Android Keystore.
 * The file is [12-byte iv][ciphertext]; a failed decrypt means the key is gone (a restore on
 * another install, a factory reset) — that is a sign-out, not a crash.
 */
class TokenStore(context: Context) {

    private val file = File(context.filesDir, "tokens.bin")

    fun load(): Account? = runCatching {
        val raw = file.readBytes()
        if (raw.size <= IV) return null
        val cipher = Cipher.getInstance(TRANSFORM)
        cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, raw, 0, IV))
        val doc = JSONObject(String(cipher.doFinal(raw, IV, raw.size - IV)))
        Account(doc.optString("email"), doc.optString("token")).takeIf { it.token.isNotBlank() }
    }.getOrElse {
        file.delete()
        null
    }

    fun save(account: Account?) {
        if (account == null) {
            file.delete()
            return
        }
        val cipher = Cipher.getInstance(TRANSFORM)
        cipher.init(Cipher.ENCRYPT_MODE, key())
        val body = cipher.doFinal(
            JSONObject().put("email", account.email).put("token", account.token).toString().toByteArray(),
        )
        val tmp = File(file.parentFile, "${file.name}.tmp")
        FileOutputStream(tmp).use { out ->
            out.write(cipher.iv + body)
            out.fd.sync()
        }
        Files.move(
            tmp.toPath(),
            file.toPath(),
            StandardCopyOption.REPLACE_EXISTING,
            StandardCopyOption.ATOMIC_MOVE,
        )
    }

    private fun key(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getEntry(ALIAS, null) as? KeyStore.SecretKeyEntry)?.let { return it.secretKey }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        generator.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return generator.generateKey()
    }

    private companion object {
        const val ALIAS = "kazanok.tokens"
        const val TRANSFORM = "AES/GCM/NoPadding"
        const val IV = 12
    }
}
