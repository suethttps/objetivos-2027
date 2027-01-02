package objetivos.app

import android.app.Application
import android.content.Context
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.runner.AndroidJUnitRunner

/** O app com dados só dos testes: os da pessoa ficam como estão. */
class AppDeTeste : App() {
    override val dados = "teste"
    override val api get() = InstrumentationRegistry.getArguments().getString("api") ?: "http://localhost:1"

    override fun onCreate() {
        deleteDatabase("$dados.db")
        noBackupFilesDir.resolve("$dados.sessao").delete()
        super.onCreate()
    }
}

class Executor : AndroidJUnitRunner() {
    override fun newApplication(carregador: ClassLoader, nome: String, contexto: Context): Application =
        super.newApplication(carregador, AppDeTeste::class.java.name, contexto)
}
