package space.nazarii.kazanok.data

import android.content.Context
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

@Serializable
data class Ingredient(
    val name: String = "",
    val raw: String = "",
    val qty: Double? = null,
    val unit: String = "",
    val optional: Boolean = false,
)

@Serializable
data class Recipe(
    val slug: String,
    val title: String,
    val emoji: String = "🍳",
    val kind: String = "savory",
    @SerialName("time_min") val timeMin: Int = 0,
    @SerialName("time_text") val timeText: String = "",
    val servings: Double = 0.0,
    @SerialName("portions_text") val portionsText: String = "",
    val ingredients: List<Ingredient> = emptyList(),
    val steps: List<String> = emptyList(),
) {
    /** "400 г спагеті" when the server sent a raw line, else a rebuilt one. */
    fun ingredientLine(i: Ingredient): String = i.raw.ifBlank {
        listOfNotNull(i.qty?.let { fmt(it) }, i.unit.ifBlank { null }, i.name).joinToString(" ")
    }

    fun wholeServings(): Int = servings.toInt()

    private fun fmt(d: Double): String =
        if (d == d.toInt().toDouble()) d.toInt().toString() else d.toString()
}

@Serializable
data class Seed(
    val source: String = "",
    val generated: String = "",
    val recipes: List<Recipe> = emptyList(),
)

/** The bundled recipe list; assets/seed.json is built from the live API and shipped read-only. */
object SeedData {
    private val json = Json { ignoreUnknownKeys = true }

    fun load(context: Context): Seed =
        context.assets.open("seed.json").bufferedReader().use { json.decodeFromString(Seed.serializer(), it.readText()) }
}
