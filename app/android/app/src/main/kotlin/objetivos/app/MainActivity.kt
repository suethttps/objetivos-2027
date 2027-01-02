package objetivos.app

import android.Manifest
import android.content.Intent
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import kotlin.time.Duration.Companion.minutes
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    val caderno: Caderno by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        if (savedInstanceState == null) abrirDoAviso(intent)
        setContent {
            Tema(caderno.mes) {
                PedirAvisos(caderno)
                TelaCaderno(caderno)
            }
        }
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                while (true) {
                    caderno.voltar()
                    delay(5.minutes)
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        abrirDoAviso(intent)
    }

    override fun onStop() {
        // girar a tela não conta como sair
        if (!isChangingConfigurations) {
            caderno.guardarTudo()
            caderno.app.sincronizar()
        }
        super.onStop()
    }

    private fun abrirDoAviso(intent: Intent) {
        val mes = intent.getIntExtra(MES, 0)
        if (mes == 0) return
        caderno.abrirMes(mes)
        caderno.abrirPagina(false)
    }

    companion object {
        const val MES = "mes"
    }
}

/** Pede a permissão só quando há o primeiro lembrete; o Android não pergunta de novo se negada. */
@Composable
private fun PedirAvisos(c: Caderno) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return
    val pedir = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { c.voltar() }
    LaunchedEffect(c.temLembretes) {
        if (c.temLembretes && !c.avisos.ligados) pedir.launch(Manifest.permission.POST_NOTIFICATIONS)
    }
}
