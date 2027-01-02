package objetivos.app

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.ButtonDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import objetivos.nucleo.Aviso
import objetivos.nucleo.Situacao

/** A partir desta largura cabem as duas páginas. */
private val LARGURA_DUPLA = 840.dp

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun TelaCaderno(c: Caderno) {
    val cores = LocalCores.current
    val escrevendo = WindowInsets.isImeVisible
    val lados = WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal)
    BoxWithConstraints(Modifier.fillMaxSize().background(cores.lateral)) {
        val dupla = maxWidth >= LARGURA_DUPLA
        // com o teclado aberto ou o celular deitado, a folha precisa mais do espaço que a capa
        val baixa = escrevendo || maxHeight < 480.dp
        Column(Modifier.fillMaxSize()) {
            Column(Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal))) {
                Abas(c)
            }
            Capa(c, baixa, Modifier.windowInsetsPadding(lados))
            Column(
                Modifier.weight(1f).fillMaxWidth().background(cores.papel)
                    .windowInsetsPadding(WindowInsets.ime.union(WindowInsets.navigationBars).only(WindowInsetsSides.Bottom))
                    .windowInsetsPadding(lados),
            ) {
                Furos()
                NomesDasPaginas(c, dupla)
                Box(Modifier.weight(1f)) {
                    Paginas(c, dupla, escrevendo)
                    Recado(c)
                }
                if (escrevendo) Dica(c)
            }
        }
    }
    c.editando?.let { (o, lembretes) -> DialogoObjetivo(c, o, lembretes) }
    if (c.naConta) DialogoConta(c)
}

// ---------- meses ----------

/** Os meses são as abas do caderno; a aberta tem a cor da folha. */
@Composable
private fun Abas(c: Caderno) {
    val cores = LocalCores.current
    val rolagem = rememberScrollState()
    val larguraAba = 62.dp
    val passo = with(LocalDensity.current) { larguraAba.roundToPx() }
    LaunchedEffect(c.mes) {
        // espera a primeira medida, e deixa o mês anterior à vista
        snapshotFlow { rolagem.maxValue }.first { it != Int.MAX_VALUE }
        rolagem.animateScrollTo((c.mes - 2) * passo)
    }
    Row(Modifier.height(48.dp), verticalAlignment = Alignment.CenterVertically) {
        Row(Modifier.weight(1f).horizontalScroll(rolagem).padding(start = 8.dp)) {
            for (m in 1..12) {
                val aberta = m == c.mes
                val folha = Folhas[m]
                val (total, feitos) = c.contas[m - 1]
                Column(
                    Modifier.width(larguraAba).fillMaxHeight().padding(top = 6.dp)
                        .clip(RoundedCornerShape(topStart = 9.dp, topEnd = 9.dp))
                        .background(if (aberta) folha.cor else Color.Transparent)
                        .selectable(aberta, role = Role.Tab) { c.abrirMes(m) }
                        .semantics {
                            contentDescription = if (total == 0) "${folha.nome}, folha em branco" else "${folha.nome}, $feitos de $total concluídos"
                        },
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.Center,
                ) {
                    Row(Modifier.clearAndSetSemantics {}, verticalAlignment = Alignment.CenterVertically) {
                        Box(Modifier.size(8.dp).background(if (aberta) Caneta else folha.cor, CircleShape))
                        Spacer(Modifier.width(5.dp))
                        Text(
                            folha.nome.take(3), fontSize = 15.sp, maxLines = 1,
                            color = if (aberta) Caneta else cores.tinta,
                            fontWeight = if (aberta) FontWeight.SemiBold else FontWeight.Normal,
                        )
                    }
                    Riscos(total, feitos, if (aberta) Caneta else cores.tinta)
                }
            }
        }
        BotaoConta(c)
    }
}

/** Um risquinho por objetivo; os concluídos ficam fortes. */
@Composable
private fun Riscos(total: Int, feitos: Int, cor: Color) {
    val quantos = minOf(total, 10)
    val fortes = if (total == 0) 0 else feitos * quantos / total
    Canvas(Modifier.padding(top = 2.dp).size((quantos * 4).dp, 8.dp)) {
        val passo = 4.dp.toPx()
        repeat(quantos) {
            val x = it * passo + passo / 2
            drawLine(
                cor.copy(alpha = if (it < fortes) 1f else 0.3f), Offset(x + 1, 1f), Offset(x - 1, size.height - 1),
                1.5.dp.toPx(), StrokeCap.Round,
            )
        }
    }
}

@Composable
private fun BotaoConta(c: Caderno) {
    val cores = LocalCores.current
    val situacao by c.app.situacao.collectAsStateWithLifecycle()
    val atencao = situacao is Situacao.Erro || situacao == Situacao.SessaoEncerrada
    IconButton({ c.naConta = true }, Modifier.semantics { contentDescription = "Conta. ${Textos.situacao(situacao)}" }) {
        Box {
            Icon(painterResource(R.drawable.conta), null, tint = if (situacao == Situacao.SemConta) cores.suave else cores.tinta)
            if (atencao) Box(Modifier.size(9.dp).align(Alignment.TopEnd).background(Color(0xFFD7263D), CircleShape))
        }
    }
}

// ---------- capa ----------

@Composable
private fun Capa(c: Caderno, baixa: Boolean, modifier: Modifier) {
    val folha = Folhas[c.mes]
    val (total, feitos) = c.contas[c.mes - 1]
    Box(Modifier.fillMaxWidth().background(folha.cor).animateContentSize()) {
        Box(modifier.fillMaxWidth().height(if (baixa) 48.dp else 124.dp)) {
            val altura = if (baixa) 48.dp else 108.dp
            Desenho(
                c.mes,
                Modifier.align(Alignment.BottomEnd).size(altura * (Folhas.LARGURA / Folhas.ALTURA), altura)
                    .alpha(if (baixa) 0.45f else 1f),
            )
            Column(Modifier.align(Alignment.BottomStart).padding(start = 20.dp, bottom = if (baixa) 6.dp else 12.dp)) {
                Text(
                    folha.nome, color = Caneta, fontFamily = Mao, fontWeight = FontWeight.Bold,
                    fontSize = if (baixa) 24.sp else 40.sp, maxLines = 1, modifier = Modifier.semantics { heading() },
                )
                if (!baixa) {
                    val resumo = Textos.resumo(total, feitos, c.diasEscritos)
                    Text(resumo, Modifier.widthIn(max = 200.dp), Caneta, fontSize = 14.sp, lineHeight = 17.sp)
                }
            }
        }
    }
}

@Composable
private fun Furos() {
    val cor = LocalCores.current.lateral
    Canvas(Modifier.fillMaxWidth().height(12.dp)) {
        var x = 9.dp.toPx()
        while (x < size.width) {
            drawCircle(cor, 3.3.dp.toPx(), Offset(x, size.height / 2))
            x += 18.dp.toPx()
        }
    }
}

@Composable
private fun NomesDasPaginas(c: Caderno, dupla: Boolean) {
    Row(Modifier.fillMaxWidth().height(44.dp)) {
        for ((nome, diario) in listOf("Objetivos do mês" to false, "O que eu fiz" to true)) {
            val aberta = dupla || c.noDiario == diario
            Box(
                Modifier.weight(1f).fillMaxHeight()
                    .selectable(aberta, enabled = !dupla, role = Role.Tab) { c.abrirPagina(diario) }
                    .alpha(if (aberta) 1f else 0.5f).padding(start = 20.dp),
                contentAlignment = Alignment.CenterStart,
            ) {
                Text(nome, fontFamily = Mao, fontWeight = FontWeight.Bold, fontSize = 17.sp, color = LocalCores.current.tinta, maxLines = 1)
            }
        }
    }
}

// ---------- páginas ----------

@Composable
private fun Paginas(c: Caderno, dupla: Boolean, escrevendo: Boolean) {
    if (dupla) {
        Row(Modifier.fillMaxSize()) {
            PaginaObjetivos(c, escrevendo, Modifier.weight(1f))
            PaginaDiario(c, Modifier.weight(1f))
        }
        // a dobra do caderno
        Box(Modifier.fillMaxSize(), Alignment.Center) {
            val sombra = Color.Black.copy(alpha = 0.12f)
            Box(
                Modifier.width(22.dp).fillMaxHeight()
                    .background(Brush.horizontalGradient(listOf(Color.Transparent, sombra, Color.Transparent))),
            )
        }
        return
    }
    val paginas = rememberPagerState(if (c.noDiario) 1 else 0) { 2 }
    LaunchedEffect(c.noDiario) { paginas.animateScrollToPage(if (c.noDiario) 1 else 0) }
    LaunchedEffect(paginas) { snapshotFlow { paginas.settledPage }.collect { c.abrirPagina(it == 1) } }
    HorizontalPager(paginas, beyondViewportPageCount = 1) { p ->
        if (p == 0) PaginaObjetivos(c, escrevendo, Modifier.fillMaxSize()) else PaginaDiario(c, Modifier.fillMaxSize())
    }
}

/** As linhas do papel e a margem na cor do mês. */
@Composable
private fun Modifier.pauta(margem: Dp): Modifier {
    val cores = LocalCores.current
    val altura = alturaDaLinha()
    return drawBehind {
        val passo = altura.toPx()
        var y = passo
        while (y <= size.height) {
            drawLine(cores.linha, Offset(0f, y), Offset(size.width, y), 1.dp.toPx())
            y += passo
        }
        val x = margem.toPx()
        drawLine(cores.mes.copy(alpha = if (cores.escuro) 0.7f else 1f), Offset(x, 0f), Offset(x, size.height), 1.5.dp.toPx())
    }
}

@Composable
private fun PaginaObjetivos(c: Caderno, escrevendo: Boolean, modifier: Modifier) {
    BoxWithConstraints(modifier) {
        val rolagem = rememberScrollState()
        LaunchedEffect(c.mes) { rolagem.scrollTo(0) }
        Column(
            Modifier.fillMaxSize().verticalScroll(rolagem).heightIn(min = maxHeight).pauta(MARGEM_OBJETIVOS)
                // tocar no papel vazio começa a escrever
                .pointerInput(c) { detectTapGestures { c.escreverNoFim() } }
                // a sobra embaixo deixa a última linha passar do post-it
                .padding(bottom = if (escrevendo) 8.dp else 130.dp),
        ) {
            c.linhas.forEachIndexed { i, l ->
                key(l.chave) {
                    val convite = when {
                        i < c.linhas.lastIndex -> ""
                        i == 0 -> "O que você quer de ${Textos.mes(c.mes)}?"
                        else -> "Escreva mais um…"
                    }
                    LinhaObjetivo(c, l, convite)
                }
            }
        }
        val proximo = c.proximo
        if (proximo != null && !escrevendo) PostIt(proximo) { c.abrirMes(proximo.mes) }
    }
}

@Composable
private fun BoxScope.PostIt(a: Aviso, abrir: () -> Unit) {
    val forma = RoundedCornerShape(1.dp, 1.dp, 24.dp, 1.dp)
    Column(
        Modifier.align(Alignment.BottomEnd).padding(end = 18.dp, bottom = 18.dp).width(180.dp).rotate(-2.2f)
            .shadow(6.dp, forma).background(Color(0xFFFFE66B), forma)
            .clickable(onClickLabel = "Abrir ${Textos.mes(a.mes)}", onClick = abrir)
            .padding(14.dp, 12.dp, 14.dp, 14.dp),
    ) {
        Text(Textos.quando(a.quando), color = Caneta, fontSize = 13.sp, lineHeight = 16.sp)
        Text(
            a.titulo, color = Caneta, fontSize = 15.sp, lineHeight = 19.sp, fontFamily = Mao, fontWeight = FontWeight.Bold,
            maxLines = 3, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 3.dp),
        )
    }
}

@Composable
private fun PaginaDiario(c: Caderno, modifier: Modifier) {
    BoxWithConstraints(modifier) {
        val rolagem = rememberScrollState()
        var yHoje by remember { mutableFloatStateOf(-1f) }
        val doisDias = with(LocalDensity.current) { alturaDaLinha().toPx() * 2 }
        // deixa o dia de hoje à vista, com os dois anteriores acima dele
        LaunchedEffect(c.mes) {
            val temHoje = c.dias.any { it.data == c.hoje }
            val y = if (temHoje) snapshotFlow { yHoje }.first { it >= 0 } - doisDias else 0f
            rolagem.scrollTo(y.toInt().coerceAtLeast(0))
        }
        Column(Modifier.fillMaxSize().verticalScroll(rolagem).heightIn(min = maxHeight).pauta(MARGEM_DIARIO)) {
            for (d in c.dias) {
                key(d.data) {
                    val onde = if (d.data == c.hoje) Modifier.onGloballyPositioned { yHoje = it.positionInParent().y } else Modifier
                    LinhaDoDia(c, d, onde)
                }
            }
        }
    }
}

// ---------- recados ----------

/** O recado acima do teclado, com o atalho que o teclado do celular não tem. */
@Composable
private fun Dica(c: Caderno) {
    val cores = LocalCores.current
    val linha = c.linhas.find { it.titulo.comFoco || it.detalhes.comFoco }
    val dia = c.dias.find { it.campo.comFoco }
    val (texto, destaque) = linha?.dica(c.avisosLigados) ?: dia?.let { Textos.dia(it.data) to false } ?: return
    Row(
        Modifier.fillMaxWidth().heightIn(min = 44.dp).background(if (destaque) cores.mes else cores.lateral).padding(start = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            texto, Modifier.weight(1f).padding(vertical = 6.dp), fontSize = 13.sp, lineHeight = 17.sp, maxLines = 2,
            color = if (destaque) Caneta else cores.suave, fontWeight = if (destaque) FontWeight.SemiBold else FontWeight.Normal,
        )
        if (linha != null && linha.titulo.comFoco && linha.titulo.texto.isNotBlank()) {
            TextButton(
                { linha.escreverDetalhe() },
                colors = ButtonDefaults.textButtonColors(contentColor = if (destaque) Caneta else cores.tinta),
            ) { Text("+ detalhe") }
        }
    }
}

@Composable
private fun BoxScope.Recado(c: Caderno) {
    val r = c.recado
    LaunchedEffect(r) {
        if (r != null) {
            delay(10_000)
            c.fecharRecado(r, desfazer = false)
        }
    }
    AnimatedVisibility(r != null, Modifier.align(Alignment.BottomCenter).padding(16.dp).widthIn(max = 420.dp)) {
        // enquanto some, continua com o último texto
        val ultimo = remember { r }
        val atual = r ?: ultimo ?: return@AnimatedVisibility
        Surface(shape = RoundedCornerShape(12.dp), color = Color(0xFF3A3738), contentColor = Color.White, shadowElevation = 6.dp) {
            Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(atual.texto, Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite }, fontSize = 14.sp)
                TextButton(
                    { c.fecharRecado(atual, desfazer = true) },
                    colors = ButtonDefaults.textButtonColors(contentColor = LocalCores.current.mes),
                ) { Text("Desfazer", fontWeight = FontWeight.SemiBold) }
            }
        }
    }
}
