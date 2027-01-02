// Os campos guiados por TextFieldValue, obsoletos no Compose 1.13, deixam a regra de cada tecla no Caderno.
@file:Suppress("DEPRECATION")

package objetivos.app

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.PlatformTextStyle
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.ceil
import objetivos.nucleo.Status

private val ALTURA = 40.sp
val MARGEM_OBJETIVOS = 47.dp
val MARGEM_DIARIO = 81.dp

/** A altura de uma linha do papel, em pixels inteiros como o Android mede o texto. */
@Composable
fun alturaDaLinha(): Dp = with(LocalDensity.current) { ceil(ALTURA.toPx()).toDp() }

private fun escrita(tamanho: TextUnit) = TextStyle(
    fontSize = tamanho,
    lineHeight = ALTURA,
    lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
    platformStyle = PlatformTextStyle(includeFontPadding = false),
)

private val TITULO = escrita(17.sp)
private val DETALHE = escrita(15.sp)
private val DIARIO = escrita(16.sp)

/** Um texto que se escreve direto na pauta. */
@Composable
private fun NaPauta(
    campo: Campo,
    estilo: TextStyle,
    descricao: String,
    aoEscrever: (TextFieldValue) -> Unit,
    modifier: Modifier = Modifier,
    convite: String = "",
    aoEntrar: () -> Unit = {},
    aoSair: () -> Unit = {},
    aoAvancar: (() -> Unit)? = null,
    enfeite: VisualTransformation = VisualTransformation.None,
    grifo: IntRange? = null,
) {
    var desenhado by remember { mutableStateOf<TextLayoutResult?>(null) }
    val cores = LocalCores.current
    val foco = remember { FocusRequester() }
    val teclado = LocalSoftwareKeyboardController.current
    if (campo.querFoco) {
        LaunchedEffect(campo) {
            withFrameNanos {} // o campo pode ter acabado de entrar na folha
            foco.requestFocus()
            teclado?.show()
            campo.querFoco = false
        }
    }
    DisposableEffect(campo) { onDispose { campo.comFoco = false } }
    val recusas = campo.recusas
    SideEffect { campo.redesenhado(recusas) }
    BasicTextField(
        campo.valor, { campo.receber(it, aoEscrever) },
        modifier.fillMaxWidth().focusRequester(foco)
            .onFocusChanged {
                if (it.isFocused == campo.comFoco) return@onFocusChanged
                campo.comFoco = it.isFocused
                if (it.isFocused) aoEntrar() else aoSair()
            }
            .semantics { contentDescription = descricao },
        textStyle = estilo,
        cursorBrush = SolidColor(cores.tinta),
        visualTransformation = enfeite,
        onTextLayout = { desenhado = it },
        keyboardOptions = KeyboardOptions(
            capitalization = KeyboardCapitalization.Sentences,
            imeAction = if (aoAvancar != null) ImeAction.Next else ImeAction.Default,
        ),
        keyboardActions = KeyboardActions(onNext = { aoAvancar?.invoke() }),
        decorationBox = { texto ->
            Box(Modifier.drawBehind { desenhado?.let { d -> grifo?.let { grifar(d, it, cores.grifo) } } }) {
                if (campo.texto.isEmpty() && convite.isNotEmpty()) {
                    Text(convite, style = estilo, color = cores.suave, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                texto()
            }
        },
    )
}

/** Marca-texto: uma faixa da altura da letra, e não da linha toda do papel. */
private fun DrawScope.grifar(t: TextLayoutResult, trecho: IntRange, cor: Color) {
    // o desenho pode ser de um texto que já mudou
    if (trecho.last >= t.layoutInput.text.length) return
    val altura = t.layoutInput.style.fontSize.toPx() * 1.45f
    for (linha in t.getLineForOffset(trecho.first)..t.getLineForOffset(trecho.last)) {
        val de = maxOf(trecho.first, t.getLineStart(linha))
        val ate = minOf(trecho.last, t.getLineEnd(linha, visibleEnd = true) - 1)
        if (ate < de) continue
        val (x1, x2) = t.getBoundingBox(de).left to t.getBoundingBox(ate).right
        val meio = (t.getLineTop(linha) + t.getLineBottom(linha)) / 2
        val sobra = 2.dp.toPx()
        drawRoundRect(cor, Offset(x1 - sobra, meio - altura / 2), Size(x2 - x1 + 2 * sobra, altura), CornerRadius(3.dp.toPx()))
    }
}

@Composable
fun LinhaObjetivo(c: Caderno, l: Linha, convite: String) {
    val cores = LocalCores.current
    val altura = alturaDaLinha()
    val feito = l.status == Status.CONCLUIDO
    // o risco corre da esquerda para a direita, por cima do texto
    val risco by animateFloatAsState(if (feito) 1f else 0f, tween(if (feito) 320 else 0), label = "risco")
    val grifo = remember(l.titulo.texto, l.objetivo, l.lembretes) { l.grifo() }
    val enfeite = remember(risco, cores) {
        VisualTransformation { t ->
            val s = AnnotatedString.Builder(t)
            val ate = ceil(t.length * risco).toInt()
            if (ate > 0) s.addStyle(SpanStyle(color = cores.suave, textDecoration = TextDecoration.LineThrough), 0, ate)
            TransformedText(s.toAnnotatedString(), OffsetMapping.Identity)
        }
    }
    Row(Modifier.fillMaxWidth()) {
        Marca(c, l, altura)
        Column(Modifier.weight(1f).padding(start = 12.dp)) {
            NaPauta(
                l.titulo, TITULO.copy(color = cores.tinta), "Objetivo", { c.escreveuTitulo(l, it) },
                Modifier.onPreviewKeyEvent { e ->
                    val desceu = e.type == KeyEventType.KeyDown
                    when {
                        e.key == Key.Backspace && l.titulo.texto.isEmpty() && l.detalhes.texto.isEmpty() -> {
                            if (desceu) c.apagarEVoltar(l)
                            true
                        }
                        e.key == Key.Tab && c.podeVirarDetalhe(l) -> {
                            if (desceu) c.virarDetalhe(l)
                            true
                        }
                        e.key == Key.Enter && e.isCtrlPressed -> {
                            if (desceu) c.mudarStatus(l, Status.CONCLUIDO)
                            true
                        }
                        else -> false
                    }
                },
                convite, { c.entrou(l) }, { c.saiu(l) }, { c.abrirDepois(l) }, enfeite, grifo,
            )
            if (l.detalhes.texto.isNotEmpty() || l.detalhes.comFoco || l.detalhes.querFoco) {
                NaPauta(
                    l.detalhes, DETALHE.copy(color = cores.suave), "Detalhes", { c.escreveuDetalhes(l, it) },
                    Modifier.padding(start = 18.dp).onPreviewKeyEvent { e ->
                        val voltar = e.key == Key.Backspace && l.detalhes.texto.isEmpty()
                        if (voltar && e.type == KeyEventType.KeyDown) l.titulo.focar()
                        voltar
                    },
                    aoEntrar = { c.entrou(l) }, aoSair = { c.saiu(l) },
                )
            }
        }
        l.sino()?.let {
            Box(Modifier.height(altura).padding(start = 6.dp), Alignment.Center) {
                Text(
                    Textos.quandoCurto(it), fontSize = 12.sp, color = cores.suave,
                    modifier = Modifier.semantics { contentDescription = "Vou lembrar ${Textos.quando(it)}" },
                )
            }
        }
        if (l.objetivo != null) Menu(c, l, altura)
    }
}

@Composable
private fun Marca(c: Caderno, l: Linha, altura: Dp) {
    val cores = LocalCores.current
    val toque = LocalHapticFeedback.current
    val tem = l.objetivo != null
    val descricao = "${l.titulo.texto}: ${Textos.SITUACOES.getValue(l.status).lowercase()}"
    Canvas(
        Modifier.size(48.dp, altura)
            .toggleable(l.status == Status.CONCLUIDO, remember { MutableInteractionSource() }, null, tem, Role.Checkbox) {
                toque.performHapticFeedback(HapticFeedbackType.Confirm)
                c.mudarStatus(l, Status.CONCLUIDO)
            }
            .semantics { contentDescription = descricao }
            // invisível, e não escondida, para o texto não sair do lugar
            .alpha(if (tem) 1f else 0f),
    ) {
        val (raio, ponta) = 9.dp.toPx() to 1.8.dp.toPx()
        val centro = Offset(size.width / 2 + 1.dp.toPx(), size.height / 2)
        if (l.status == Status.EM_ANDAMENTO) {
            drawArc(cores.mes, 90f, 180f, true, centro - Offset(raio, raio), Size(raio * 2, raio * 2))
        }
        drawCircle(cores.suave, raio, centro, style = Stroke(ponta))
        if (l.status == Status.CONCLUIDO) {
            val visto = Path().apply {
                moveTo(centro.x - raio * 0.5f, centro.y)
                lineTo(centro.x - raio * 0.05f, centro.y + raio * 0.5f)
                lineTo(centro.x + raio * 0.95f, centro.y - raio * 0.85f)
            }
            drawPath(visto, cores.tinta, style = Stroke(2.8.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round))
        }
    }
}

@Composable
private fun Menu(c: Caderno, l: Linha, altura: Dp) {
    val cores = LocalCores.current
    Box {
        Box(
            Modifier.size(44.dp, altura).clickable(onClickLabel = "Mais opções", role = Role.Button) { l.menuAberto = true },
            Alignment.Center,
        ) { Icon(painterResource(R.drawable.mais), "Mais opções de ${l.titulo.texto}", Modifier.size(18.dp), cores.suave) }
        DropdownMenu(l.menuAberto, { l.menuAberto = false }) {
            @Composable
            fun item(nome: String, acao: () -> Unit) = DropdownMenuItem({ Text(nome, fontSize = 15.sp) }, {
                l.menuAberto = false
                acao()
            })
            if (l.status != Status.CONCLUIDO) {
                item(if (l.status == Status.EM_ANDAMENTO) "Ainda não comecei" else "Comecei") { c.mudarStatus(l, Status.EM_ANDAMENTO) }
            }
            item("Lembretes, mês e situação…") { c.editar(l) }
            HorizontalDivider()
            item("Escrever detalhe") { l.escreverDetalhe() }
            if (c.podeVirarDetalhe(l)) item("Virar detalhe do de cima") { c.virarDetalhe(l) }
            item("Subir") { c.mover(l, -1) }
            item("Descer") { c.mover(l, 1) }
            HorizontalDivider()
            item("Apagar") { c.apagar(l) }
        }
    }
}

@Composable
fun LinhaDoDia(c: Caderno, d: LinhaDia, modifier: Modifier) {
    val cores = LocalCores.current
    val altura = alturaDaLinha()
    val hoje = d.data == c.hoje
    Row(modifier.fillMaxWidth()) {
        Row(
            // tocar na data também começa a escrever
            Modifier.width(MARGEM_DIARIO).height(altura).clickable { d.campo.focar() }.padding(horizontal = 8.dp, vertical = 5.dp)
                .background(if (hoje) cores.mes else Color.Transparent, RoundedCornerShape(6.dp)),
            Arrangement.Center, Alignment.CenterVertically,
        ) {
            val cor = if (hoje) Caneta else if (d.data > c.hoje) cores.suave else cores.tinta
            Text("${d.data.dayOfMonth}", Modifier.width(24.dp), cor, fontSize = 16.sp, fontWeight = FontWeight.SemiBold, textAlign = TextAlign.End)
            Text(Textos.semana(d.data).take(3), Modifier.padding(start = 6.dp), if (hoje) Caneta else cores.suave, fontSize = 12.5.sp)
        }
        NaPauta(
            d.campo, DIARIO.copy(color = cores.tinta), Textos.dia(d.data), { c.escreveuDia(d, it) },
            Modifier.weight(1f).padding(start = 12.dp, end = 12.dp),
            convite = if (hoje) "O que você fez hoje?" else "", aoSair = { c.saiuDoDia(d) },
        )
    }
}
