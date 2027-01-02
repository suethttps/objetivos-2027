package objetivos.nucleo

import androidx.sqlite.SQLiteConnection
import androidx.sqlite.SQLiteStatement
import androidx.sqlite.driver.bundled.BundledSQLiteDriver
import androidx.sqlite.execSQL
import java.time.LocalDate
import java.util.UUID

/** Itens a enviar e a versão local de cada um no momento em que foram lidos. */
class Envio(
    val pedido: PedidoSincronizacao,
    internal val versoes: Map<UUID, Long>,
    internal val versoesDias: Map<LocalDate, Long>,
)

/**
 * Dados deste aparelho, em SQLite. Cada mudança local ganha uma versão em `pendente`; zero quer
 * dizer que a API já tem o item. Se a pessoa edita durante um envio, a versão muda e o item
 * continua pendente.
 *
 * [aoMudar] recebe verdadeiro se foi a pessoa que mudou, falso se veio da API.
 */
class Banco(arquivo: String, private val aoMudar: (daPessoa: Boolean) -> Unit = {}) : AutoCloseable {
    private val conexao = BundledSQLiteDriver().open(arquivo)
    private val trava = Any()

    init {
        usar {
            TABELAS.forEach { sql -> execSQL(sql) }
        }
    }

    override fun close() = synchronized(trava) { conexao.close() }

    // ---------- leitura ----------

    fun objetivos(): List<Objetivo> = usar { lerObjetivos("where not excluido order by mes, ordem, id") }

    /** Lembretes que valem, de objetivos que existem. */
    fun lembretes(): List<Lembrete> = usar {
        lerLembretes(
            "where not excluido and objetivo_id in (select id from objetivos where not excluido) order by data_hora, id",
        )
    }

    /** Os dias com algo escrito, em ordem. */
    fun dias(): List<Dia> = usar { lerDias("where texto <> '' order by data") }

    fun ajuste(chave: String): String? = usar { lerAjuste(chave) }

    fun ajustar(chave: String, valor: String) = usar { gravarAjuste(chave, valor) }

    // ---------- mudanças da pessoa ----------

    fun escrever(d: Dia) {
        usar { gravar(d) }
        aoMudar(true)
    }

    /**
     * Grava o objetivo e a lista completa dos lembretes dele. Os que saíram da lista são excluídos.
     * Um objetivo novo fica logo depois de [depoisDe] ou, sem ele, no fim do mês.
     */
    fun salvar(objetivo: Objetivo, lembretes: List<Lembrete>, depoisDe: UUID? = null): Objetivo {
        val salvo = usar {
            var o = objetivo
            val antes = lerObjetivos("where id = ?", o.id).firstOrNull()
            // novo no mês: vai para o fim da lista
            if (antes == null || antes.mes != o.mes) {
                val fim = numero("select coalesce(max(ordem) + 1, 0) from objetivos where mes = ? and not excluido", o.mes)
                o = o.copy(ordem = fim!!.toInt())
            }
            gravar(o)
            if (antes == null && depoisDe != null) {
                val mes = lerObjetivos("where mes = ? and not excluido and id <> ? order by ordem, id", o.mes, o.id).toMutableList()
                val lugar = mes.indexOfFirst { it.id == depoisDe } + 1
                if (lugar > 0) {
                    mes.add(lugar, o)
                    mes.forEachIndexed { i, x -> gravar(x.copy(ordem = i)) }
                    o = o.copy(ordem = lugar)
                }
            }
            lembretes.forEach { gravar(it.copy(objetivoId = o.id)) }
            val ficam = lembretes.map { it.id }.toSet()
            lerLembretes("where objetivo_id = ? and not excluido", o.id).filter { it.id !in ficam }
                .forEach { gravar(it.copy(excluido = true)) }
            o
        }
        aoMudar(true)
        return salvo
    }

    fun mudarStatus(o: Objetivo, status: Status) {
        usar { gravar(o.copy(status = status)) }
        aoMudar(true)
    }

    fun excluir(vararg ids: UUID) {
        usar {
            for (id in ids) {
                lerObjetivos("where id = ?", id).forEach { gravar(it.copy(excluido = true)) }
                lerLembretes("where objetivo_id = ? and not excluido", id).forEach { gravar(it.copy(excluido = true)) }
            }
        }
        aoMudar(true)
    }

    /** Troca o objetivo de lugar com o vizinho: -1 sobe, 1 desce. */
    fun mover(o: Objetivo, passo: Int) {
        usar {
            val mes = lerObjetivos("where mes = ? and not excluido order by ordem, id", o.mes).toMutableList()
            val de = mes.indexOfFirst { it.id == o.id }
            val para = de + passo
            if (de >= 0 && para in mes.indices) {
                mes.add(para, mes.removeAt(de))
                mes.forEachIndexed { i, x -> gravar(x.copy(ordem = i)) }
            }
        }
        aoMudar(true)
    }

    // ---------- sincronização ----------

    val temPendentes: Boolean
        get() = usar {
            listOf("objetivos", "lembretes", "dias").any { numero("select 1 from $it where pendente > 0 limit 1") != null }
        }

    fun lerPendentes(max: Int = 500): Envio = usar {
        fun ids(tabela: String) =
            consultar("select id, pendente from $tabela where pendente > 0 order by pendente limit $max") {
                UUID.fromString(getText(0)) to getLong(1)
            }
        val deObjetivos = ids("objetivos")
        // um lembrete só pode ir depois do objetivo dele: com muitos objetivos, espera a próxima volta
        val deLembretes = if (deObjetivos.size == max) emptyList() else ids("lembretes")
        val deDias =
            consultar("select data, pendente from dias where pendente > 0 and not somar order by pendente limit $max") {
                LocalDate.parse(getText(0)) to getLong(1)
            }
        val pedido = PedidoSincronizacao(
            desde = revisao(),
            objetivos = deObjetivos.map { lerObjetivos("where id = ?", it.first).single() },
            lembretes = deLembretes.map { lerLembretes("where id = ?", it.first).single() },
            dias = deDias.map { lerDias("where data = ?", it.first).single() },
        )
        Envio(pedido, (deObjetivos + deLembretes).toMap(), deDias.toMap())
    }

    fun aplicar(r: RespostaSincronizacao, enviado: Envio) {
        usar {
            for (tabela in listOf("objetivos", "lembretes")) {
                for ((id, versao) in enviado.versoes) {
                    executar("update $tabela set pendente = 0 where id = ? and pendente = ?", id, versao)
                }
            }
            for ((data, versao) in enviado.versoesDias) {
                executar("update dias set pendente = 0 where data = ? and pendente = ?", data, versao)
            }
            // o que a pessoa mudou enquanto isso ainda vai ser enviado, então não é substituído
            fun livre(tabela: String, id: UUID) = numero("select 1 from $tabela where id = ? and pendente > 0", id) == null
            r.objetivos.filter { livre("objetivos", it.id) }.forEach { gravar(it, 0) }
            r.lembretes.filter { livre("lembretes", it.id) }.forEach { gravar(it, 0) }
            r.dias.forEach { receber(it) }
            // recebeu tudo: o que não tinha par na conta já pode ir
            if (!r.temMais) executar("update dias set somar = 0 where somar")
            gravarAjuste("revisao", r.revisao.toString())
        }
        if (r.objetivos.isNotEmpty() || r.lembretes.isNotEmpty() || r.dias.isNotEmpty()) aoMudar(false)
    }

    /**
     * Liga os dados a uma conta. De volta à mesma conta, continua de onde parou; em outra, os
     * objetivos e o diário deste aparelho são somados aos dela.
     */
    fun entrarNaConta(email: String, contaCriada: Boolean) = usar {
        val mesma = !contaCriada && lerAjuste("email") == email
        gravarAjuste("email", email)
        if (!mesma) recomecar()
    }

    /** A API não conhece a revisão daqui: reenvia tudo e recebe tudo. */
    fun recomecarDoZero() = usar { recomecar() }

    private fun SQLiteConnection.recomecar() {
        executar("delete from lembretes where excluido")
        executar("delete from objetivos where excluido")
        executar("delete from lembretes where objetivo_id not in (select id from objetivos)")
        gravarAjuste("revisao", "0")
        executar("update objetivos set pendente = ?", proximaVersao())
        executar("update lembretes set pendente = ?", proximaVersao())
        executar("delete from dias where texto = ''")
        executar("update dias set somar = 1, pendente = ?", proximaVersao())
    }

    // ---------- SQL ----------

    private fun SQLiteConnection.revisao() = lerAjuste("revisao")?.toLong() ?: 0

    private fun SQLiteConnection.proximaVersao(): Long {
        val v = (lerAjuste("versao")?.toLong() ?: 0) + 1
        gravarAjuste("versao", v.toString())
        return v
    }

    private fun SQLiteConnection.lerAjuste(chave: String) =
        consultar("select valor from ajustes where chave = ?", chave) { getText(0) }.firstOrNull()

    private fun SQLiteConnection.gravarAjuste(chave: String, valor: String) =
        executar("insert or replace into ajustes values (?, ?)", chave, valor)

    /** Sem [pendente], é mudança da pessoa; um item que ficou igual não é reenviado. */
    private fun SQLiteConnection.gravar(o: Objetivo, pendente: Long? = null) {
        if (pendente == null && lerObjetivos("where id = ?", o.id).firstOrNull() == o) return
        executar(
            "insert or replace into objetivos values (?, ?, ?, ?, ?, ?, ?, ?)",
            o.id, o.titulo, o.descricao, o.mes, o.status.texto, o.ordem, o.excluido, pendente ?: proximaVersao(),
        )
    }

    private fun SQLiteConnection.gravar(l: Lembrete, pendente: Long? = null) {
        if (pendente == null && lerLembretes("where id = ?", l.id).firstOrNull() == l) return
        executar(
            "insert or replace into lembretes values (?, ?, ?, ?, ?, ?, ?)",
            l.id, l.objetivoId, l.dataHora.comoTexto(), l.repeticao.texto, l.ativo, l.excluido, pendente ?: proximaVersao(),
        )
    }

    private fun SQLiteConnection.gravar(d: Dia) {
        if (lerDias("where data = ?", d.data).firstOrNull()?.texto.orEmpty() == d.texto) return
        executar(
            "insert into dias values (?, ?, 0, ?) " +
                "on conflict do update set texto = excluded.texto, pendente = excluded.pendente",
            d.data, d.texto, proximaVersao(),
        )
    }

    private fun SQLiteConnection.receber(d: Dia) {
        if (numero("select 1 from dias where data = ? and somar", d.data) != null) {
            val junto = somar(d.texto, lerDias("where data = ?", d.data).single().texto)
            val versao = if (junto == d.texto) 0 else proximaVersao()
            executar("update dias set texto = ?, somar = 0, pendente = ? where data = ?", junto, versao, d.data)
        } else if (numero("select 1 from dias where data = ? and pendente > 0", d.data) == null) {
            executar("insert or replace into dias values (?, ?, 0, 0)", d.data, d.texto)
        }
    }

    /** O texto da conta e, abaixo, as linhas daqui que ele ainda não tem. */
    private fun somar(daConta: String, daqui: String): String {
        val linhas = if (daConta.isEmpty()) emptyList() else daConta.split("\n")
        return (linhas + daqui.split("\n").filter { it !in linhas }).joinToString("\n").take(MAX_TEXTO_DIA)
    }

    private fun SQLiteConnection.lerDias(filtro: String, vararg valores: Any) =
        consultar("select data, texto from dias $filtro", *valores) { Dia(LocalDate.parse(getText(0)), getText(1)) }

    private fun SQLiteConnection.lerObjetivos(filtro: String, vararg valores: Any) =
        consultar("select id, titulo, descricao, mes, status, ordem, excluido from objetivos $filtro", *valores) {
            val status = getText(4)
            Objetivo(
                UUID.fromString(getText(0)), getText(1), getText(2), getInt(3),
                Status.entries.first { it.texto == status }, getInt(5), getBoolean(6),
            )
        }

    private fun SQLiteConnection.lerLembretes(filtro: String, vararg valores: Any) =
        consultar("select id, objetivo_id, data_hora, repeticao, ativo, excluido from lembretes $filtro", *valores) {
            val repeticao = getText(3)
            Lembrete(
                UUID.fromString(getText(0)), UUID.fromString(getText(1)), lerDataHora(getText(2)),
                Repeticao.entries.first { it.texto == repeticao }, getBoolean(4), getBoolean(5),
            )
        }

    private fun SQLiteConnection.numero(sql: String, vararg valores: Any) =
        consultar(sql, *valores) { getLong(0) }.firstOrNull()

    private fun SQLiteConnection.executar(sql: String, vararg valores: Any) {
        consultar(sql, *valores) {}
    }

    private fun <T> SQLiteConnection.consultar(sql: String, vararg valores: Any, ler: SQLiteStatement.() -> T): List<T> =
        prepare(sql).use { s ->
            valores.forEachIndexed { i, v ->
                when (v) {
                    is Long -> s.bindLong(i + 1, v)
                    is Int -> s.bindInt(i + 1, v)
                    is Boolean -> s.bindBoolean(i + 1, v)
                    else -> s.bindText(i + 1, v.toString())
                }
            }
            buildList { while (s.step()) add(s.ler()) }
        }

    /** Faz tudo em uma transação: ou grava tudo, ou nada. */
    private fun <T> usar(acao: SQLiteConnection.() -> T): T = synchronized(trava) {
        conexao.execSQL("begin immediate")
        try {
            conexao.acao().also { conexao.execSQL("commit") }
        } catch (e: Throwable) {
            conexao.execSQL("rollback")
            throw e
        }
    }

    private companion object {
        val TABELAS = listOf(
            """create table if not exists objetivos (
                id text primary key, titulo text not null, descricao text not null, mes int not null,
                status text not null, ordem int not null, excluido int not null, pendente int not null)""",
            """create table if not exists lembretes (
                id text primary key, objetivo_id text not null, data_hora text not null,
                repeticao text not null, ativo int not null, excluido int not null, pendente int not null)""",
            "create index if not exists lembretes_objetivo on lembretes (objetivo_id)",
            // somar: escrito antes de entrar na conta, espera o texto dela para juntar os dois
            "create table if not exists dias (data text primary key, texto text not null, somar int not null, pendente int not null)",
            "create table if not exists ajustes (chave text primary key, valor text not null)",
        )
    }
}
