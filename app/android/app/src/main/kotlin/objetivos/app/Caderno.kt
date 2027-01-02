package objetivos.app

import android.app.Application
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import java.time.LocalDate
import java.time.LocalDateTime
import java.util.UUID
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import objetivos.nucleo.Agenda
import objetivos.nucleo.Aviso
import objetivos.nucleo.Banco
import objetivos.nucleo.Colagem
import objetivos.nucleo.Dia
import objetivos.nucleo.Frase
import objetivos.nucleo.Lembrete
import objetivos.nucleo.MAX_DESCRICAO
import objetivos.nucleo.MAX_TEXTO_DIA
import objetivos.nucleo.MAX_TITULO
import objetivos.nucleo.Objetivo
import objetivos.nucleo.Status
import objetivos.nucleo.novoId

/** Um texto na folha, com o cursor e o foco. */
@Stable
class Campo {
    var valor by mutableStateOf(TextFieldValue())
    var comFoco by mutableStateOf(false)

    /** Pede o cursor; a tela atende quando o campo já existe nela. */
    var querFoco by mutableStateOf(false)

    val texto get() = valor.text

    fun por(t: String) {
        valor = TextFieldValue(t, TextRange(t.length))
    }

    fun focar() {
        querFoco = true
    }

    /** O que o teclado escreveu e a folha trocou por outra coisa, como uma lista que virou linhas. */
    private var recusado: String? = null

    /** Conta as recusas, para a tela redesenhar o campo em cada uma. */
    var recusas by mutableIntStateOf(0)
        private set

    /**
     * Recebe o que veio do teclado. Até o próximo quadro, o Android ainda tem o texto recusado e pode
     * entregá-lo de novo; só o que mudou desde então é novidade.
     */
    fun receber(v: TextFieldValue, aoEscrever: (TextFieldValue) -> Unit) {
        val velho = recusado
        if (velho == null) {
            aoEscrever(v)
        } else {
            val novo = entrou(velho, v.text)
            if (novo.isNotEmpty()) (texto + novo).let { aoEscrever(TextFieldValue(it, TextRange(it.length))) }
        }
        if (texto != v.text) {
            recusado = v.text
            recusas++
        }
    }

    /** A tela já passou ao Android o texto certo. */
    fun redesenhado(ate: Int) {
        if (ate == recusas) recusado = null
    }
}

/** O trecho novo entre o que há em comum no começo e no fim. */
private fun entrou(antes: String, depois: String): String {
    val inicio = antes.commonPrefixWith(depois).length
    val fim = antes.substring(inicio).commonSuffixWith(depois.substring(inicio)).length
    return depois.substring(inicio, depois.length - fim)
}

private fun limpar(t: String) = t.replace("\u0000", "")

/** Uma linha da página de objetivos; sem [objetivo], ainda em branco. */
@Stable
class Linha(val chave: Long, private val mes: Int) {
    val titulo = Campo()
    val detalhes = Campo()
    var objetivo by mutableStateOf<Objetivo?>(null)
    var lembretes by mutableStateOf(emptyList<Lembrete>())
    var menuAberto by mutableStateOf(false)

    /** Como estava quando a pessoa começou a mexer, para desfazer. */
    var antes: Pair<Objetivo, List<Lembrete>>? = null

    /** Onde uma linha em branco entra; sem ele, no fim da folha. */
    var depoisDe: UUID? = null

    val status get() = objetivo?.status ?: Status.PENDENTE
    val emUso get() = titulo.comFoco || detalhes.comFoco || titulo.querFoco || detalhes.querFoco || menuAberto
    val emBranco get() = objetivo == null && titulo.texto.isBlank()

    private val daFrase get() = objetivo?.let { o -> lembretes.find { it.id == Frase.idDoLembrete(o.id) } }

    /** O objetivo como está escrito na tela. */
    fun novo(): Objetivo = (objetivo ?: Objetivo(SEM_ID, "", mes = mes))
        .copy(titulo = limpar(titulo.texto).trim(), descricao = limpar(detalhes.texto).trimEnd())

    fun mudou(): Boolean {
        val n = novo()
        return n.titulo != objetivo?.titulo.orEmpty() || n.descricao != objetivo?.descricao.orEmpty().trimEnd()
    }

    fun mostrar(o: Objetivo, novos: List<Lembrete>) {
        val escrevendo = mudou()
        objetivo = o
        lembretes = novos
        depoisDe = null
        // um espaço ou uma linha vazia no fim ainda não é mudança: fica como está enquanto se escreve
        if (!escrevendo && (!emUso || mudou())) {
            titulo.por(o.titulo)
            detalhes.por(o.descricao)
        }
    }

    /** O trecho que vira lembrete. */
    fun grifo(): IntRange? {
        if (status == Status.CONCLUIDO || !(objetivo == null || daFrase?.ativo == true || mudou())) return null
        return Frase.ler(titulo.texto, mes, LocalDateTime.now())?.let { it.inicio until it.inicio + it.texto.length }
    }

    /** O próximo lembrete que não aparece grifado no texto. */
    fun sino(): LocalDateTime? {
        if (status == Status.CONCLUIDO) return null
        val agora = LocalDateTime.now()
        return lembretes.filter { it.ativo && it != daFrase }.mapNotNull { Agenda.ocorrencias(it, agora).firstOrNull() }.minOrNull()
    }

    /** O recado do pé da folha; verdadeiro se é um lembrete. */
    fun dica(avisosLigados: Boolean): Pair<String, Boolean> {
        if (detalhes.comFoco) return "Enter em uma linha vazia: novo objetivo" to false
        val agora = LocalDateTime.now()
        val novo = novo()
        val f = Frase.ler(novo.titulo, mes, agora) ?: return "“todo domingo 18h” vira lembrete" to false
        // o que já está guardado vale mais que a conta refeita: "amanhã" é do dia em que foi escrito
        val l = Frase.aplicar(objetivo, novo, lembretes, agora).find { it.id == Frase.idDoLembrete(novo.id) }
        val quando = l?.let { Agenda.ocorrencias(it, agora).firstOrNull() ?: it.dataHora.takeIf { q -> q > agora } }
        return when {
            quando != null && avisosLigados -> "Vou lembrar ${Textos.quando(quando)}${Textos.repete(l.repeticao)}" to true
            quando != null -> "As notificações do app estão desligadas" to false
            f.quando <= agora -> "Essa data já passou, então não vou lembrar" to false
            else -> "Sem lembrete para essa data" to false
        }
    }

    /** Abre uma linha de detalhe no fim, pronta para escrever. */
    fun escreverDetalhe() {
        val t = detalhes.texto
        detalhes.por(if (t.isEmpty() || t.endsWith("\n")) t else "$t\n")
        detalhes.focar()
    }

    private companion object {
        val SEM_ID = UUID(0, 0)
    }
}

/** Um dia do diário. */
@Stable
class LinhaDia(val data: LocalDate) {
    val campo = Campo()
    private var guardado = ""

    private fun limpo() = limpar(campo.texto).trimEnd()

    fun mostrar(texto: String) {
        // o que a pessoa está escrevendo não é trocado
        val escrevendo = limpo() != guardado
        guardado = texto
        if (!escrevendo && limpo() != texto) campo.por(texto)
    }

    /** O texto a gravar, se mudou. */
    fun aGuardar(): String? = limpo().takeIf { it != guardado }?.also { guardado = it }
}

class ComDesfazer(val texto: String, val desfazer: (Banco) -> Unit)

/** O que volta da janela com lembretes, mês e situação. */
class Edicao(
    val antes: Objetivo,
    val lembretesAntes: List<Lembrete>,
    val depois: Objetivo,
    val lembretes: List<Lembrete>,
)

/**
 * O caderno: cada mês abre em duas páginas, os objetivos e o diário. As regras são as mesmas dos
 * apps Windows e Linux.
 */
@Stable
class Caderno(app: Application) : AndroidViewModel(app) {
    val app = app as App
    private val banco = this.app.banco
    val avisos get() = app.avisos

    var mes by mutableIntStateOf(1)
        private set
    var noDiario by mutableStateOf(false)
        private set
    var hoje: LocalDate by mutableStateOf(LocalDate.now())
        private set
    val linhas = mutableStateListOf<Linha>()
    val dias = mutableStateListOf<LinhaDia>()

    /** Objetivos e quantos foram concluídos, por mês. */
    var contas by mutableStateOf(List(12) { 0 to 0 })
        private set
    var diasEscritos by mutableIntStateOf(0)
        private set
    var proximo by mutableStateOf<Aviso?>(null)
        private set
    var recado by mutableStateOf<ComDesfazer?>(null)
        private set
    var editando by mutableStateOf<Pair<Objetivo, List<Lembrete>>?>(null)
    var naConta by mutableStateOf(false)
    var avisosLigados by mutableStateOf(true)
        private set
    val temLembretes get() = proximo != null

    private var chaves = 0L
    private var espera: Job? = null

    init {
        mes = if (hoje.year == ANO) hoje.monthValue else 1
        abrirFolha()
        recarregar()
        // sem o Main.immediate do escopo: a folha só se refaz depois que quem gravou terminou, senão a
        // linha que acabou de ganhar um objetivo apareceria duas vezes
        viewModelScope.launch(Dispatchers.Main) { this@Caderno.app.mudancas.collect { recarregar() } }
    }

    // ---------- guardar ----------

    fun guardarTudo() {
        linhas.toList().forEach { guardar(it) }
        for (d in dias) d.aGuardar()?.let { banco.escrever(Dia(d.data, it)) }
    }

    /** Grava o que foi escrito. Uma linha sem texto fica como estava no banco. */
    private fun guardar(l: Linha) {
        var novo = l.novo()
        if (!l.mudou() || novo.titulo.isEmpty()) return
        if (l.objetivo == null) novo = novo.copy(id = novoId())
        val lembretes = Frase.aplicar(l.objetivo, novo, l.lembretes, LocalDateTime.now())
        l.objetivo = banco.salvar(novo, lembretes, l.depoisDe)
        l.lembretes = lembretes
    }

    private fun guardarLogo() {
        espera?.cancel()
        espera = viewModelScope.launch {
            delay(1000)
            guardarTudo()
        }
    }

    /** Ao voltar para a tela: o dia pode ter virado e pode haver novidade na conta. */
    fun voltar() {
        hoje = LocalDate.now()
        avisosLigados = avisos.ligados
        recarregar()
        app.sincronizar()
    }

    // ---------- mostrar ----------

    fun abrirMes(novo: Int) {
        if (novo == mes || novo !in 1..12) return
        guardarTudo()
        mes = novo
        abrirFolha()
        recarregar()
    }

    fun abrirPagina(diario: Boolean) {
        noDiario = diario
    }

    /** Uma folha nova, ainda sem os textos. */
    private fun abrirFolha() {
        linhas.clear()
        dias.clear()
        val primeiro = LocalDate.of(ANO, mes, 1)
        repeat(primeiro.lengthOfMonth()) { dias += LinhaDia(primeiro.plusDays(it.toLong())) }
    }

    fun recarregar() {
        val objetivos = banco.objetivos()
        val lembretes = banco.lembretes()
        contas = List(12) { i ->
            val doMes = objetivos.filter { it.mes == i + 1 }
            doMes.size to doMes.count { it.status == Status.CONCLUIDO }
        }
        proximo = Agenda.proximos(objetivos, lembretes, LocalDateTime.now()).firstOrNull()
        montarFolha(objetivos.filter { it.mes == mes }, lembretes.groupBy { it.objetivoId })
        val escritos = banco.dias().filter { it.data.year == ANO && it.data.monthValue == mes }.associate { it.data to it.texto }
        diasEscritos = escritos.size
        for (d in dias) d.mostrar(escritos[d.data].orEmpty())
    }

    private fun novaLinha() = Linha(++chaves, mes)

    /**
     * Deixa a folha igual ao banco sem recriar as linhas: quem está escrevendo não perde o cursor
     * quando a sincronização traz mudanças.
     */
    private fun montarFolha(objetivos: List<Objetivo>, lembretes: Map<UUID, List<Lembrete>>) {
        val existentes = linhas.filter { it.objetivo != null }.associateBy { it.objetivo!!.id }
        val certas = objetivos.map { o ->
            (existentes[o.id] ?: novaLinha()).apply { mostrar(o, lembretes[o.id].orEmpty()) }
        }.toMutableList()
        // linhas em branco no meio, onde a pessoa está para escrever
        var fim: Linha? = null
        for (l in linhas.filter { it.objetivo == null }) {
            val lugar = l.depoisDe?.let { d -> certas.indexOfFirst { it.objetivo?.id == d } } ?: -1
            val emUso = l.emUso || l.mudou()
            if (lugar >= 0) {
                if (emUso) certas.add(lugar + 1, l)
            } else if (fim == null && (l.depoisDe == null || emUso)) {
                l.depoisDe = null
                fim = l
            }
        }
        certas += fim ?: novaLinha()
        if (certas != linhas.toList()) {
            linhas.clear()
            linhas += certas
        }
    }

    // ---------- diário ----------

    fun escreveuDia(d: LinhaDia, v: TextFieldValue) {
        val antes = d.campo.texto
        d.campo.valor = limitar(v, MAX_TEXTO_DIA)
        if (d.campo.texto != antes) guardarLogo()
    }

    fun saiuDoDia(d: LinhaDia) {
        d.aGuardar()?.let { banco.escrever(Dia(d.data, it)) }
    }

    fun escreverHoje() {
        if (hoje.year != ANO) return
        abrirMes(hoje.monthValue)
        abrirPagina(true)
        dias[hoje.dayOfMonth - 1].campo.focar()
    }

    // ---------- objetivos ----------

    fun escreverNoFim() {
        linhas.lastOrNull()?.titulo?.focar()
    }

    fun escreveuTitulo(l: Linha, v: TextFieldValue) {
        val antes = l.titulo.texto
        val entrou = entrou(antes, v.text)
        when {
            '\n' !in v.text -> l.titulo.valor = limitar(v, MAX_TITULO)
            entrou == "\n" -> return abrirDepois(l)
            else -> {
                val uma = entrou.trim()
                // uma linha só entra no texto; várias viram objetivos
                if ('\n' in uma || (l.titulo.texto.isBlank() && uma.length > MAX_TITULO)) return colar(l, entrou)
                val inicio = antes.commonPrefixWith(v.text).length
                val resto = v.text.substring(inicio + entrou.length)
                val junto = TextFieldValue(antes.take(inicio) + uma + resto, TextRange(inicio + uma.length))
                l.titulo.valor = limitar(junto, MAX_TITULO)
            }
        }
        if (l.titulo.texto != antes) guardarLogo()
    }

    fun escreveuDetalhes(l: Linha, v: TextFieldValue) {
        val antes = l.detalhes.valor
        if (entrou(antes.text, v.text) == "\n") {
            val inicio = antes.text.lastIndexOf('\n', antes.selection.min - 1) + 1
            val fim = antes.text.indexOf('\n', antes.selection.min).let { if (it < 0) antes.text.length else it }
            // Enter em uma linha vazia termina os detalhes
            if (antes.text.substring(inicio, fim).isBlank()) {
                l.detalhes.por(antes.text.removeRange(maxOf(inicio - 1, 0), fim).trimEnd())
                return abrirDepois(l)
            }
        }
        l.detalhes.valor = limitar(v, MAX_DESCRICAO)
        if (l.detalhes.texto != antes.text) guardarLogo()
    }

    fun entrou(l: Linha) {
        if (!l.mudou()) l.antes = l.objetivo?.let { it to l.lembretes }
    }

    fun saiu(l: Linha) {
        if (l !in linhas) return
        guardar(l)
        // apagar o texto todo apaga o objetivo; ir para os detalhes ou abrir o menu, não
        viewModelScope.launch {
            delay(60)
            if (l in linhas && l.objetivo != null && l.titulo.texto.isBlank() && !l.emUso) apagar(l)
        }
    }

    /** Liga a situação ou, se já está nela, volta a pendente. */
    fun mudarStatus(l: Linha, s: Status) {
        guardar(l)
        l.objetivo?.let { banco.mudarStatus(it, if (it.status == s) Status.PENDENTE else s) }
    }

    fun mover(l: Linha, passo: Int) {
        guardarTudo()
        l.objetivo?.let { banco.mover(it, passo) }
    }

    fun editar(l: Linha) {
        guardarTudo()
        editando = l.objetivo?.let { it to l.lembretes }
    }

    /** Abre uma linha em branco logo abaixo ou, no fim da folha, vai para a que já existe. */
    fun abrirDepois(l: Linha) {
        guardar(l)
        val id = l.objetivo?.id ?: return
        recarregar()
        val i = linhas.indexOf(l)
        if (i < 0) return
        if (linhas.getOrNull(i + 1)?.emBranco != true) linhas.add(i + 1, novaLinha().apply { depoisDe = id })
        linhas[i + 1].titulo.focar()
    }

    /**
     * Cria um objetivo por linha colada, na ordem, no lugar da linha em branco ou abaixo da linha
     * escrita.
     */
    private fun colar(l: Linha, texto: String) {
        guardar(l)
        var antes = l.objetivo?.id ?: l.depoisDe
        val criados = Colagem.ler(texto).map { item ->
            val status = if (item.feito) Status.CONCLUIDO else Status.PENDENTE
            val o = Objetivo(novoId(), item.titulo, item.descricao, mes, status)
            banco.salvar(o, Frase.aplicar(null, o, emptyList(), LocalDateTime.now()), antes)
            if (antes != null) antes = o.id
            o.id
        }
        if (criados.isEmpty()) return
        // a linha em branco do meio continua depois do que foi colado
        if (l.objetivo == null) {
            l.titulo.por("")
            l.depoisDe = antes
        }
        recarregar()
        val recado = if (criados.size == 1) "1 objetivo colado" else "${criados.size} objetivos colados"
        oferecerDesfazer(recado) { it.excluir(*criados.toTypedArray()) }
    }

    fun podeVirarDetalhe(l: Linha) = linhas.getOrNull(linhas.indexOf(l) - 1)?.objetivo != null

    /** A linha vira detalhe do objetivo de cima. */
    fun virarDetalhe(l: Linha) {
        val cima = linhas.getOrNull(linhas.indexOf(l) - 1) ?: return
        if (cima.objetivo == null) return
        if (l.emBranco) return cima.escreverDetalhe()
        guardarTudo()
        val o = l.objetivo ?: return
        val dono = cima.objetivo ?: return
        val descricao = listOf(dono.descricao, o.titulo, o.descricao).filter { it.isNotEmpty() }.joinToString("\n")
        if (descricao.length > MAX_DESCRICAO) return
        val (lembretes, doDono) = l.lembretes to cima.lembretes
        banco.excluir(o.id)
        banco.salvar(dono.copy(descricao = descricao), doDono)
        recarregar()
        cima.detalhes.por(descricao)
        cima.detalhes.focar()
        oferecerDesfazer("Virou detalhe") {
            it.salvar(dono, doDono)
            it.salvar(o, lembretes)
        }
    }

    /** Apaga a linha vazia e leva o cursor para a de cima. */
    fun apagarEVoltar(l: Linha) {
        val i = linhas.indexOf(l)
        // sozinha na folha, não há para onde ir
        val vizinha = linhas.getOrNull(i - 1) ?: return
        vizinha.titulo.focar()
        if (l.objetivo != null || l.depoisDe != null) apagar(l)
    }

    /** Apaga a linha, com opção de desfazer. */
    fun apagar(l: Linha) {
        val o = l.objetivo
        if (o == null) {
            if (l.depoisDe != null) linhas.remove(l)
            return
        }
        // quem apagou o texto letra por letra quer de volta o texto inteiro
        val (volta, lembretes) = l.antes?.takeIf { l.titulo.texto.isBlank() && it.first.id == o.id } ?: (o to l.lembretes)
        banco.excluir(o.id)
        recarregar()
        oferecerDesfazer("Linha apagada") { it.salvar(volta, lembretes) }
    }

    fun salvarEdicao(e: Edicao) {
        editando = null
        // um lembrete da frase com outra data deixa de ser dela: passa a aparecer ao lado do texto
        val id = Frase.idDoLembrete(e.antes.id)
        val daFrase = e.lembretesAntes.find { it.id == id }
        val lembretes = e.lembretes.map {
            val outro = daFrase != null && it.id == id &&
                (it.dataHora != daFrase.dataHora || it.repeticao != daFrase.repeticao)
            if (outro) it.copy(id = novoId()) else it
        }
        banco.salvar(e.depois, Frase.aplicar(e.antes, e.depois, lembretes, LocalDateTime.now()))
        abrirMes(e.depois.mes)
        recarregar()
    }

    // ---------- desfazer ----------

    private fun oferecerDesfazer(texto: String, acao: (Banco) -> Unit) {
        recado = ComDesfazer(texto, acao)
    }

    fun fecharRecado(r: ComDesfazer, desfazer: Boolean) {
        if (recado === r) recado = null
        if (desfazer) r.desfazer(banco)
    }

    private companion object {
        const val ANO = 2027

        fun limitar(v: TextFieldValue, max: Int) = if (v.text.length <= max) v else v.copy(text = v.text.take(max))
    }
}
