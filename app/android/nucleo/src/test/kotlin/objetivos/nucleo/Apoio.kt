package objetivos.nucleo

import java.nio.file.Files
import java.util.UUID
import kotlin.test.assertTrue

class CofreDeTeste : Cofre {
    private var token: String? = null

    override fun ler() = token

    override fun gravar(token: String) {
        this.token = token
    }

    override fun apagar() {
        token = null
    }
}

/** Um aparelho com banco próprio, em um arquivo temporário. */
class Celular(api: Api) {
    val banco = Banco(Files.createTempFile("objetivos", ".db").toFile().apply { deleteOnExit() }.path)
    val sinc = Sincronizador(banco, api, CofreDeTeste(), "Celular")

    fun criar(titulo: String, mes: Int = 3, vararg lembretes: Lembrete): Objetivo =
        banco.salvar(Objetivo(novoId(), titulo, mes = mes), lembretes.toList())

    fun titulos(mes: Int = 3) = banco.objetivos().filter { it.mes == mes }.map { it.titulo }
}

fun lembrete(quando: String, repeticao: Repeticao = Repeticao.NENHUMA) =
    Lembrete(novoId(), UUID(0, 0), lerDataHora(quando), repeticao)

/** API em memória, com as regras de docs/dados-e-sincronizacao.md. */
class ApiFalsa : Api {
    private val itens = mutableMapOf<Any, Pair<Any, Long>>()
    private var revisao = 0L
    private var criada = true
    var falha: Exception? = null

    /** Roda no meio da chamada, como se a pessoa mexesse no app durante o envio. */
    var durante: (() -> Unit)? = null
    val pedidos = mutableListOf<PedidoSincronizacao>()

    fun zerar() {
        itens.clear()
        revisao = 0
    }

    override fun pedirCodigo(email: String) = Unit

    override fun entrar(email: String, codigo: String, nomeAparelho: String) =
        NovaSessao("token", criada).also { criada = false }

    override fun sair(token: String) {
        falha?.let { throw it }
    }

    override fun excluirConta(token: String) = sair(token)

    override fun aparelhos(token: String) = emptyList<Aparelho>()

    override fun desconectar(token: String, aparelho: UUID) = Unit

    override fun sincronizar(token: String, pedido: PedidoSincronizacao): RespostaSincronizacao {
        falha?.let { throw it }
        if (pedido.desde > revisao) throw ErroApi("revisao_desconhecida", "")
        assertTrue(pedido.objetivos.size <= PAGINA && pedido.lembretes.size <= PAGINA)
        pedidos += pedido
        pedido.objetivos.forEach { gravar(it.id, it) }
        pedido.lembretes.forEach {
            assertTrue(it.objetivoId in itens, "lembrete enviado antes do objetivo")
            gravar(it.id, it)
        }
        pedido.dias.forEach { gravar(it.data, it) }
        durante.also { durante = null }?.invoke()
        val novos = itens.values.filter { it.second > pedido.desde }.sortedBy { it.second }
        val pagina = novos.take(PAGINA)
        val temMais = novos.size > PAGINA
        val lidos = pagina.map { it.first }
        return RespostaSincronizacao(
            if (temMais) pagina.last().second else revisao, temMais,
            lidos.filterIsInstance<Objetivo>(), lidos.filterIsInstance<Lembrete>(), lidos.filterIsInstance<Dia>(),
        )
    }

    private fun gravar(id: Any, item: Any) {
        if (itens[id]?.first != item) itens[id] = item to ++revisao
    }

    private companion object {
        const val PAGINA = 500
    }
}
