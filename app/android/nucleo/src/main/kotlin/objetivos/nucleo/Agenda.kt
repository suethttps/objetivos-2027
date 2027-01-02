package objetivos.nucleo

import java.time.LocalDateTime
import java.util.UUID

/** Um aviso a mostrar em um momento. */
data class Aviso(val objetivoId: UUID, val titulo: String, val mes: Int, val quando: LocalDateTime)

object Agenda {
    private const val PRAZO_DIAS = 60L

    /** Os avisos depois de [desde], em ordem, pelos próximos 60 dias. */
    fun proximos(objetivos: List<Objetivo>, lembretes: List<Lembrete>, desde: LocalDateTime): List<Aviso> {
        val abertos = objetivos.filter { !it.excluido && it.status != Status.CONCLUIDO }.associateBy { it.id }
        return lembretes.filter { it.ativo && !it.excluido }.flatMap { l ->
            val o = abertos[l.objetivoId] ?: return@flatMap emptyList()
            // a data já foi dita pelo aviso: repeti-la não ajuda
            val titulo = if (l.id == Frase.idDoLembrete(o.id)) Frase.semData(o.titulo) else o.titulo
            ocorrencias(l, desde).map { Aviso(o.id, titulo, o.mes, it) }
        }.sortedBy { it.quando }
    }

    fun ocorrencias(l: Lembrete, desde: LocalDateTime): List<LocalDateTime> {
        if (l.repeticao == Repeticao.NENHUMA) return listOf(l.dataHora).filter { it > desde }
        // sempre a partir da data original: dia 31 vira 28 em fevereiro e volta a 31 em março
        return generateSequence(0L) { it + 1 }
            .map {
                when (l.repeticao) {
                    Repeticao.DIARIA -> l.dataHora.plusDays(it)
                    Repeticao.SEMANAL -> l.dataHora.plusWeeks(it)
                    else -> l.dataHora.plusMonths(it)
                }
            }
            .takeWhile { it <= desde.plusDays(PRAZO_DIAS) }
            .filter { it > desde }
            .toList()
    }
}
