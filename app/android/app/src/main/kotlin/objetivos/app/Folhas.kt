package objetivos.app

import android.content.Context
import android.graphics.Matrix
import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.asAndroidPath
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.vector.PathParser
import org.json.JSONArray
import org.json.JSONObject

val Caneta = Color(0xFF211E1A)

class Traco(val caminho: Path, val cheio: Boolean)

/** A cor e o desenho da folha de um mês, feitos a caneta numa área de 260 por 148. */
class Folha(val nome: String, val cor: Color, val tracos: List<Traco>)

/** As doze folhas de contracts/folhas.json, comuns aos apps. */
object Folhas {
    const val LARGURA = 260f
    const val ALTURA = 148f
    private lateinit var folhas: List<Folha>

    fun carregar(contexto: Context) {
        val texto = contexto.assets.open("folhas.json").use { it.readBytes().decodeToString() }
        folhas = JSONArray(texto).objetos().map { f ->
            Folha(
                f.getString("nome"),
                Color(android.graphics.Color.parseColor(f.getString("cor"))),
                f.getJSONArray("tracos").objetos().map { traco(it) },
            )
        }
    }

    operator fun get(mes: Int) = folhas[mes - 1]

    private fun traco(t: JSONObject): Traco {
        val caminho = PathParser().parsePathString(t.getString("d")).toPath()
        val giro = t.getJSONArray("giro")
        val m = Matrix().apply {
            setRotate(giro.getDouble(0).toFloat(), giro.getDouble(1).toFloat(), giro.getDouble(2).toFloat())
        }
        caminho.asAndroidPath().transform(m)
        return Traco(caminho, t.getBoolean("cheio"))
    }

    private fun JSONArray.objetos() = List(length()) { getJSONObject(it) }
}

@Composable
fun Desenho(mes: Int, modifier: Modifier = Modifier) {
    val ponta = Stroke(3f, cap = StrokeCap.Round, join = StrokeJoin.Round)
    Canvas(modifier) {
        val escala = size.height / Folhas.ALTURA
        scale(escala, escala, pivot = androidx.compose.ui.geometry.Offset.Zero) {
            for (t in Folhas[mes].tracos) {
                if (t.cheio) drawPath(t.caminho, Color(0x88FFFFFF))
                drawPath(t.caminho, Caneta, style = ponta)
            }
        }
    }
}
