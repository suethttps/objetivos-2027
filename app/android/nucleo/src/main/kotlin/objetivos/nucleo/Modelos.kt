package objetivos.nucleo

import java.security.SecureRandom
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.OffsetDateTime
import java.time.format.DateTimeFormatter
import java.util.UUID
import kotlinx.serialization.KSerializer
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.PrimitiveSerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder

// Nomes e limites seguem contracts/openapi.yaml.

const val MAX_TITULO = 200
const val MAX_DESCRICAO = 5000
const val MAX_TEXTO_DIA = 20_000

/** [texto] é o mesmo no JSON e no banco. */
@Serializable
enum class Status(val texto: String) {
    @SerialName("pendente") PENDENTE("pendente"),
    @SerialName("em_andamento") EM_ANDAMENTO("em_andamento"),
    @SerialName("concluido") CONCLUIDO("concluido"),
}

@Serializable
enum class Repeticao(val texto: String) {
    @SerialName("nenhuma") NENHUMA("nenhuma"),
    @SerialName("diaria") DIARIA("diaria"),
    @SerialName("semanal") SEMANAL("semanal"),
    @SerialName("mensal") MENSAL("mensal"),
}

@Serializable
data class Objetivo(
    @Serializable(ComoUuid::class) val id: UUID,
    val titulo: String,
    val descricao: String = "",
    val mes: Int,
    val status: Status = Status.PENDENTE,
    val ordem: Int = 0,
    val excluido: Boolean = false,
)

/** A hora é local, sem fuso. */
@Serializable
data class Lembrete(
    @Serializable(ComoUuid::class) val id: UUID,
    @SerialName("objetivo_id") @Serializable(ComoUuid::class) val objetivoId: UUID,
    @SerialName("data_hora") @Serializable(ComoDataHora::class) val dataHora: LocalDateTime,
    val repeticao: Repeticao = Repeticao.NENHUMA,
    val ativo: Boolean = true,
    val excluido: Boolean = false,
)

/** O que a pessoa fez em um dia. A data é a identidade; texto vazio quer dizer nada escrito. */
@Serializable
data class Dia(@Serializable(ComoData::class) val data: LocalDate, val texto: String)

@Serializable
data class PedidoSincronizacao(
    val desde: Long,
    val objetivos: List<Objetivo>,
    val lembretes: List<Lembrete>,
    val dias: List<Dia>,
)

@Serializable
data class RespostaSincronizacao(
    val revisao: Long,
    @SerialName("tem_mais") val temMais: Boolean,
    val objetivos: List<Objetivo>,
    val lembretes: List<Lembrete>,
    val dias: List<Dia>,
)

@Serializable
data class NovaSessao(val token: String, @SerialName("conta_criada") val contaCriada: Boolean)

@Serializable
data class Aparelho(
    @Serializable(ComoUuid::class) val id: UUID,
    val nome: String,
    val plataforma: String,
    val atual: Boolean,
    @SerialName("usado_em") @Serializable(ComoInstante::class) val usadoEm: Instant,
)

private val FORMATO = DateTimeFormatter.ofPattern("uuuu-MM-dd'T'HH:mm")

fun LocalDateTime.comoTexto(): String = format(FORMATO)

fun lerDataHora(texto: String): LocalDateTime = LocalDateTime.parse(texto, FORMATO)

abstract class ComoTexto<T>(nome: String, private val ler: (String) -> T, private val escrever: (T) -> String) :
    KSerializer<T> {
    override val descriptor = PrimitiveSerialDescriptor("objetivos.$nome", PrimitiveKind.STRING)

    override fun serialize(encoder: Encoder, value: T) = encoder.encodeString(escrever(value))

    override fun deserialize(decoder: Decoder): T = ler(decoder.decodeString())
}

object ComoUuid : ComoTexto<UUID>("Uuid", UUID::fromString, UUID::toString)

object ComoData : ComoTexto<LocalDate>("Data", LocalDate::parse, LocalDate::toString)

object ComoDataHora : ComoTexto<LocalDateTime>("DataHora", ::lerDataHora, LocalDateTime::comoTexto)

object ComoInstante :
    ComoTexto<Instant>("Instante", { OffsetDateTime.parse(it).toInstant() }, Instant::toString)

private val sorteio = SecureRandom()

/** UUID v7: começa pela hora, então os novos ficam depois dos antigos. */
fun novoId(): UUID {
    val alto = (System.currentTimeMillis() shl 16) or 0x7000L or (sorteio.nextLong() and 0x0FFF)
    return UUID(alto, (sorteio.nextLong() ushr 2) or Long.MIN_VALUE)
}
