package space.nazarii.kazanok.ui.screens

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import space.nazarii.kazanok.R
import space.nazarii.kazanok.data.Ingredient
import space.nazarii.kazanok.data.Recipe
import space.nazarii.kazanok.ui.components.BtnKind
import space.nazarii.kazanok.ui.components.BtnSize
import space.nazarii.kazanok.ui.components.PaperButton
import space.nazarii.kazanok.ui.components.PaperCard
import space.nazarii.kazanok.ui.components.Pill
import space.nazarii.kazanok.ui.theme.Paper

/** Decoded covers, capped by bytes: 44 photos × ~1.2 MB would otherwise exhaust a small heap. */
private val photoCache = object : LruCache<String, Bitmap>(16 * 1024 * 1024) {
    override fun sizeOf(key: String, value: Bitmap) = value.byteCount
}

@Composable
fun PageHead(eyebrow: String, title: String, sub: String? = null) {
    Column(Modifier.fillMaxWidth()) {
        Text(
            text = eyebrow.uppercase(),
            fontSize = 13.sp,
            fontWeight = FontWeight.ExtraBold,
            letterSpacing = 1.3.sp,
            color = Paper.Muted,
        )
        Spacer(Modifier.height(6.dp))
        Text(
            text = title,
            style = MaterialTheme.typography.displayMedium,
            color = Paper.Ink,
        )
        if (sub != null) {
            Spacer(Modifier.height(8.dp))
            Text(sub, style = MaterialTheme.typography.bodyMedium, color = Paper.Muted)
        }
    }
}

/** Dish photo from assets/dishes/<slug>.webp; the emoji stamp stays when the file is absent. */
@Composable
fun Cover(slug: String, emoji: String, modifier: Modifier = Modifier) {
    val assets = LocalContext.current.assets
    val bitmap by produceState<Bitmap?>(null, slug) {
        value = withContext(Dispatchers.IO) {
            photoCache.get(slug) ?: runCatching {
                assets.open("dishes/$slug.webp").use { BitmapFactory.decodeStream(it) }
            }.getOrNull()?.also { photoCache.put(slug, it) }
        }
    }
    Box(modifier.background(Paper.Sand), contentAlignment = Alignment.Center) {
        val photo = bitmap
        if (photo != null) {
            Image(
                bitmap = photo.asImageBitmap(),
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        } else {
            Text(emoji, fontSize = 38.sp)
        }
    }
}

@Composable
private fun RecipeCard(recipe: Recipe, onClick: () -> Unit) {
    PaperCard(onClick = onClick, padding = 0.dp) {
        Cover(
            slug = recipe.slug,
            emoji = recipe.emoji,
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(4f / 3f)
                .clip(RoundedCornerShape(topStart = Paper.radius, topEnd = Paper.radius)),
        )
        Column(Modifier.padding(12.dp)) {
            Text(
                text = recipe.title,
                fontSize = 15.5.sp,
                lineHeight = 20.sp,
                fontWeight = FontWeight.ExtraBold,
                color = Paper.Ink,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                text = recipeMeta(recipe),
                fontSize = 13.sp,
                color = Paper.Muted,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun recipeMeta(recipe: Recipe): String {
    val time = stringResource(R.string.recipe_time, recipe.timeMin)
    val portions = recipe.wholeServings()
    if (portions <= 0) return time
    return time + " · " + pluralStringResource(R.plurals.recipe_portions, portions, portions)
}

@Composable
fun RecipesScreen(recipes: List<Recipe>, onOpen: (Recipe) -> Unit) {
    LazyVerticalGrid(
        columns = GridCells.Fixed(2),
        contentPadding = PaddingValues(start = 22.dp, end = 22.dp, top = 22.dp, bottom = 22.dp),
        verticalArrangement = Arrangement.spacedBy(18.dp),
        horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        item(span = { GridItemSpan(maxLineSpan) }) {
            PageHead(
                eyebrow = stringResource(R.string.recipes_eyebrow),
                title = stringResource(R.string.recipes_title),
                sub = pluralStringResource(R.plurals.recipes_count, recipes.size, recipes.size),
            )
        }
        items(recipes, key = { it.slug }) { recipe ->
            RecipeCard(recipe) { onOpen(recipe) }
        }
    }
}

@Composable
fun RecipeDetailScreen(recipe: Recipe, onBack: () -> Unit) {
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(22.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            PaperButton(
                text = "←",
                onClick = onBack,
                kind = BtnKind.Ghost,
                size = BtnSize.Icon,
                contentDescription = stringResource(R.string.cd_back),
            )
            Spacer(Modifier.width(12.dp))
            Text(
                text = stringResource(R.string.recipes_eyebrow).uppercase(),
                fontSize = 13.sp,
                fontWeight = FontWeight.ExtraBold,
                letterSpacing = 1.3.sp,
                color = Paper.Muted,
            )
        }
        Spacer(Modifier.height(14.dp))
        Text(recipe.title, style = MaterialTheme.typography.displayMedium, color = Paper.Ink)
        Spacer(Modifier.height(12.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Pill(stringResource(R.string.recipe_time, recipe.timeMin), accent = true)
            val portions = recipe.wholeServings()
            if (portions > 0) {
                Pill(pluralStringResource(R.plurals.recipe_portions, portions, portions))
            }
            Pill(stringResource(if (recipe.kind == "sweet") R.string.kind_sweet else R.string.kind_savory))
        }
        Spacer(Modifier.height(20.dp))
        PaperCard(padding = 0.dp) {
            Cover(
                slug = recipe.slug,
                emoji = recipe.emoji,
                modifier = Modifier
                    .fillMaxWidth()
                    .aspectRatio(16f / 10f),
            )
        }
        Spacer(Modifier.height(22.dp))
        IngredientsCard(recipe)
        Spacer(Modifier.height(22.dp))
        StepsCard(recipe)
        Spacer(Modifier.height(8.dp))
    }
}

@Composable
private fun IngredientsCard(recipe: Recipe) {
    PaperCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = stringResource(R.string.detail_ingredients),
                style = MaterialTheme.typography.headlineSmall,
                color = Paper.Ink,
                modifier = Modifier.weight(1f),
            )
            Pill("${recipe.ingredients.size}")
        }
        Spacer(Modifier.height(12.dp))
        recipe.ingredients.forEachIndexed { index, ingredient ->
            IngredientRow(recipe, ingredient)
            if (index != recipe.ingredients.lastIndex) {
                Box(
                    Modifier
                        .fillMaxWidth()
                        .padding(vertical = 9.dp)
                        .height(1.dp)
                        .background(Paper.Border.copy(alpha = 0.14f)),
                )
            }
        }
    }
}

@Composable
private fun IngredientRow(recipe: Recipe, ingredient: Ingredient) {
    Row(verticalAlignment = Alignment.Top) {
        Box(
            Modifier
                .padding(top = 7.dp)
                .size(8.dp)
                .clip(CircleShape)
                .background(Paper.Sage),
        )
        Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f)) {
            Text(
                text = recipe.ingredientLine(ingredient),
                style = MaterialTheme.typography.bodyMedium,
                color = Paper.Ink,
            )
            if (ingredient.optional) {
                Text(
                    text = stringResource(R.string.detail_optional),
                    fontSize = 12.sp,
                    color = Paper.Dim,
                )
            }
        }
    }
}

@Composable
private fun StepsCard(recipe: Recipe) {
    PaperCard {
        Text(
            text = stringResource(R.string.detail_steps),
            style = MaterialTheme.typography.headlineSmall,
            color = Paper.Ink,
        )
        Spacer(Modifier.height(14.dp))
        recipe.steps.forEachIndexed { index, step ->
            Row(Modifier.fillMaxWidth()) {
                Box(
                    Modifier
                        .size(28.dp)
                        .clip(CircleShape)
                        .background(Paper.Sand)
                        .clip(CircleShape),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = "${index + 1}",
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Black,
                        color = Paper.Ink,
                    )
                }
                Spacer(Modifier.width(12.dp))
                Text(
                    text = step,
                    style = MaterialTheme.typography.bodyMedium,
                    color = Paper.Ink,
                    modifier = Modifier
                        .weight(1f)
                        .padding(top = 2.dp),
                )
            }
            if (index != recipe.steps.lastIndex) Spacer(Modifier.height(14.dp))
        }
    }
}

/** Not a recipe: the tab exists, the feature does not. */
@Composable
fun PlaceholderScreen(emoji: String, title: String) {
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(22.dp),
    ) {
        PageHead(eyebrow = stringResource(R.string.app_name), title = title)
        Spacer(Modifier.height(22.dp))
        PaperCard {
            Text(
                text = emoji,
                fontSize = 44.sp,
                textAlign = TextAlign.Center,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(12.dp))
            Text(
                text = stringResource(R.string.placeholder_body),
                style = MaterialTheme.typography.bodyMedium,
                color = Paper.Muted,
                textAlign = TextAlign.Center,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}
