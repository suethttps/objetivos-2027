package objetivos.nucleo

import java.io.File
import java.time.LocalDateTime
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** Casos que os três apps seguem, em contracts/casos. */
private fun casos(arquivo: String) = Json.parseToJsonElement(File(System.getProperty("casos"), arquivo).readText())

private fun JsonObject.campo(nome: String) = getValue(nome).jsonPrimitive.content

class ColagemTeste {
    @Test
    fun `segue os casos comuns`() {
        for (c in casos("colagem.json").jsonArray.map { it.jsonObject }) {
            assertEquals(Json.decodeFromJsonElement<List<ItemColado>>(c.getValue("itens")), Colagem.ler(c.campo("texto")))
        }
    }
}

class FraseTeste {
    // sexta-feira
    private val agora = LocalDateTime.of(2027, 1, 1, 16, 0)

    @Test
    fun `segue os casos comuns`() {
        val casos = casos("frases.json").jsonObject
        val agora = lerDataHora(casos.campo("agora"))
        for (c in casos.getValue("entende").jsonArray.map { it.jsonObject }) {
            val texto = c.campo("texto")
            val f = assertNotNull(Frase.ler(texto, c.getValue("mes").jsonPrimitive.int, agora), texto)
            assertEquals(
                listOf(c.campo("trecho"), c.campo("quando"), c.campo("repeticao")),
                listOf(f.texto, f.quando.comoTexto(), f.repeticao.texto),
            )
            assertEquals(f.texto, texto.substring(f.inicio, f.inicio + f.texto.length))
        }
        val ignora = casos.getValue("ignora").jsonObject
        for (t in ignora.getValue("textos").jsonArray.map { it.jsonPrimitive.content }) {
            assertNull(Frase.ler(t, ignora.getValue("mes").jsonPrimitive.int, agora), t)
        }
        for (c in casos.getValue("sem_data").jsonArray.map { it.jsonObject }) {
            assertEquals(c.campo("limpo"), Frase.semData(c.campo("texto")))
        }
        val id = casos.getValue("id_do_lembrete").jsonObject
        assertEquals(UUID.fromString(id.campo("lembrete")), Frase.idDoLembrete(UUID.fromString(id.campo("objetivo"))))
    }

    @Test
    fun `o lembrete acompanha o texto`() {
        val o = Objetivo(novoId(), "Ligar amanhã 9h", mes = 1)
        val outro = lembrete("2027-01-09T09:00").copy(objetivoId = o.id)
        val criados = Frase.aplicar(null, o, listOf(outro), agora)
        assertEquals(listOf(outro, Lembrete(Frase.idDoLembrete(o.id), o.id, lerDataHora("2027-01-02T09:00"))), criados)

        // dias depois, corrigir outra parte do texto não empurra o "amanhã"; mudar a data, sim
        val depois = agora.plusDays(5)
        assertEquals(criados, Frase.aplicar(o, o.copy(titulo = "Ligar para a vó amanhã 9h"), criados, depois))
        val mudou = Frase.aplicar(o, o.copy(titulo = "Ligar amanhã 10h"), criados, depois)
        assertEquals("2027-01-07T10:00", mudou[1].dataHora.comoTexto())
        // apagado pela pessoa, não volta sozinho
        assertEquals(listOf(outro), Frase.aplicar(o, o.copy(titulo = "Ligar já, amanhã 9h"), listOf(outro), agora))
        assertEquals(listOf(outro), Frase.aplicar(o, o.copy(titulo = "Ligar"), criados, agora))
        // data que já passou não cria lembrete
        assertTrue(Frase.aplicar(null, o.copy(titulo = "Ligar hoje 8h"), emptyList(), agora).isEmpty())

        val dia = o.copy(titulo = "Pagar dia 12")
        val emMarco = Frase.aplicar(dia, dia.copy(mes = 3), Frase.aplicar(null, dia, emptyList(), agora), agora)
        assertEquals("2027-03-12T09:00", emMarco.single().dataHora.comoTexto())
    }
}

class AgendaTeste {
    private val agora = LocalDateTime.of(2027, 1, 15, 12, 0)

    private fun dias(quando: String, r: Repeticao) =
        Agenda.ocorrencias(lembrete(quando, r), agora).map { it.toLocalDate().toString() }

    @Test
    fun `calcula as repeticoes`() {
        assertEquals(listOf("2027-12-31"), dias("2027-12-31T09:00", Repeticao.NENHUMA))
        assertTrue(dias("2027-01-15T09:00", Repeticao.NENHUMA).isEmpty())
        assertEquals(listOf("2027-01-31", "2027-02-28"), dias("2026-12-31T09:00", Repeticao.MENSAL))
        assertEquals(listOf("2027-01-22", "2027-01-29"), dias("2027-01-01T09:00", Repeticao.SEMANAL).take(2))
        assertEquals(60, dias("2027-01-01T09:00", Repeticao.DIARIA).size)
    }

    @Test
    fun `so avisa objetivos abertos e lembretes ativos`() {
        val aberto = Objetivo(novoId(), "a", mes = 1, status = Status.EM_ANDAMENTO)
        val feito = Objetivo(novoId(), "f", mes = 1, status = Status.CONCLUIDO)
        val l = lembrete("2027-02-01T09:00")
        val lembretes = listOf(
            l.copy(objetivoId = aberto.id), l.copy(objetivoId = aberto.id, ativo = false), l.copy(objetivoId = feito.id), l,
        )
        assertEquals("a", Agenda.proximos(listOf(aberto, feito), lembretes, agora).single().titulo)
    }
}
