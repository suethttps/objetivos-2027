package objetivos.nucleo

import java.io.IOException
import java.net.URI
import java.time.LocalDate
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

private const val EMAIL = "a@example.com"

private fun dia(n: Int, texto: String) = Dia(LocalDate.of(2027, 1, n), texto)

class BancoTeste {
    @Test
    fun `guarda ordena e move`() {
        val c = Celular(ApiFalsa())
        val a = c.criar("a")
        c.criar("b")
        val ultimo = c.criar("c")
        c.criar("abril", 4)
        assertEquals(listOf("a", "b", "c"), c.titulos())
        c.banco.mover(ultimo, -1)
        assertEquals(listOf("a", "c", "b"), c.titulos())
        c.banco.mover(a, -1) // já é o primeiro
        assertEquals(listOf("a", "c", "b"), c.titulos())
        c.banco.salvar(a.copy(mes = 4), emptyList())
        assertEquals(listOf("abril", "a"), c.titulos(4))
    }

    @Test
    fun `lembretes fora da lista e de objetivo excluido somem`() {
        val c = Celular(ApiFalsa())
        val (l1, l2) = lembrete("2027-03-10T09:00") to lembrete("2027-03-11T09:00", Repeticao.SEMANAL)
        val o = c.criar("a", 3, l1, l2)
        assertEquals("2027-03-10T09:00", c.banco.lembretes()[0].dataHora.comoTexto())
        c.banco.salvar(o, listOf(l2))
        assertEquals(listOf(l2.copy(objetivoId = o.id)), c.banco.lembretes())
        c.banco.excluir(o.id)
        assertTrue(c.banco.objetivos().isEmpty() && c.banco.lembretes().isEmpty())
    }

    @Test
    fun `a linha nova entra no meio e volta ao lugar ao desfazer`() {
        val c = Celular(ApiFalsa())
        val a = c.criar("a")
        c.criar("c")
        val b = c.banco.salvar(Objetivo(novoId(), "b", mes = 3), emptyList(), a.id)
        assertEquals(listOf("a", "b", "c"), c.titulos())
        assertEquals(b, c.banco.objetivos()[1])
        c.banco.excluir(b.id)
        c.banco.salvar(b, emptyList())
        assertEquals(listOf("a", "b", "c"), c.titulos())
    }
}

class SincronizadorTeste {
    private val api = ApiFalsa()
    private val a = Celular(api)
    private val b = Celular(api)

    @Test
    fun `dois aparelhos trocam mudancas`() {
        val ler = a.criar("ler", 3, lembrete("2027-03-01T09:00", Repeticao.MENSAL))
        b.criar("correr")
        a.sinc.entrar("A@Example.com ", "1")
        b.sinc.entrar(EMAIL, "1") // soma os dois
        a.sinc.sincronizar()
        assertEquals(listOf("correr", "ler"), a.titulos().sorted())
        assertEquals(listOf("correr", "ler"), b.titulos().sorted())
        assertEquals(a.banco.lembretes(), b.banco.lembretes())
        assertIs<Situacao.EmDia>(a.sinc.situacao)
        assertEquals(EMAIL, a.sinc.email)

        b.banco.excluir(ler.id)
        b.sinc.sincronizar()
        a.sinc.sincronizar()
        assertEquals(listOf("correr"), a.titulos())
        assertFalse(a.banco.temPendentes)
    }

    @Test
    fun `edicao durante o envio nao se perde`() {
        val o = a.criar("v1")
        a.banco.escrever(dia(1, "v1"))
        api.durante = {
            a.banco.salvar(o.copy(titulo = "v2"), emptyList())
            a.banco.escrever(dia(1, "v2"))
        }
        a.sinc.entrar(EMAIL, "1")
        b.sinc.entrar(EMAIL, "1")
        for (c in listOf(a, b)) {
            assertEquals(listOf("v2"), c.titulos())
            assertEquals(listOf(dia(1, "v2")), c.banco.dias())
        }
    }

    @Test
    fun `sem conexao guarda e envia depois`() {
        a.sinc.entrar(EMAIL, "1")
        api.falha = IOException()
        a.criar("offline")
        a.sinc.sincronizar()
        assertEquals(Situacao.SemConexao, a.sinc.situacao)
        assertTrue(a.banco.temPendentes)
        api.falha = null
        a.sinc.sincronizar()
        assertFalse(a.banco.temPendentes)
        // nada mudou: nada é reenviado
        a.sinc.sincronizar()
        assertTrue(api.pedidos.last().objetivos.isEmpty())
    }

    @Test
    fun `voltar a mesma conta nao desfaz mudancas de outro aparelho`() {
        val o = a.criar("antigo")
        a.sinc.entrar(EMAIL, "1")
        b.sinc.entrar(EMAIL, "1")
        a.sinc.sair()
        assertEquals(Situacao.SemConta, a.sinc.situacao)
        assertNull(a.sinc.email)
        assertEquals(listOf("antigo"), a.titulos()) // continua no aparelho
        b.banco.salvar(o.copy(titulo = "novo"), emptyList())
        b.sinc.sincronizar()
        a.sinc.entrar(EMAIL, "1")
        assertEquals(listOf("novo"), a.titulos())
    }

    @Test
    fun `sessao encerrada e conta recriada`() {
        a.criar("meu")
        a.sinc.entrar(EMAIL, "1")
        api.falha = ErroApi("sem_sessao", "")
        a.sinc.sincronizar()
        assertEquals(Situacao.SessaoEncerrada, a.sinc.situacao)
        assertFalse(a.sinc.temConta)
        api.falha = null
        api.zerar() // a conta foi apagada e recriada: a revisão daqui não existe mais
        a.sinc.entrar(EMAIL, "1")
        assertIs<Situacao.EmDia>(a.sinc.situacao)
        assertEquals("meu", api.pedidos.last().objetivos.single().titulo)
    }

    @Test
    fun `muitos itens vao em partes`() {
        repeat(600) { a.criar("$it", 3, lembrete("2027-03-01T09:00")) }
        a.sinc.entrar(EMAIL, "1")
        b.sinc.entrar(EMAIL, "1")
        assertEquals(600 to 600, b.banco.objetivos().size to b.banco.lembretes().size)
    }

    @Test
    fun `sair sem conexao vale mas excluir a conta nao`() {
        a.sinc.entrar(EMAIL, "1")
        api.falha = IOException()
        assertFailsWith<IOException> { a.sinc.excluirConta() }
        assertTrue(a.sinc.temConta)
        a.sinc.sair()
        assertFalse(a.sinc.temConta)
    }

    @Test
    fun `o diario vai e volta`() {
        a.sinc.entrar(EMAIL, "1")
        b.sinc.entrar(EMAIL, "1")
        a.banco.escrever(dia(2, "li"))
        a.banco.escrever(dia(1, "corri\nnadei"))
        a.sinc.sincronizar()
        b.sinc.sincronizar()
        assertEquals(listOf(dia(1, "corri\nnadei"), dia(2, "li")), b.banco.dias())
        b.banco.escrever(dia(2, ""))
        b.sinc.sincronizar()
        a.sinc.sincronizar()
        assertEquals(listOf(dia(1, "corri\nnadei")), a.banco.dias())
        // escrever o mesmo não gera envio
        a.banco.escrever(dia(1, "corri\nnadei"))
        a.banco.escrever(dia(9, ""))
        assertFalse(a.banco.temPendentes)
    }

    @Test
    fun `entrar na conta soma o mesmo dia`() {
        val c = Celular(api)
        a.banco.escrever(dia(1, "corri\nli"))
        b.banco.escrever(dia(1, "li\nnadei"))
        b.banco.escrever(dia(3, "só aqui"))
        listOf(a, b, c).forEach { it.sinc.entrar(EMAIL, "1") }
        a.sinc.sincronizar()
        for (x in listOf(a, b, c)) {
            assertEquals(listOf(dia(1, "corri\nli\nnadei"), dia(3, "só aqui")), x.banco.dias())
            assertFalse(x.banco.temPendentes)
        }
    }
}

/** Com a API de verdade. Roda quando OBJETIVOS_API_TESTE e MAILPIT_TESTE estão definidas. */
class ApiRealTeste {
    @Test
    fun `entra sincroniza e exclui a conta`() {
        val url = System.getenv("OBJETIVOS_API_TESTE") ?: return
        val mailpit = System.getenv("MAILPIT_TESTE")
        val email = "teste-${novoId().toString().replace("-", "")}@example.com"
        val a = Celular(ClienteApi(url))
        val b = Celular(ClienteApi(url))
        val o = a.criar("Ler 2 livros", 3, lembrete("2027-03-01T09:00", Repeticao.DIARIA))
        a.banco.mudarStatus(o, Status.EM_ANDAMENTO)
        a.banco.escrever(dia(1, "corri"))
        b.banco.escrever(dia(1, "li\nnadei"))
        for (c in listOf(a, b)) {
            c.sinc.pedirCodigo(email)
            val busca = URI("$mailpit/api/v1/search?query=to:$email&limit=1").toURL().readText()
            val mensagem = Json.parseToJsonElement(busca).jsonObject.getValue("messages").jsonArray[0].jsonObject
            c.sinc.entrar(email, mensagem.getValue("Subject").jsonPrimitive.content.take(6))
            assertIs<Situacao.EmDia>(c.sinc.situacao)
        }
        a.sinc.sincronizar()
        assertEquals(a.banco.objetivos(), b.banco.objetivos())
        assertEquals(a.banco.lembretes(), b.banco.lembretes())
        assertEquals(listOf(dia(1, "corri\nli\nnadei")), a.banco.dias())
        assertEquals(a.banco.dias(), b.banco.dias())
        val aparelhos = a.sinc.aparelhos()
        assertEquals(listOf("android", "android"), aparelhos.map { it.plataforma })
        a.sinc.desconectar(aparelhos.single { !it.atual }.id)
        b.sinc.sincronizar()
        assertEquals(Situacao.SessaoEncerrada, b.sinc.situacao)
        assertEquals("codigo_invalido", assertFailsWith<ErroApi> { b.sinc.entrar(email, "000000") }.codigo)
        a.sinc.excluirConta()
        assertFalse(a.sinc.temConta)
    }
}
