package objetivos.app

import android.graphics.Typeface
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.text.font.FontFamily

/** As cores do caderno: papel, tinta e a cor da folha aberta, no tema claro e no escuro. */
@Immutable
class Cores(mes: Int, val escuro: Boolean) {
    val mes = Folhas[mes].cor
    val papel = if (escuro) Color(0xFF232225) else Color.White
    val lateral = if (escuro) Color(0xFF1A191C) else Color(0xFFF1EFEA)
    val tinta = if (escuro) Color(0xFFF3F0EA) else Caneta
    val suave = if (escuro) Color(0xFFAAA49A) else Color(0xFF6A645B)
    val linha = if (escuro) Color(0xFF323036) else Color(0xFFE4ECF3)
    val grifo = lerp(papel, this.mes, if (escuro) 0.38f else 0.62f)
}

val LocalCores = staticCompositionLocalOf<Cores> { error("fora do Tema") }

/** A letra manuscrita que vem no Android; sem ela, o sistema usa a letra comum. */
val Mao = FontFamily(Typeface.create("casual", Typeface.BOLD))

@Composable
fun Tema(mes: Int, conteudo: @Composable () -> Unit) {
    val escuro = isSystemInDarkTheme()
    val c = remember(mes, escuro) { Cores(mes, escuro) }
    val base = if (escuro) darkColorScheme() else lightColorScheme()
    val cores = base.copy(
        primary = c.tinta, onPrimary = c.papel,
        primaryContainer = c.mes, onPrimaryContainer = Caneta,
        secondaryContainer = c.mes, onSecondaryContainer = Caneta,
        tertiaryContainer = c.mes, onTertiaryContainer = Caneta,
        background = c.papel, onBackground = c.tinta,
        surface = c.papel, onSurface = c.tinta, onSurfaceVariant = c.suave,
        surfaceContainerLowest = c.papel, surfaceContainerLow = c.papel, surfaceContainer = c.papel,
        surfaceContainerHigh = c.papel, surfaceContainerHighest = c.lateral,
    )
    CompositionLocalProvider(LocalCores provides c) { MaterialTheme(colorScheme = cores, content = conteudo) }
}
