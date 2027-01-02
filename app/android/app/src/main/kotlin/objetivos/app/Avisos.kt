package objetivos.app

import android.Manifest
import android.annotation.SuppressLint
import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import java.time.LocalDateTime
import java.time.ZoneId
import kotlinx.coroutines.launch
import objetivos.nucleo.Agenda
import objetivos.nucleo.Aviso
import objetivos.nucleo.Banco
import objetivos.nucleo.comoTexto
import objetivos.nucleo.lerDataHora

/**
 * Deixa só o próximo aviso agendado. Quando chega a hora, o Android acorda o app, que mostra o
 * que venceu e agenda o seguinte. O ajuste `ultimo_aviso` diz até quando já foi mostrado.
 */
class Avisos(private val contexto: Context, private val banco: Banco) {
    private val alarmes = contexto.getSystemService(AlarmManager::class.java)
    private val notificacoes = contexto.getSystemService(NotificationManager::class.java)

    init {
        val canal = NotificationChannel(CANAL, "Lembretes", NotificationManager.IMPORTANCE_HIGH)
        notificacoes.createNotificationChannel(canal)
    }

    val ligados: Boolean
        get() = NotificationManagerCompat.from(contexto).areNotificationsEnabled() &&
            notificacoes.getNotificationChannel(CANAL)?.importance != NotificationManager.IMPORTANCE_NONE

    val naHoraExata: Boolean
        get() = Build.VERSION.SDK_INT < Build.VERSION_CODES.S || alarmes.canScheduleExactAlarms()

    /** O que já passou não deve avisar atrasado por causa de uma mudança feita agora. */
    @Synchronized
    fun ignorarAtrasados() {
        val ate = LocalDateTime.now().minusMinutes(1)
        // o que já foi mostrado continua marcado, para não aparecer duas vezes
        if (ultimo()?.let { it < ate } != false) marcar(ate)
    }

    private fun ultimo() = banco.ajuste(ULTIMO)?.let(::lerDataHora)

    private fun marcar(ate: LocalDateTime) = banco.ajustar(ULTIMO, ate.comoTexto())

    /** Mostra o que venceu desde o último aviso e agenda o próximo. */
    @Synchronized
    fun conferir() {
        val agora = LocalDateTime.now()
        val ultimo = ultimo()
        val (objetivos, lembretes) = banco.objetivos() to banco.lembretes()
        if (ultimo != null) {
            // depois de muito tempo desligado, o que é velho demais já não ajuda
            val desde = maxOf(ultimo, agora.minusDays(DIAS_ATRASADOS))
            Agenda.proximos(objetivos, lembretes, desde).filter { it.quando <= agora }
                .associateBy { it.objetivoId }.values.forEach { mostrar(it) }
        }
        // o relógio pode ter voltado: a marca nunca fica no futuro
        marcar(agora)
        agendar(Agenda.proximos(objetivos, lembretes, agora).firstOrNull()?.quando)
    }

    // a permissão é conferida em naHoraExata; sem ela, o aviso pode atrasar alguns minutos
    @SuppressLint("MissingPermission")
    private fun agendar(quando: LocalDateTime?) {
        val acao = PendingIntent.getBroadcast(
            contexto, 0, Intent(contexto, HoraDoAviso::class.java),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        if (quando == null) return alarmes.cancel(acao)
        val ms = quando.atZone(ZoneId.systemDefault()).toInstant().toEpochMilli()
        if (naHoraExata) {
            alarmes.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, ms, acao)
        } else {
            alarmes.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, ms, acao)
        }
    }

    private fun mostrar(a: Aviso) {
        val abrir = Intent(contexto, MainActivity::class.java).putExtra(MainActivity.MES, a.mes)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        val n = Notification.Builder(contexto, CANAL)
            .setSmallIcon(R.drawable.icone_aviso)
            .setContentTitle(a.titulo)
            .setContentText("Objetivo de ${Textos.mes(a.mes)}")
            .setCategory(Notification.CATEGORY_REMINDER)
            .setShowWhen(true)
            .setWhen(a.quando.atZone(ZoneId.systemDefault()).toInstant().toEpochMilli())
            .setAutoCancel(true)
            .setContentIntent(
                PendingIntent.getActivity(
                    contexto, a.mes, abrir, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
                ),
            )
            .build()
        val pode = Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
            ContextCompat.checkSelfPermission(contexto, Manifest.permission.POST_NOTIFICATIONS) ==
            PackageManager.PERMISSION_GRANTED
        if (pode) notificacoes.notify(a.objetivoId.toString(), 0, n)
    }

    companion object {
        const val CANAL = "lembretes"
        private const val ULTIMO = "ultimo_aviso"
        private const val DIAS_ATRASADOS = 7L
    }
}

/** Chegou a hora de um aviso. */
class HoraDoAviso : BroadcastReceiver() {
    override fun onReceive(contexto: Context, intent: Intent) = conferir(contexto)
}

/** O aparelho reiniciou, o relógio mudou ou o app foi atualizado. */
class RefazAvisos : BroadcastReceiver() {
    @SuppressLint("UnsafeProtectedBroadcastReceiver") // qualquer motivo leva à mesma conferência
    override fun onReceive(contexto: Context, intent: Intent) = conferir(contexto)
}

private fun BroadcastReceiver.conferir(contexto: Context) {
    val app = contexto.applicationContext as App
    val fim = goAsync()
    app.escopo.launch {
        try {
            app.avisos.conferir()
        } finally {
            fim.finish()
        }
    }
}
