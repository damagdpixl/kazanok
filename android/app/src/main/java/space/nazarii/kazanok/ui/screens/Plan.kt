package space.nazarii.kazanok.ui.screens

import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import space.nazarii.kazanok.R
import space.nazarii.kazanok.data.LocalStore
import space.nazarii.kazanok.data.Op
import space.nazarii.kazanok.data.Planned
import space.nazarii.kazanok.data.Recipe
import space.nazarii.kazanok.data.Seed
import space.nazarii.kazanok.data.Session
import space.nazarii.kazanok.data.Sync
import space.nazarii.kazanok.data.uuid7
import android.widget.Toast
import space.nazarii.kazanok.ui.components.BtnKind
import space.nazarii.kazanok.ui.components.BtnSize
import space.nazarii.kazanok.ui.components.PaperButton
import space.nazarii.kazanok.ui.components.PaperCard
import space.nazarii.kazanok.ui.components.PaperInput
import space.nazarii.kazanok.ui.components.PaperSheet
import space.nazarii.kazanok.ui.components.tabBarRoom
import space.nazarii.kazanok.ui.shortDate
import space.nazarii.kazanok.ui.theme.Paper
import space.nazarii.kazanok.ui.weekday
import java.time.LocalDate

/**
 * Seven days from today. Writes land in the local store first; with a token the same write is
 * queued and pushed, and without one it waits in the queue instead of pretending to sync.
 */
@Composable
fun PlanScreen(seed: Seed, store: LocalStore, onOpen: (Recipe) -> Unit) {
    val token = Session.token
    val scope = rememberCoroutineScope()
    val rev = store.rev
    val bySlug = remember(seed) { seed.recipes.associateBy { it.slug } }
    val plan = remember(rev) { store.plan().associateBy { it.date } }
    val pending = remember(rev) { store.ops().count { it.entity == "plan" } }
    var pick by remember { mutableStateOf<LocalDate?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    val context = LocalContext.current
    val today = LocalDate.now()

    fun push() {
        val t = token ?: return
        scope.launch {
            error = Sync.drain(store, t) { label ->
                Toast.makeText(context, context.getString(R.string.sync_conflict, label), Toast.LENGTH_LONG).show()
            }
        }
    }

    fun add(date: LocalDate, recipe: Recipe) {
        val key = date.toString()
        val base = store.plan().firstOrNull { it.date == key }?.rev ?: 0L
        // keep the day's other dishes; the new one is appended, never replaces them
        val day = store.plan().firstOrNull { it.date == key }
        val slugs = (day?.slugs ?: emptyList()) + recipe.slug
        store.setPlan(
            store.plan().filterNot { it.date == key } +
                Planned(key, slugs.first(), slugs = slugs, rev = day?.rev ?: 0),
        )
        store.enqueue(
            Op(
                opId = uuid7(),
                entity = "plan",
                key = key,
                baseRev = base,
                payload = buildJsonObject {
                    put("slug", JsonPrimitive(recipe.slug))
                    put("portions", JsonPrimitive(1.0))
                },
                createdAt = System.currentTimeMillis(),
            ),
        )
        push()
    }

    /** 1.2: the portions stepper — kept in the local row and pushed as an op. */
    fun setPortions(date: LocalDate, portions: Double) {
        val key = date.toString()
        val day = store.plan().firstOrNull { it.date == key } ?: return
        store.setPlan(
            store.plan().map { if (it.date == key) it.copy(portions = portions) else it },
        )
        val slug = day.slug
        store.enqueue(
            Op(
                opId = uuid7(),
                entity = "plan",
                key = key,
                baseRev = day.rev,
                payload = buildJsonObject {
                    put("slug", JsonPrimitive(slug))
                    put("portions", JsonPrimitive(portions))
                },
                createdAt = System.currentTimeMillis(),
            ),
        )
        push()
    }

    fun remove(date: LocalDate, slug: String) {
        val key = date.toString()
        val day = store.plan().firstOrNull { it.date == key }
        val slugs = (day?.slugs ?: emptyList()).filterNot { it == slug }
        if (slugs.isEmpty()) {
            store.setPlan(store.plan().filterNot { it.date == key })
        } else {
            store.setPlan(
                store.plan().filterNot { it.date == key } +
                    Planned(key, slugs.first(), slugs = slugs, rev = day?.rev ?: 0),
            )
        }
        store.enqueue(
            Op(
                opId = uuid7(),
                entity = "plan",
                key = key,
                baseRev = day?.rev ?: 0L,
                deleted = true,
                payload = buildJsonObject { put("slug", JsonPrimitive(slug)) },
                createdAt = System.currentTimeMillis(),
            ),
        )
        push()
    }

    LaunchedEffect(token) { if (token != null) push() }

    Box(Modifier.fillMaxSize()) {
        LazyColumn(
            contentPadding = PaddingValues(start = 22.dp, end = 22.dp, top = 22.dp, bottom = tabBarRoom()),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item {
                PageHead(
                    eyebrow = stringResource(R.string.plan_eyebrow),
                    title = stringResource(R.string.plan_title),
                    sub = stringResource(R.string.plan_sub),
                )
            }
            if (pending > 0 || error != null) {
                item {
                    Text(
                        text = error ?: pluralStringResource(R.plurals.sync_queued, pending, pending),
                        fontSize = 13.sp,
                        color = if (error != null) Paper.Danger else Paper.Muted,
                        modifier = Modifier.padding(bottom = 2.dp),
                    )
                }
            }
            items(7) { index ->
                val date = today.plusDays(index.toLong())
                DayCard(
                    date = date,
                    recipes = plan[date.toString()]?.slugs?.mapNotNull { bySlug[it] } ?: emptyList(),
                    portions = plan[date.toString()]?.portions ?: 1.0,
                    onAdd = { pick = date },
                    onOpen = onOpen,
                    onRemove = { remove(date, plan[date.toString()]?.slug ?: return@DayCard) },
                    onPortions = { setPortions(date, it) },
                )
            }
        }
    }

    val picking = pick
    if (picking != null) {
        PaperSheet(title = stringResource(R.string.plan_pick), onClose = { pick = null }) {
            RecipePicker(
                recipes = seed.recipes,
                onPick = { recipe ->
                    add(picking, recipe)
                    pick = null
                },
            )
        }
    }
}

@Composable
private fun DayCard(
    date: LocalDate,
    recipes: List<Recipe>,
    portions: Double,
    onAdd: () -> Unit,
    onOpen: (Recipe) -> Unit,
    onRemove: () -> Unit,
    onPortions: (Double) -> Unit,
) {
    val today = LocalDate.now()
    PaperCard(
        onClick = { if (recipes.isNotEmpty()) onOpen(recipes.first()) else onAdd() },
        padding = 12.dp,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.width(54.dp)) {
                Text(
                    text = weekday(date),
                    fontSize = 12.sp,
                    fontWeight = FontWeight.ExtraBold,
                    letterSpacing = 1.2.sp,
                    color = if (date == today) Paper.TerraInk else Paper.Muted,
                )
                Text(
                    text = shortDate(date),
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Black,
                    color = Paper.Ink,
                )
            }
            if (recipes.isEmpty()) {
                Text(
                    text = "＋ " + stringResource(R.string.plan_add),
                    fontSize = 15.sp,
                    fontWeight = FontWeight.ExtraBold,
                    color = Paper.Muted,
                    modifier = Modifier.weight(1f),
                )
            } else {
                Cover(
                    slug = recipes.first().slug,
                    emoji = recipes.first().emoji,
                    modifier = Modifier
                        .size(44.dp)
                        .clip(RoundedCornerShape(2.dp))
                        .border(Paper.border, Paper.Ink, RoundedCornerShape(2.dp)),
                )
                Spacer(Modifier.width(10.dp))
                Text(
                    // 1.2.2: first dish + "+N" (owner decision)
                    text = recipes.first().title + if (recipes.size > 1) " +${recipes.size - 1}" else "",
                    fontSize = 15.sp,
                    lineHeight = 19.sp,
                    fontWeight = FontWeight.ExtraBold,
                    color = Paper.Ink,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                // 1.2: portions stepper (was in 1.1, lost in the 1.2 rewrite)
                PaperButton(
                    text = "−",
                    onClick = { onPortions((portions - 0.5).coerceAtLeast(0.5)) },
                    kind = BtnKind.Ghost,
                    size = BtnSize.Icon,
                    contentDescription = stringResource(R.string.portions_decrease),
                )
                Text(
                    text = "×" + portions.toInt().toString(),
                    fontSize = 13.sp,
                    color = Paper.Muted,
                )
                PaperButton(
                    text = "+",
                    onClick = { onPortions((portions + 0.5).coerceAtMost(10.0)) },
                    kind = BtnKind.Ghost,
                    size = BtnSize.Icon,
                    contentDescription = stringResource(R.string.portions_increase),
                )
                PaperButton(
                    text = "✕",
                    onClick = onRemove,
                    kind = BtnKind.Ghost,
                    size = BtnSize.Icon,
                    contentDescription = stringResource(R.string.plan_remove),
                )
            }
        }
    }
}

/** The 46 bundled dishes, searchable; picks one and closes. */
@Composable
private fun RecipePicker(recipes: List<Recipe>, onPick: (Recipe) -> Unit) {
    var query by remember { mutableStateOf("") }
    val hits = remember(query, recipes) {
        if (query.isBlank()) recipes else recipes.filter { it.title.contains(query.trim(), ignoreCase = true) }
    }
    Column(Modifier.fillMaxWidth()) {
        PaperInput(
            value = query,
            onValueChange = { query = it },
            label = stringResource(R.string.plan_search),
            modifier = Modifier.padding(horizontal = 22.dp),
        )
        Spacer(Modifier.height(6.dp))
        LazyColumn(
            Modifier.fillMaxWidth().heightIn(max = 440.dp),
            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
        ) {
            items(hits, key = { it.slug }) { recipe ->
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clickable { onPick(recipe) }
                        .padding(horizontal = 10.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Cover(
                        slug = recipe.slug,
                        emoji = recipe.emoji,
                        modifier = Modifier
                            .size(44.dp)
                            .clip(RoundedCornerShape(2.dp))
                            .border(Paper.border, Paper.Ink, RoundedCornerShape(2.dp)),
                    )
                    Spacer(Modifier.width(12.dp))
                    Column(Modifier.weight(1f)) {
                        Text(
                            text = recipe.title,
                            style = MaterialTheme.typography.titleMedium,
                            color = Paper.Ink,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = recipeMeta(recipe),
                            fontSize = 13.sp,
                            color = Paper.Muted,
                            maxLines = 1,
                        )
                    }
                }
            }
        }
    }
}
