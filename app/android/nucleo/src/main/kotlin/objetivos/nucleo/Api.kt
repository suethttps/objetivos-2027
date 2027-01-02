package objetivos.nucleo

import java.io.IOException
import java.net.HttpURLConnection
import java.net.URI
import java.util.UUID
import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject

/** A API respondeu com erro. [codigo] é o identificador estável do contrato. */
class ErroApi(val codigo: String, mensagem: String) : Exception(mensagem)

/** Chamadas descritas em contracts/openapi.yaml. Esperam a resposta; sem rede, lançam [IOException]. */
interface Api {
    fun pedirCodigo(email: String)
    fun entrar(email: String, codigo: String, nomeAparelho: String): NovaSessao
    fun sair(token: String)
    fun excluirConta(token: String)
    fun aparelhos(token: String): List<Aparelho>
    fun desconectar(token: String, aparelho: UUID)
    fun sincronizar(token: String, pedido: PedidoSincronizacao): RespostaSincronizacao
}

class ClienteApi(endereco: String) : Api {
    private val base = endereco.trimEnd('/')

    @Serializable
    private class Lista(val aparelhos: List<Aparelho>)

    @Serializable
    private class Erro(val codigo: String? = null, val mensagem: String? = null)

    override fun pedirCodigo(email: String) {
        enviar("POST", "auth/codigo", null, buildJsonObject { put("email", email) }.toString())
    }

    override fun entrar(email: String, codigo: String, nomeAparelho: String): NovaSessao {
        val corpo = buildJsonObject {
            put("email", email)
            put("codigo", codigo)
            putJsonObject("aparelho") {
                put("nome", nomeAparelho)
                put("plataforma", "android")
            }
        }
        return ler(NovaSessao.serializer(), enviar("POST", "auth/sessao", null, corpo.toString()))
    }

    override fun sair(token: String) {
        enviar("DELETE", "auth/sessao", token)
    }

    override fun excluirConta(token: String) {
        enviar("DELETE", "conta", token)
    }

    override fun aparelhos(token: String): List<Aparelho> =
        ler(Lista.serializer(), enviar("GET", "conta/aparelhos", token)).aparelhos

    override fun desconectar(token: String, aparelho: UUID) {
        enviar("DELETE", "conta/aparelhos/$aparelho", token)
    }

    override fun sincronizar(token: String, pedido: PedidoSincronizacao): RespostaSincronizacao {
        val corpo = JSON.encodeToString(PedidoSincronizacao.serializer(), pedido)
        return ler(RespostaSincronizacao.serializer(), enviar("POST", "sincronizacao", token, corpo))
    }

    private fun <T> ler(tipo: KSerializer<T>, texto: String): T = try {
        JSON.decodeFromString(tipo, texto)
    } catch (e: SerializationException) {
        throw ErroApi("desconhecido", "Não entendi a resposta da API")
    }

    private fun enviar(metodo: String, rota: String, token: String?, corpo: String? = null): String {
        val c = URI("$base/api/$rota").toURL().openConnection() as HttpURLConnection
        try {
            c.requestMethod = metodo
            c.connectTimeout = 10_000
            c.readTimeout = 30_000
            // o token não pode ir parar em outro endereço
            c.instanceFollowRedirects = false
            token?.let { c.setRequestProperty("Authorization", "Bearer $it") }
            if (corpo != null) {
                c.doOutput = true
                c.setRequestProperty("Content-Type", "application/json")
                c.outputStream.use { it.write(corpo.toByteArray()) }
            }
            val codigo = c.responseCode
            if (codigo in 200..299) return c.inputStream.use { it.readBytes().decodeToString() }
            val texto = c.errorStream?.use { it.readBytes().decodeToString() }.orEmpty()
            // pode não ser da API, como a resposta de um proxy
            val erro = runCatching { JSON.decodeFromString(Erro.serializer(), texto) }.getOrNull()
            throw ErroApi(erro?.codigo ?: "desconhecido", erro?.mensagem ?: "A API respondeu $codigo")
        } finally {
            c.disconnect()
        }
    }

    companion object {
        /** Com os valores padrão, que o contrato exige, e sem falhar com campos novos. */
        internal val JSON = Json {
            encodeDefaults = true
            ignoreUnknownKeys = true
        }
    }
}
