package objetivos.nucleo

import kotlinx.serialization.Serializable

/** Um objetivo tirado de um texto colado. */
@Serializable
data class ItemColado(val titulo: String, val descricao: String, val feito: Boolean)

/**
 * Separa uma lista colada em objetivos: um por linha, sem o marcador da frente. Uma linha mais
 * para dentro vira detalhe da de cima.
 */
object Colagem {
    private val LINHA = Regex(
        """^(?<recuo>\s*)(?:[-*+•‣◦▪●–—·]\s+|[0-9]{1,3}[.)]\s+)?""" +
            """(?:\[(?<caixa>[ xX]?)\]\s*|(?<feito>[☑✅✔])\uFE0F?\s*|[☐⬜]\uFE0F?\s*)?(?<texto>.*?)\s*$""",
    )

    private class Linha(val recuo: Int, val texto: String, val feito: Boolean)

    fun ler(texto: String): List<ItemColado> {
        val linhas = texto.replace("\u0000", "").lines().mapNotNull { LINHA.find(it) }.map {
            Linha(
                it.groups["recuo"]!!.value.replace("\t", "    ").length,
                it.groups["texto"]!!.value,
                it.groups["feito"] != null || it.groups["caixa"]?.value?.lowercase() == "x",
            )
        }.filter { it.texto.isNotEmpty() }
        val margem = linhas.minOfOrNull { it.recuo } ?: return emptyList()
        val itens = mutableListOf<ItemColado>()
        for (l in linhas) {
            val dono = itens.lastOrNull()
            if (l.recuo > margem && dono != null && dono.descricao.length + l.texto.length < MAX_DESCRICAO) {
                val descricao = if (dono.descricao.isEmpty()) l.texto else "${dono.descricao}\n${l.texto}"
                itens[itens.lastIndex] = dono.copy(descricao = descricao)
                continue
            }
            if (l.texto.length <= MAX_TITULO) {
                itens += ItemColado(l.texto, "", l.feito)
                continue
            }
            // o que não cabe no título continua no detalhe
            val corte = l.texto.lastIndexOf(' ', MAX_TITULO).takeIf { it > 0 } ?: MAX_TITULO
            itens += ItemColado(l.texto.take(corte), l.texto.drop(corte).trim().take(MAX_DESCRICAO), l.feito)
        }
        return itens
    }
}
