package objetivos.app

import java.time.LocalDate
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import objetivos.nucleo.Repeticao
import objetivos.nucleo.Situacao
import objetivos.nucleo.Status

/** Datas e recados em português, sem depender do idioma do aparelho. */
object Textos {
    private val SEMANA = listOf(
        "segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado", "domingo",
    )
    private val HORA = DateTimeFormatter.ofPattern("HH:mm")

    val REPETICOES = mapOf(
        Repeticao.NENHUMA to "Não repetir",
        Repeticao.DIARIA to "Todo dia",
        Repeticao.SEMANAL to "Toda semana",
        Repeticao.MENSAL to "Todo mês",
    )
    val SITUACOES = mapOf(
        Status.PENDENTE to "Pendente",
        Status.EM_ANDAMENTO to "Em andamento",
        Status.CONCLUIDO to "Concluído",
    )

    fun mes(mes: Int) = Folhas[mes].nome.lowercase()

    fun semana(d: LocalDate) = SEMANA[d.dayOfWeek.ordinal]

    fun dia(d: LocalDate) = "${semana(d)}, ${d.dayOfMonth} de ${mes(d.monthValue)}"

    fun hora(q: LocalDateTime): String = q.format(HORA)

    fun quando(q: LocalDateTime) = "${dia(q.toLocalDate())} às ${hora(q)}"

    fun quandoCurto(q: LocalDateTime) = "${q.dayOfMonth} ${mes(q.monthValue).take(3)}, ${hora(q)}"

    fun repete(r: Repeticao) = if (r == Repeticao.NENHUMA) "" else ", ${REPETICOES.getValue(r).lowercase()}"

    fun resumo(total: Int, feitos: Int, dias: Int): String {
        val objetivos = when {
            total == 0 -> "Folha em branco"
            total == feitos -> "Tudo riscado. Folha completa!"
            feitos == 0 && total == 1 -> "1 coisa para fazer acontecer"
            feitos == 0 -> "$total coisas para fazer acontecer"
            feitos == 1 -> "1 de $total riscado"
            else -> "$feitos de $total riscados"
        }
        return when (dias) {
            0 -> objetivos
            1 -> "$objetivos  ·  1 dia escrito"
            else -> "$objetivos  ·  $dias dias escritos"
        }
    }

    fun situacao(s: Situacao) = when (s) {
        Situacao.SemConta -> "Entrar para sincronizar"
        Situacao.Sincronizando -> "Sincronizando…"
        Situacao.SemConexao -> "Sem conexão; tenta de novo sozinho"
        Situacao.SessaoEncerrada -> "A sessão terminou. Entre de novo"
        is Situacao.Erro -> s.mensagem
        is Situacao.EmDia -> s.desde?.let { "Sincronizado às ${hora(it)}" } ?: "Conectado"
    }
}
