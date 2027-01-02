package objetivos.nucleo

import java.nio.ByteBuffer
import java.security.MessageDigest
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.util.UUID

/**
 * A data escrita no texto do objetivo, como "Ler 2 livros, todo domingo às 18h". Regras em
 * docs/lembretes.md. [relativa]: "hoje" e "amanhã" valem para o dia em que foram escritas.
 */
data class Frase(
    val inicio: Int,
    val texto: String,
    val quando: LocalDateTime,
    val repeticao: Repeticao,
    val relativa: Boolean,
) {
    companion object {
        private const val HORA_PADRAO = 9
        private val SEMANA = listOf("segunda", "terça", "quarta", "quinta", "sexta", "sábado", "domingo")

        // "dia 10h" e "todo dia 7:30" trazem uma hora, não um dia do mês
        private const val DATA =
            """(?<toda>tod[oa]s? (?:[oa]s )?)(?:""" +
                """(?<semana>domingo|segunda|ter[çc]a|quarta|quinta|sexta|s[áa]bado)(?:-feira)?s?(?!\p{L})""" +
                """|dias?(?!\p{L})(?: (?<tododia>[0-9]{1,2})º?(?![0-9:h]))?)""" +
                """|(?<amanha>amanh[ãa])(?!\p{L})""" +
                """|(?<hoje>hoje)(?!\p{L})""" +
                """|dia (?<dia>[0-9]{1,2})º?(?![0-9:h])"""
        private const val HORA =
            """,? [àa]s (?<h1>[0-9]{1,2})(?:h(?<m1>[0-9]{2})?|:(?<m2>[0-9]{2}))?(?![\p{N}\p{L}])""" +
                """|,? (?<h2>[0-9]{1,2})(?:h(?<m3>[0-9]{2})?|:(?<m4>[0-9]{2}))(?![\p{N}\p{L}])"""

        // (?iu): sem o "u", as letras com acento não seriam comparadas sem diferenciar maiúsculas
        private val PADRAO = Regex("""(?iu)(?<![\p{L}\p{N}-])(?:$DATA)(?:$HORA)?""")

        /** Nulo se o texto não tem data ou se ela não existe, como dia 30 em fevereiro. */
        fun ler(texto: String, mes: Int, agora: LocalDateTime): Frase? {
            val x = PADRAO.find(texto) ?: return null
            fun grupo(vararg nomes: String) = nomes.firstNotNullOfOrNull { x.groups[it]?.value }
            val dia = grupo("tododia", "dia")?.toInt()
            val h = grupo("h1", "h2")?.toInt() ?: HORA_PADRAO
            val m = grupo("m1", "m2", "m3", "m4")?.toInt() ?: 0
            if (h > 23 || m > 59 || (dia != null && dia !in 1..31)) return null
            val hora = LocalTime.of(h, m)
            fun em(data: LocalDate, r: Repeticao, relativa: Boolean = false) =
                Frase(x.range.first, x.value, data.atTime(hora), r, relativa)

            val hoje = agora.toLocalDate()
            if (grupo("hoje") != null) return em(hoje, Repeticao.NENHUMA, true)
            if (grupo("amanha") != null) return em(hoje.plusDays(1), Repeticao.NENHUMA, true)
            val inicio = LocalDate.of(2027, mes, 1)
            if (grupo("toda") == null) {
                return if (dia!! <= inicio.lengthOfMonth()) em(inicio.withDayOfMonth(dia), Repeticao.NENHUMA) else null
            }
            // o que se repete começa no mês do objetivo ou, se ele já chegou, na próxima vez
            var data = maxOf(inicio, hoje)
            if (data.atTime(hora) <= agora) data = data.plusDays(1)
            val semana = grupo("semana")?.lowercase()?.replace("terca", "terça")?.replace("sabado", "sábado")
            if (semana != null) {
                while (data.dayOfWeek.ordinal != SEMANA.indexOf(semana)) data = data.plusDays(1)
                return em(data, Repeticao.SEMANAL)
            }
            if (dia == null) return em(data, Repeticao.DIARIA)
            while (data.dayOfMonth != dia) data = data.plusDays(1)
            return em(data, Repeticao.MENSAL)
        }

        /** O lembrete criado pela frase tem sempre o mesmo id, em qualquer aparelho. */
        fun idDoLembrete(objetivo: UUID): UUID {
            val dados = ByteBuffer.allocate(21)
                .putLong(objetivo.mostSignificantBits).putLong(objetivo.leastSignificantBits)
                .put("frase".toByteArray())
            val b = MessageDigest.getInstance("SHA-256").digest(dados.array())
            b[6] = (b[6].toInt() and 0x0F or 0x80).toByte()
            b[8] = (b[8].toInt() and 0x3F or 0x80).toByte()
            return ByteBuffer.wrap(b).run { UUID(getLong(), getLong()) }
        }

        /**
         * Os lembretes do objetivo depois de uma mudança no texto ou no mês. Se a data escrita
         * continua a mesma nada muda, nem se a pessoa apagou o lembrete.
         */
        fun aplicar(antes: Objetivo?, depois: Objetivo, lembretes: List<Lembrete>, agora: LocalDateTime): List<Lembrete> {
            val velha = antes?.let { ler(it.titulo, it.mes, agora) }
            val nova = ler(depois.titulo, depois.mes, agora)
            val mesmoMes = antes?.mes == depois.mes || nova?.relativa == true
            if (velha?.texto.equals(nova?.texto, ignoreCase = true) && mesmoMes) return lembretes

            val id = idDoLembrete(depois.id)
            val outros = lembretes.filter { it.id != id }
            if (nova == null || nova.quando <= agora) return outros
            return outros + Lembrete(id, depois.id, nova.quando, nova.repeticao)
        }

        /** "Ler 2 livros, todo domingo às 18h" vira "Ler 2 livros". */
        fun semData(texto: String): String {
            val x = PADRAO.find(texto) ?: return texto
            val antes = texto.substring(0, x.range.first).trimEnd(' ', ',', '-', '–', '(')
            val resto = texto.substring(x.range.last + 1).trimStart(' ', ')')
            val espaco = if (antes.isNotEmpty() && resto.isNotEmpty() && resto[0] !in ".,;!?") " " else ""
            return (antes + espaco + resto).trim(' ', ',').ifEmpty { texto }
        }
    }
}
