package space.nazarii.kazanok

import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import space.nazarii.kazanok.data.Seed
import java.io.File

/** Guards the bundled seed: the screens are useless if a field silently disappears. */
class SeedTest {

    private val seed: Seed by lazy {
        Json { ignoreUnknownKeys = true }
            .decodeFromString(Seed.serializer(), File("src/main/assets/seed.json").readText())
    }

    @Test
    fun `bundled seed holds 46 complete recipes`() {
        assertEquals(46, seed.recipes.size)
        assertEquals(46, seed.recipes.map { it.slug }.distinct().size)
        seed.recipes.forEach { recipe ->
            assertTrue("${recipe.slug}: title", recipe.title.isNotBlank())
            assertTrue("${recipe.slug}: emoji", recipe.emoji.isNotBlank())
            assertTrue("${recipe.slug}: ingredients", recipe.ingredients.isNotEmpty())
            assertTrue("${recipe.slug}: steps", recipe.steps.isNotEmpty())
            assertTrue("${recipe.slug}: blank step", recipe.steps.none { it.isBlank() })
            assertTrue("${recipe.slug}: time", recipe.timeMin > 0)
        }
    }

    @Test
    fun `photos cover all but the known gaps and every dish can fall back to its emoji`() {
        val dishes = File("src/main/assets/dishes").list().orEmpty().toSet()
        val missing = seed.recipes.map { it.slug }.filter { "${it}.webp" !in dishes }
        assertEquals(2, missing.size)
        assertEquals(44, dishes.size)
    }
}
