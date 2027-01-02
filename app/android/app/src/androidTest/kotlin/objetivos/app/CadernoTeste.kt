package objetivos.app

import android.Manifest
import android.graphics.Bitmap
import android.os.Build
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.text.AnnotatedString
import androidx.test.platform.app.InstrumentationRegistry
import java.net.URI
import java.time.LocalDate
import objetivos.nucleo.Dia
import objetivos.nucleo.Situacao
import objetivos.nucleo.Status
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.FixMethodOrder
import org.junit.Rule
import org.junit.Test
import org.junit.runners.MethodSorters

private const val LISTA = "- Ler 2 livros, todo domingo às 18h\n   - um por quinzena\n   - sem pressa\n- [x] Doar roupas\n3. Voltar a correr\n"

/** Usa o app de verdade, no celular ou no emulador: `mise run android:tests`. */
@OptIn(ExperimentalTestApi::class)
@FixMethodOrder(MethodSorters.NAME_ASCENDING)
class CadernoTeste {
    @get:Rule
    val tela = createAndroidComposeRule<MainActivity>()

    private val instrumentos = InstrumentationRegistry.getInstrumentation()
    private val c get() = tela.activity.caderno
    private val banco get() = c.app.banco

    /** Um mês só deste teste. */
    private fun abrirMes(nome: String) {
        tela.runOnUiThread { c.abrirMes((1..12).first { Folhas[it].nome == nome }) }
        tela.runOnUiThread { c.abrirPagina(false) }
        tela.waitForIdle()
    }

    private fun objetivos() = banco.objetivos().filter { it.mes == c.mes }.map {
        val detalhes = if (it.descricao.isEmpty()) "" else "{${it.descricao.replace('\n', '/')}}"
        it.titulo + detalhes + if (it.status == Status.CONCLUIDO) "*" else ""
    }

    /** Cada objetivo aparece uma vez só, na ordem do banco. */
    private fun conferirFolha() {
        tela.waitForIdle()
        val doBanco = banco.objetivos().filter { it.mes == c.mes }.map { it.id }
        assertEquals(doBanco, c.linhas.mapNotNull { it.objetivo?.id })
    }

    private fun foco() = tela.onNode(isFocused() and hasSetTextAction())

    private fun escrever(t: String) {
        foco().performTextInput(t)
        conferirFolha()
    }

    private fun enter() {
        foco().performImeAction()
        conferirFolha()
    }

    private fun desfazer() = tela.onNodeWithText("Desfazer").performClick().also { tela.waitForIdle() }

    private fun noFim() {
        tela.runOnUiThread { c.escreverNoFim() }
        tela.waitUntil { c.linhas.last().titulo.comFoco }
    }

    private fun foto(nome: String) {
        tela.waitForIdle()
        Thread.sleep(700) // o teclado ainda pode estar subindo
        val pasta = instrumentos.targetContext.getExternalFilesDir("fotos")!!
        val imagem = instrumentos.uiAutomation.takeScreenshot() ?: return
        pasta.resolve("$nome.png").outputStream().use { imagem.compress(Bitmap.CompressFormat.PNG, 90, it) }
    }

    @Before
    fun permitir() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            instrumentos.uiAutomation.grantRuntimePermission("app.objetivos2027", Manifest.permission.POST_NOTIFICATIONS)
        }
    }

    @Test
    fun a_cola_risca_e_desfaz() {
        abrirMes("Fevereiro")
        val colados = listOf("Ler 2 livros, todo domingo às 18h{um por quinzena/sem pressa}", "Doar roupas*", "Voltar a correr")
        noFim()
        escrever(LISTA)
        assertEquals(colados, objetivos())
        assertEquals(1, banco.lembretes().size)
        desfazer()
        assertEquals(emptyList<String>(), objetivos())
        noFim()
        escrever(LISTA)

        // no meio: Enter abre uma linha, e colar cria ali
        tela.onNodeWithText("Ler 2 livros", substring = true).performClick()
        enter()
        escrever("meio 1\nmeio 2")
        assertEquals(listOf("meio 1", "meio 2"), objetivos().subList(1, 3))
        desfazer()
        assertEquals(colados, objetivos())

        tela.onNodeWithContentDescription("Voltar a correr: pendente").assertIsOff().performClick()
        assertEquals("Voltar a correr*", objetivos()[2])
        tela.onNodeWithContentDescription("Voltar a correr: concluído").assertIsOn().performClick()
        assertEquals(colados, objetivos())
        foto("colado")
    }

    /** O teclado pode falar com o campo antes de a tela redesenhar: nada pode entrar duas vezes. */
    @Test
    fun a_teclado_repete_antes_do_quadro() {
        abrirMes("Junho")
        noFim()
        val inserir = foco().fetchSemanticsNode().config[SemanticsActions.InsertTextAtCursor].action!!
        tela.runOnUiThread {
            inserir(AnnotatedString("um\ndois\n"))
            inserir(AnnotatedString(""))
            inserir(AnnotatedString("três"))
        }
        conferirFolha()
        tela.runOnUiThread { c.guardarTudo() }
        assertEquals(listOf("um", "dois", "três"), objetivos())
        // a mesma lista, colada de propósito, entra de novo
        noFim()
        escrever("um\ndois\n")
        assertEquals(listOf("um", "dois", "três", "um", "dois"), objetivos())
    }

    @Test
    fun b_escreve_detalha_e_apaga() {
        abrirMes("Março")
        noFim()
        // salva sozinho no meio da palavra, sem atrapalhar
        escrever("Nad")
        tela.waitUntil(5000) { objetivos() == listOf("Nad") }
        conferirFolha()
        escrever("ar dia 12")
        foto("escrevendo")
        tela.onNodeWithText("Vou lembrar sexta-feira, 12 de março às 09:00").assertIsDisplayed()
        enter()
        escrever("Correr")
        tela.onNodeWithText("+ detalhe").performClick()
        escrever("3x por semana")
        escrever("\n")
        escrever("\n") // Enter em uma linha vazia termina os detalhes
        assertEquals(listOf("Nadar dia 12", "Correr{3x por semana}"), objetivos())
        assertTrue(c.linhas.last().titulo.comFoco)

        // voltar com a linha vazia leva à de cima
        foco().performKeyInput { pressKey(Key.Backspace) }
        tela.waitUntil { c.linhas[1].titulo.comFoco }
        foco().performKeyInput { pressKey(Key.Tab) }
        tela.waitForIdle()
        assertEquals(listOf("Nadar dia 12{Correr/3x por semana}"), objetivos())
        desfazer()
        assertEquals(listOf("Nadar dia 12", "Correr{3x por semana}"), objetivos())

        // apagar o texto todo e sair apaga a linha; desfazer devolve o texto inteiro
        tela.onNodeWithText("Nadar dia 12").performClick()
        foco().performTextClearance()
        noFim()
        tela.waitUntil { objetivos().size == 1 }
        desfazer()
        assertEquals("Nadar dia 12", objetivos()[0])
        assertEquals(1, banco.lembretes().count { l -> banco.objetivos().any { it.id == l.objetivoId && it.mes == 3 } })
    }

    @Test
    fun c_diario() {
        val hoje = LocalDate.now()
        assumeTrue(hoje.year == 2027)
        tela.runOnUiThread { c.escreverHoje() }
        val dia = c.dias[hoje.dayOfMonth - 1]
        tela.waitUntil(5000) { dia.campo.comFoco }
        escrever("Corri 3 km\nLi um")
        tela.waitUntil(5000) { banco.dias() == listOf(Dia(hoje, "Corri 3 km\nLi um")) }
        // mudanças que chegam não trocam o que se está escrevendo
        escrever(" cap")
        tela.runOnUiThread { c.recarregar() }
        escrever("ítulo!")
        assertEquals("Corri 3 km\nLi um capítulo!", dia.campo.texto)
        foto("diario")
        val outro = if (hoje.monthValue == 12) 11 else 12
        tela.runOnUiThread { c.abrirMes(outro) }
        assertEquals("Corri 3 km\nLi um capítulo!", banco.dias().single().texto)

        // no fim da página, o texto continua à vista enquanto cresce
        val ultimo = c.dias.last()
        tela.runOnUiThread { ultimo.campo.focar() }
        tela.waitUntil(5000) { ultimo.campo.comFoco }
        repeat(6) { escrever("linha $it\n") }
        foto("ultimo-dia")
        foco().performTextClearance()
        tela.runOnUiThread { c.guardarTudo() }
        assertEquals(1, banco.dias().size)
    }

    @Test
    fun d_janela_do_objetivo() {
        abrirMes("Abril")
        noFim()
        escrever("Viajar")
        enter()
        tela.onNodeWithContentDescription("Mais opções de Viajar").performClick()
        foto("menu")
        tela.onNodeWithText("Lembretes, mês e situação…").performClick()
        tela.onNodeWithText("Adicionar lembrete").performClick()
        tela.onNodeWithText("01/04/2027").assertIsDisplayed()
        foto("objetivo")
        tela.onNodeWithContentDescription("Mês: Abril").performClick()
        tela.onNodeWithText("Maio").performClick()
        tela.onNodeWithText("Salvar").performClick()
        tela.waitForIdle()
        assertEquals(5, c.mes)
        assertEquals(listOf("Viajar"), objetivos())
        tela.onNodeWithText("1 abr, 09:00").assertIsDisplayed()
    }

    @Test
    fun e_conta() {
        val mailpit = InstrumentationRegistry.getArguments().getString("mailpit")
        tela.onNodeWithContentDescription("Conta. Entrar para sincronizar").performClick()
        val email = "teste-${System.currentTimeMillis()}@example.com"
        tela.onNodeWithText("E-mail").performTextInput(email)
        tela.onNodeWithText("Receber código").performClick()
        if (mailpit == null) {
            // sem servidor, a janela explica o erro e continua aberta
            tela.waitUntil(15_000) { tela.onAllNodes(hasText("Sem conexão", substring = true)).fetchSemanticsNodes().isNotEmpty() }
            foto("sem-conexao")
            return
        }
        tela.waitUntil(15_000) { tela.onAllNodes(hasText("Código de 6 dígitos")).fetchSemanticsNodes().isNotEmpty() }
        val busca = URI("$mailpit/api/v1/search?query=to:$email&limit=1").toURL().readText()
        val assunto = JSONObject(busca).getJSONArray("messages").getJSONObject(0).getString("Subject")
        tela.onNodeWithText("Código de 6 dígitos").performTextInput(assunto.take(6))
        tela.onNodeWithText("Entrar").performClick()
        tela.waitUntil(15_000) { tela.onAllNodes(hasText("Este aparelho")).fetchSemanticsNodes().isNotEmpty() }
        foto("conta")
        assertTrue(c.app.situacao.value is Situacao.EmDia)
        assertEquals(false, banco.temPendentes)
        tela.onNodeWithText("Excluir conta").performClick()
        tela.onAllNodes(hasText("Excluir conta"))[1].performClick()
        tela.waitUntil(15_000) { c.app.situacao.value == Situacao.SemConta }
    }
}
