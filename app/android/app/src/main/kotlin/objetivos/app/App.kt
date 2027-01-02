package objetivos.app

import android.app.Application
import android.os.Build
import android.provider.Settings
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import objetivos.nucleo.Banco
import objetivos.nucleo.ClienteApi
import objetivos.nucleo.Sincronizador

/** O que vive enquanto o processo existe, com ou sem a tela aberta. */
open class App : Application() {
    // os testes usam outros dados e outra API
    protected open val dados = "objetivos"
    protected open val api = BuildConfig.API

    val escopo = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    /** Os dados mudaram; pode vir de qualquer linha de execução. */
    val mudancas = MutableSharedFlow<Unit>(replay = 0, extraBufferCapacity = 64)
    val situacao by lazy { MutableStateFlow(sinc.situacao) }
    private var envio: Job? = null

    val banco by lazy { Banco(getDatabasePath("$dados.db").apply { parentFile?.mkdirs() }.path, ::mudou) }
    val avisos by lazy { Avisos(this, banco) }
    val sinc: Sincronizador by lazy {
        Sincronizador(banco, ClienteApi(api), CofreAndroid(this, dados), nomeDoAparelho()) { situacao.value = it }
    }

    override fun onCreate() {
        super.onCreate()
        Folhas.carregar(this)
    }

    private fun mudou(daPessoa: Boolean) {
        mudancas.tryEmit(Unit)
        if (daPessoa) {
            avisos.ignorarAtrasados()
            enviarLogo()
        }
        escopo.launch { avisos.conferir() }
    }

    @Synchronized
    private fun enviarLogo() {
        envio?.cancel()
        envio = escopo.launch {
            delay(2000)
            sincronizar()
        }
    }

    fun sincronizar() {
        escopo.launch { sinc.sincronizar() }
    }

    private fun nomeDoAparelho(): String {
        val nome = Settings.Global.getString(contentResolver, Settings.Global.DEVICE_NAME)
        return (nome?.ifBlank { null } ?: Build.MODEL).take(60)
    }
}
