package objetivos.app

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import java.io.File
import java.security.GeneralSecurityException
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import objetivos.nucleo.Cofre

/** A sessão fica em um arquivo cifrado com uma chave do Keystore, que não sai do aparelho. */
class CofreAndroid(contexto: Context, dados: String) : Cofre {
    private val arquivo = AtomicFile(File(contexto.noBackupFilesDir, "$dados.sessao"))
    private var lido = false
    private var token: String? = null

    @Synchronized
    override fun ler(): String? {
        if (!lido) {
            token = decifrar()
            lido = true
        }
        return token
    }

    @Synchronized
    override fun gravar(token: String) {
        val c = Cipher.getInstance(CIFRA).apply { init(Cipher.ENCRYPT_MODE, chave()) }
        val dados = c.iv + c.doFinal(token.toByteArray())
        val saida = arquivo.startWrite()
        try {
            saida.write(dados)
            arquivo.finishWrite(saida)
        } catch (e: java.io.IOException) {
            arquivo.failWrite(saida)
            throw e
        }
        this.token = token
        lido = true
    }

    @Synchronized
    override fun apagar() {
        arquivo.delete()
        token = null
        lido = true
    }

    /** Se a chave se perdeu, a sessão também: a pessoa entra de novo. */
    private fun decifrar(): String? {
        if (!arquivo.baseFile.exists()) return null
        return try {
            val dados = arquivo.readFully()
            if (dados.size <= IV) return null
            val c = Cipher.getInstance(CIFRA)
            c.init(Cipher.DECRYPT_MODE, chave(), GCMParameterSpec(128, dados, 0, IV))
            c.doFinal(dados, IV, dados.size - IV).decodeToString()
        } catch (_: GeneralSecurityException) {
            null
        }
    }

    private fun chave(): SecretKey {
        val cofre = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (cofre.getKey(NOME, null) as SecretKey?)?.let { return it }
        val uso = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        val como = KeyGenParameterSpec.Builder(NOME, uso)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
            .apply { init(como) }.generateKey()
    }

    private companion object {
        const val NOME = "sessao"
        const val CIFRA = "AES/GCM/NoPadding"
        const val IV = 12
    }
}
