package space.nazarii.kazanok.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.AnimationSpec
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.annotation.StringRes
import space.nazarii.kazanok.R
import space.nazarii.kazanok.data.LocalStore
import space.nazarii.kazanok.data.Seed
import space.nazarii.kazanok.data.Session
import space.nazarii.kazanok.data.Sync
import space.nazarii.kazanok.data.ThemeMode
import space.nazarii.kazanok.ui.screens.CenteredMessage
import space.nazarii.kazanok.ui.screens.MoreScreen
import space.nazarii.kazanok.ui.screens.PlanScreen
import space.nazarii.kazanok.ui.screens.ReceiptsScreen
import space.nazarii.kazanok.ui.screens.RecipeDetailScreen
import space.nazarii.kazanok.ui.screens.RecipesScreen
import space.nazarii.kazanok.ui.screens.ShoppingScreen
import space.nazarii.kazanok.ui.screens.StatsScreen
import space.nazarii.kazanok.ui.screens.TodayScreen
import space.nazarii.kazanok.ui.theme.LocalReduceMotion
import space.nazarii.kazanok.ui.theme.Paper

/** The six tabs; Stats and a recipe open on top of them and come back with Back. */
enum class Tab(@StringRes val label: Int, val emoji: String) {
    Today(R.string.tab_today, "🌤"),
    Recipes(R.string.tab_recipes, "🍲"),
    Plan(R.string.tab_plan, "🗓"),
    Shopping(R.string.tab_shopping, "🧺"),
    Receipts(R.string.tab_receipts, "🧾"),
    More(R.string.tab_more, "⚙️"),
}

@Composable
fun AppRoot(
    seed: Seed?,
    failed: Boolean,
    store: LocalStore,
    themeMode: ThemeMode,
    onThemeMode: (ThemeMode) -> Unit,
) {
    var tabName by rememberSaveable { mutableStateOf(Tab.Today.name) }
    var openSlug by rememberSaveable { mutableStateOf<String?>(null) }
    var statsOpen by rememberSaveable { mutableStateOf(false) }
    val tab = Tab.valueOf(tabName)
    val open = openSlug?.let { slug -> seed?.recipes?.firstOrNull { it.slug == slug } }
    // One drain per cold start: queued edits go up, everything new comes down.
    val token = Session.token
    LaunchedEffect(token) { if (token != null) Sync.drain(store, token) }
    BackHandler(enabled = open != null || statsOpen) {
        if (open != null) openSlug = null else statsOpen = false
    }

    Column(Modifier.fillMaxSize()) {
        Box(Modifier.weight(1f).fillMaxWidth()) {
            when {
                failed -> CenteredMessage(stringResource(R.string.seed_error))
                seed == null -> CenteredMessage(stringResource(R.string.loading))
                open != null -> RecipeDetailScreen(open) { openSlug = null }
                statsOpen -> StatsScreen(store) { statsOpen = false }
                tab == Tab.Today -> TodayScreen(
                    seed = seed,
                    store = store,
                    onOpen = { openSlug = it.slug },
                    onPlan = { tabName = Tab.Plan.name },
                    onReceipts = { tabName = Tab.Receipts.name },
                    onStats = { statsOpen = true },
                )
                tab == Tab.Recipes -> RecipesScreen(seed.recipes) { openSlug = it.slug }
                tab == Tab.Plan -> PlanScreen(seed, store) { openSlug = it.slug }
                tab == Tab.Shopping -> ShoppingScreen(store)
                tab == Tab.Receipts -> ReceiptsScreen(store)
                else -> MoreScreen(store, themeMode, onThemeMode)
            }
        }
        TabBar(tab) { picked ->
            tabName = picked.name
            openSlug = null
            statsOpen = false
        }
    }
}

@Composable
private fun TabBar(selected: Tab, onSelect: (Tab) -> Unit) {
    Column(Modifier.fillMaxWidth().background(Paper.Cream)) {
        Box(Modifier.fillMaxWidth().height(2.dp).background(Paper.Ink))
        Row(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = 7.dp, vertical = 9.dp),
            horizontalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            Tab.entries.forEach { tab ->
                TabButton(tab, tab == selected, Modifier.weight(1f)) { onSelect(tab) }
            }
        }
    }
}

@Composable
private fun TabButton(tab: Tab, active: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val spec: AnimationSpec<Dp> = if (LocalReduceMotion.current) snap() else tween(120)
    val lift by animateDpAsState(if (active) (-3).dp else 0.dp, spec, label = "tabLift")
    val shape = RoundedCornerShape(Paper.radius)
    val interaction = remember { MutableInteractionSource() }
    val fill = when {
        !active -> Paper.Paper
        Paper.isDark -> Paper.Sage
        else -> Paper.SageDark
    }
    val label = when {
        !active -> Paper.Ink
        Paper.isDark -> Paper.OnAccent
        else -> Paper.Paper
    }
    Box(modifier.padding(end = 3.dp, bottom = 3.dp)) {
        Box(
            Modifier
                .matchParentSize()
                .graphicsLayer {
                    translationX = 3.dp.toPx()
                    translationY = 3.dp.toPx()
                }
                .background(Paper.Shadow, shape),
        )
        Box(
            Modifier
                .fillMaxWidth()
                .height(52.dp)
                .graphicsLayer { translationY = lift.toPx() }
                .clip(shape)
                .background(fill)
                .border(Paper.border, Paper.Ink, shape)
                .selectable(
                    selected = active,
                    interactionSource = interaction,
                    indication = null,
                    role = Role.Tab,
                    onClick = onClick,
                ),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = stringResource(tab.label),
                color = label,
                fontSize = 12.sp,
                fontWeight = FontWeight.ExtraBold,
                maxLines = 1,
                softWrap = false,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}
