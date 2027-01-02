package objetivos.nucleo

import java.io.IOException
import java.time.LocalDateTime
import java.util.UUID
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

/** Guarda a sessão. No Android, cifrada com uma chave do Keystore. */
interface Cofre {
    fun ler(): String?
    fun gravar(token: String)
    fun apagar()
}

sealed interface Situacao {
    data object SemConta : Situacao
    data object Sincronizando : Situacao
    data class EmDia(val desde: LocalDateTime?) : Situacao
    data object SemConexao : Situacao
    data object SessaoEncerrada : Situacao
    data class Erro(val mensagem: String) : Situacao
}

/**
 * Cuida da conta e troca as mudanças com a API, uma operação por vez. As chamadas esperam a
 * rede: não servem para a linha da tela.
 */
class Sincronizador(
    private val banco: Banco,
    private val api: Api,
    private val cofre: Cofre,
    private val nomeAparelho: String,
    private val aoMudar: (Situacao) -> Unit = {},
) {
    private val trava = ReentrantLock()

    @Volatile
    var situacao: Situacao = if (cofre.ler() == null) Situacao.SemConta else Situacao.EmDia(null)
        private set

    val temConta get() = cofre.ler() != null
    val email get() = if (temConta) banco.ajuste("email") else null

    fun pedirCodigo(email: String) = api.pedirCodigo(email.trim())

    fun entrar(email: String, codigo: String) {
        val limpo = email.trim().lowercase()
        trava.withLock {
            val s = api.entrar(limpo, codigo, nomeAparelho)
            banco.entrarNaConta(limpo, s.contaCriada)
            cofre.gravar(s.token)
        }
        sincronizar()
    }

    /** Os objetivos continuam neste aparelho. */
    fun sair() = encerrar(api::sair, mesmoSemConexao = true)

    fun excluirConta() = encerrar(api::excluirConta, mesmoSemConexao = false)

    fun aparelhos(): List<Aparelho> = api.aparelhos(cofre.ler().orEmpty())

    fun desconectar(aparelho: UUID) = api.desconectar(cofre.ler().orEmpty(), aparelho)

    private fun encerrar(chamada: (String) -> Unit, mesmoSemConexao: Boolean): Unit = trava.withLock {
        val token = cofre.ler() ?: return
        try {
            chamada(token)
        } catch (e: ErroApi) {
            // se a sessão já estava encerrada, não há o que encerrar
            if (e.codigo != "sem_sessao") throw e
        } catch (e: IOException) {
            // sai só daqui
            if (!mesmoSemConexao) throw e
        }
        cofre.apagar()
        mudar(Situacao.SemConta)
    }

    /** Não lança erro de rede nem da API: o resultado fica em [situacao]. */
    fun sincronizar(): Unit = trava.withLock {
        val token = cofre.ler() ?: return
        mudar(Situacao.Sincronizando)
        try {
            trocar(token)
            mudar(Situacao.EmDia(LocalDateTime.now()))
        } catch (e: ErroApi) {
            if (e.codigo == "sem_sessao") {
                cofre.apagar()
                mudar(Situacao.SessaoEncerrada)
            } else {
                mudar(Situacao.Erro(e.message.orEmpty()))
            }
        } catch (_: IOException) {
            mudar(Situacao.SemConexao)
        }
    }

    private fun trocar(token: String) {
        var recomecou = false
        do {
            val envio = banco.lerPendentes()
            val temMais = try {
                val r = api.sincronizar(token, envio.pedido)
                banco.aplicar(r, envio)
                r.temMais
            } catch (e: ErroApi) {
                if (e.codigo != "revisao_desconhecida" || recomecou) throw e
                recomecou = true
                banco.recomecarDoZero()
                true
            }
        } while (temMais || banco.temPendentes)
    }

    private fun mudar(s: Situacao) {
        situacao = s
        aoMudar(s)
    }
}
