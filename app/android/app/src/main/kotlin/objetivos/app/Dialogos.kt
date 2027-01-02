package objetivos.app

import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimePicker
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import java.io.IOException
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import objetivos.nucleo.Aparelho
import objetivos.nucleo.ErroApi
import objetivos.nucleo.Lembrete
import objetivos.nucleo.MAX_DESCRICAO
import objetivos.nucleo.MAX_TITULO
import objetivos.nucleo.Objetivo
import objetivos.nucleo.Sincronizador
import objetivos.nucleo.novoId

private val DATA = DateTimeFormatter.ofPattern("dd/MM/uuuu")

/** Uma janela de tela cheia, com o título e o botão de fechar em cima. */
@Composable
private fun Janela(titulo: String, fechar: () -> Unit, acao: @Composable () -> Unit = {}, conteudo: @Composable ColumnScope.() -> Unit) {
    Dialog(fechar, DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        Surface(Modifier.fillMaxSize()) {
            Column(Modifier.windowInsetsPadding(WindowInsets.safeDrawing), horizontalAlignment = Alignment.CenterHorizontally) {
                Row(Modifier.fillMaxWidth().height(56.dp).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    IconButton(fechar) { Icon(painterResource(R.drawable.fechar), "Fechar") }
                    Text(titulo, Modifier.weight(1f).padding(start = 4.dp), fontSize = 20.sp, fontWeight = FontWeight.SemiBold)
                    acao()
                }
                Column(
                    Modifier.widthIn(max = 560.dp).fillMaxWidth().weight(1f).verticalScroll(rememberScrollState()).padding(20.dp, 8.dp),
                    Arrangement.spacedBy(12.dp),
                    content = conteudo,
                )
            }
        }
    }
}

@Composable
private fun BotaoForte(texto: String, modifier: Modifier = Modifier, ativo: Boolean = true, acao: () -> Unit) {
    val cores = ButtonDefaults.buttonColors(
        MaterialTheme.colorScheme.primaryContainer, MaterialTheme.colorScheme.onPrimaryContainer,
    )
    Button(acao, modifier, ativo, colors = cores) { Text(texto, fontWeight = FontWeight.SemiBold) }
}

@Composable
private fun Titulo(texto: String) = Text(texto, fontWeight = FontWeight.SemiBold, fontSize = 15.sp)

@Composable
private fun MensagemDeErro(texto: String) {
    if (texto.isNotEmpty()) {
        Text(texto, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, color = MaterialTheme.colorScheme.error)
    }
}

/** Um botão que abre uma lista de opções. */
@Composable
private fun <T> Escolha(nome: String, opcoes: Map<T, String>, atual: T, modifier: Modifier = Modifier, aoEscolher: (T) -> Unit) {
    var aberta by remember { mutableStateOf(false) }
    Box(modifier) {
        OutlinedButton(
            { aberta = true },
            Modifier.fillMaxWidth().semantics { contentDescription = "$nome: ${opcoes[atual]}" },
            shape = RoundedCornerShape(10.dp),
        ) { Text("${opcoes[atual]}  ▾", maxLines = 1) }
        DropdownMenu(aberta, { aberta = false }) {
            for ((valor, texto) in opcoes) {
                DropdownMenuItem({ Text(texto) }, {
                    aberta = false
                    aoEscolher(valor)
                })
            }
        }
    }
}

// ---------- objetivo ----------

@Composable
fun DialogoObjetivo(c: Caderno, antes: Objetivo, lembretesAntes: List<Lembrete>) {
    var titulo by remember { mutableStateOf(antes.titulo) }
    var detalhes by remember { mutableStateOf(antes.descricao) }
    var mes by remember { mutableIntStateOf(antes.mes) }
    var status by remember { mutableStateOf(antes.status) }
    val lembretes = remember { mutableStateListOf<Lembrete>().apply { addAll(lembretesAntes) } }
    var erro by remember { mutableStateOf("") }
    val fechar = { c.editando = null }
    val salvar = {
        if (titulo.isBlank()) {
            erro = "Escreva o objetivo."
        } else {
            val depois = antes.copy(titulo = titulo.trim(), descricao = detalhes.trimEnd(), mes = mes, status = status)
            c.salvarEdicao(Edicao(antes, lembretesAntes, depois, lembretes.toList()))
        }
    }
    Janela("Editar objetivo", fechar, { BotaoForte("Salvar", Modifier.padding(end = 12.dp), acao = salvar) }) {
        MensagemDeErro(erro)
        val frases = KeyboardOptions(KeyboardCapitalization.Sentences)
        OutlinedTextField(
            titulo, { titulo = it.replace('\n', ' ').take(MAX_TITULO) }, Modifier.fillMaxWidth(),
            label = { Text("Objetivo") }, keyboardOptions = frases, isError = erro.isNotEmpty(),
        )
        OutlinedTextField(
            detalhes, { detalhes = it.take(MAX_DESCRICAO) }, Modifier.fillMaxWidth(),
            label = { Text("Detalhes") }, keyboardOptions = frases, minLines = 2, maxLines = 8,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Escolha("Mês", (1..12).associateWith { Folhas[it].nome }, mes, Modifier.weight(1f)) { mes = it }
            Escolha("Situação", Textos.SITUACOES, status, Modifier.weight(1f)) { status = it }
        }
        Titulo("Lembretes")
        AvisosDoSistema(c)
        lembretes.forEachIndexed { i, l -> EdicaoLembrete(l, { lembretes[i] = it }, { lembretes.removeAt(i) }) }
        OutlinedButton({
            // sugere o primeiro dia do mês do objetivo ou, se já passou, amanhã
            val dia = maxOf(LocalDate.of(2027, mes, 1), LocalDate.now().plusDays(1))
            lembretes += Lembrete(novoId(), antes.id, dia.atTime(9, 0))
        }) { Text("Adicionar lembrete") }
    }
}

/** O que falta permitir para o aviso chegar, e na hora. */
@SuppressLint("InlinedApi") // a tela de hora exata só é oferecida onde existe
@Composable
private fun AvisosDoSistema(c: Caderno) {
    val contexto = LocalContext.current
    fun abrir(i: Intent) = contexto.startActivity(i)
    if (!c.avisosLigados) {
        Text("As notificações do app estão desligadas.", color = MaterialTheme.colorScheme.error, fontSize = 14.sp)
        TextButton({ abrir(telaDeNotificacoes(contexto)) }) { Text("Ligar notificações") }
    } else if (!c.avisos.naHoraExata) {
        Text("O Android pode atrasar o aviso alguns minutos.", color = LocalCores.current.suave, fontSize = 14.sp)
        TextButton({
            abrir(Intent(Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM, Uri.fromParts("package", contexto.packageName, null)))
        }) { Text("Avisar na hora exata") }
    }
}

private fun telaDeNotificacoes(contexto: Context) =
    Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, contexto.packageName)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun EdicaoLembrete(l: Lembrete, mudar: (Lembrete) -> Unit, remover: () -> Unit) {
    var escolhendoData by remember { mutableStateOf(false) }
    var escolhendoHora by remember { mutableStateOf(false) }
    Surface(shape = RoundedCornerShape(12.dp), border = BorderStroke(1.dp, LocalCores.current.linha)) {
        Column(Modifier.padding(12.dp, 6.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                TextButton({ escolhendoData = true }) { Text(l.dataHora.format(DATA), fontSize = 16.sp) }
                TextButton({ escolhendoHora = true }) { Text(Textos.hora(l.dataHora), fontSize = 16.sp) }
                Box(Modifier.weight(1f))
                Switch(l.ativo, { mudar(l.copy(ativo = it)) }, Modifier.semantics { contentDescription = "Lembrete ligado" })
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Escolha("Repetição", Textos.REPETICOES, l.repeticao, Modifier.weight(1f)) { mudar(l.copy(repeticao = it)) }
                IconButton(remover) { Icon(painterResource(R.drawable.lixeira), "Remover lembrete") }
            }
        }
    }
    if (escolhendoData) {
        val estado = rememberDatePickerState(l.dataHora.toLocalDate().atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli())
        DatePickerDialog({ escolhendoData = false }, {
            TextButton({
                escolhendoData = false
                estado.selectedDateMillis?.let {
                    val dia = Instant.ofEpochMilli(it).atZone(ZoneOffset.UTC).toLocalDate()
                    mudar(l.copy(dataHora = dia.atTime(l.dataHora.toLocalTime())))
                }
            }) { Text("Escolher") }
        }, dismissButton = { TextButton({ escolhendoData = false }) { Text("Cancelar") } }) { DatePicker(estado) }
    }
    if (escolhendoHora) {
        val estado = rememberTimePickerState(l.dataHora.hour, l.dataHora.minute, is24Hour = true)
        AlertDialog({ escolhendoHora = false }, {
            TextButton({
                escolhendoHora = false
                mudar(l.copy(dataHora = l.dataHora.toLocalDate().atTime(LocalTime.of(estado.hour, estado.minute))))
            }) { Text("Escolher") }
        }, dismissButton = { TextButton({ escolhendoHora = false }) { Text("Cancelar") } }, text = { TimePicker(estado) })
    }
}

// ---------- conta ----------

private enum class Passo { EMAIL, CODIGO, CONTA }

@Composable
fun DialogoConta(c: Caderno) {
    val sinc = c.app.sinc
    val situacao by c.app.situacao.collectAsStateWithLifecycle()
    val escopo = rememberCoroutineScope()
    var passo by rememberSaveable { mutableStateOf(if (sinc.temConta) Passo.CONTA else Passo.EMAIL) }
    var email by rememberSaveable { mutableStateOf("") }
    var codigo by rememberSaveable { mutableStateOf("") }
    var erro by remember { mutableStateOf("") }
    var ocupado by remember { mutableStateOf(false) }
    var aparelhos by remember { mutableStateOf(emptyList<Aparelho>()) }
    var confirmar by remember { mutableStateOf<Confirmacao?>(null) }
    val fechar = { c.naConta = false }

    /** Trava a janela durante a chamada e mostra o erro em palavras. */
    fun <T> tentar(chamada: Sincronizador.() -> T, depois: (T) -> Unit) {
        if (ocupado) return
        ocupado = true
        erro = ""
        escopo.launch {
            val r = runCatching { withContext(Dispatchers.IO) { sinc.chamada() } }
            ocupado = false
            r.onSuccess(depois).onFailure {
                erro = when (it) {
                    is ErroApi -> "${it.message?.trimEnd('.')}."
                    is IOException -> "Sem conexão com o servidor. Tente de novo em instantes."
                    else -> throw it
                }
            }
        }
    }

    val listar = { tentar({ aparelhos() }) { aparelhos = it } }
    LaunchedEffect(passo) { if (passo == Passo.CONTA) listar() }

    Janela("Conta", fechar) {
        when (passo) {
            Passo.EMAIL -> {
                Text("A conta é opcional e serve para ver os mesmos objetivos em todos os seus aparelhos. Não tem senha: você recebe um código por e-mail.")
                val pedir = {
                    val para = email.trim()
                    tentar({ pedirCodigo(para) }) {
                        codigo = ""
                        passo = Passo.CODIGO
                    }
                }
                OutlinedTextField(
                    email, { email = it.take(254) }, Modifier.fillMaxWidth(), label = { Text("E-mail") }, singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email, imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = { if (email.isNotBlank()) pedir() }),
                )
                BotaoForte("Receber código", Modifier.align(Alignment.End), !ocupado && email.isNotBlank(), pedir)
            }
            Passo.CODIGO -> {
                Text("Enviamos um código para ${email.trim()}. Ele vale por 10 minutos.")
                val entrar = { tentar({ entrar(email, codigo) }) { passo = Passo.CONTA } }
                OutlinedTextField(
                    codigo, { codigo = it.filter(Char::isDigit).take(6) }, Modifier.fillMaxWidth(),
                    label = { Text("Código de 6 dígitos") }, singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.NumberPassword, imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = { if (codigo.length == 6) entrar() }),
                )
                Row(Modifier.align(Alignment.End), Arrangement.spacedBy(8.dp)) {
                    TextButton({ passo = Passo.EMAIL }, enabled = !ocupado) { Text("Usar outro e-mail") }
                    BotaoForte("Entrar", ativo = !ocupado && codigo.length == 6, acao = entrar)
                }
            }
            Passo.CONTA -> {
                Text(sinc.email.orEmpty(), fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
                Text(Textos.situacao(situacao), color = LocalCores.current.suave)
                Titulo("Aparelhos conectados")
                for (a in aparelhos) UmAparelho(a, !ocupado) { tentar({ desconectar(a.id) }) { listar() } }
                OutlinedButton({
                    tentar({ sincronizar() }) { if (sinc.temConta) listar() else passo = Passo.EMAIL }
                }, enabled = !ocupado) { Text("Sincronizar agora") }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    TextButton({
                        confirmar = Confirmacao("Sair da conta?", "Os objetivos continuam neste aparelho.", "Sair") {
                            tentar({ sair() }) { fechar() }
                        }
                    }, enabled = !ocupado) { Text("Sair") }
                    TextButton({
                        val aviso = "Apaga a conta e os dados dela no servidor, e não dá para desfazer. Os objetivos continuam nos seus aparelhos."
                        confirmar = Confirmacao("Excluir a conta?", aviso, "Excluir conta") { tentar({ excluirConta() }) { fechar() } }
                    }, enabled = !ocupado, colors = ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.error)) {
                        Text("Excluir conta")
                    }
                }
            }
        }
        MensagemDeErro(erro)
    }
    confirmar?.let { q ->
        AlertDialog({ confirmar = null }, {
            TextButton({
                confirmar = null
                q.acao()
            }) { Text(q.sim, color = MaterialTheme.colorScheme.error) }
        }, dismissButton = { TextButton({ confirmar = null }) { Text("Cancelar") } }, title = { Text(q.titulo) }, text = { Text(q.texto) })
    }
}

private class Confirmacao(val titulo: String, val texto: String, val sim: String, val acao: () -> Unit)

@Composable
private fun UmAparelho(a: Aparelho, ativo: Boolean, desconectar: () -> Unit) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(a.nome)
            val plataforma = when (a.plataforma) {
                "windows" -> "Windows"
                "linux" -> "Linux"
                else -> "Android"
            }
            val usado = a.usadoEm.atZone(ZoneId.systemDefault()).format(DateTimeFormatter.ofPattern("dd/MM 'às' HH:mm"))
            Text(if (a.atual) "Este aparelho" else "$plataforma · usado em $usado", fontSize = 13.sp, color = LocalCores.current.suave)
        }
        if (!a.atual) TextButton(desconectar, enabled = ativo) { Text("Desconectar") }
    }
}
