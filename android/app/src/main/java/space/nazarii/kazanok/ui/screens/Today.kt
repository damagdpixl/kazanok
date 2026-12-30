package space.nazarii.kazanok.ui.screens

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import space.nazarii.kazanok.R
import space.nazarii.kazanok.data.LocalStore
import space.nazarii.kazanok.data.Planned
import space.nazarii.kazanok.data.Recipe
import space.nazarii.kazanok.data.Seed
import space.nazarii.kazanok.ui.components.BtnKind
import space.nazarii.kazanok.ui.components.BtnSize
import space.nazarii.kazanok.ui.components.EmptyState
import space.nazarii.kazanok.ui.components.PaperButton
import space.nazarii.kazanok.ui.components.PaperCard
import space.nazarii.kazanok.ui.components.Pill
import space.nazarii.kazanok.ui.components.tabBarRoom
import space.nazarii.kazanok.ui.dayLabel
import space.nazarii.kazanok.ui.money
import space.nazarii.kazanok.ui.portionsLabel
import space.nazarii.kazanok.ui.theme.Paper
import java.time.LocalDate

/** Today: the planned dish(es) for this day, the receipt shortcut and this month's spend. */
@Composable
fun TodayScreen(
    seed: Seed,
    store: LocalStore,
    onOpen: (Recipe) -> Unit,
    onPlan: () -> Unit,
    onReceipts: () -> Unit,
    onStats: () -> Unit,
) {
    val rev = store.rev
    val today = LocalDate.now()
    val bySlug = remember(seed) { seed.recipes.associateBy { it.slug } }
    val rows = remember(rev, bySlug) {
        store.plan()
            .filter { it.date == today.toString() }
            .mapNotNull { row -> bySlug[row.slug]?.let { recipe -> recipe to row } }
    }
    val stats = remember(rev) { store.stats(today.toString().take(7)) }
    val queued = remember(rev) { store.receiptQueue().size }

    LazyColumn(
        contentPadding = PaddingValues(start = 22.dp, end = 22.dp, top = 22.dp, bottom = tabBarRoom()),
        verticalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        item {
            PageHead(
                eyebrow = stringResource(R.string.tab_today),
                title = dayLabel(today),
                sub = stringResource(R.string.today_sub),
            )
        }
        if (rows.isEmpty()) {
            item {
                EmptyState(
                    emoji = "🍳",
                    title = stringResource(R.string.today_empty_title),
                    line = stringResource(R.string.today_empty_line),
                    action = stringResource(R.string.today_add),
                    onAction = onPlan,
                )
            }
        }
        items(rows, key = { it.first.slug }) { (recipe, planned) ->
            TodayRow(recipe, planned) { onOpen(recipe) }
        }
        item {
            ReceiptCard(total = stats?.total, queued = queued, onReceipts = onReceipts, onStats = onStats)
        }
    }
}

@Composable
private fun TodayRow(recipe: Recipe, planned: Planned, onClick: () -> Unit) {
    PaperCard(onClick = onClick) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Cover(
                slug = recipe.slug,
                emoji = recipe.emoji,
                modifier = Modifier
                    .size(56.dp)
                    .clip(RoundedCornerShape(2.dp))
                    .border(Paper.border, Paper.Ink, RoundedCornerShape(2.dp)),
            )
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text(
                    text = recipe.title,
                    style = MaterialTheme.typography.headlineSmall,
                    color = Paper.Ink,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    text = recipeMeta(recipe) + " · " +
                        pluralStringResource(
                            R.plurals.today_portions,
                            if (planned.portions % 1.0 == 0.0) planned.portions.toInt().coerceAtLeast(1) else 2,
                            portionsLabel(planned.portions),
                        ),
                    fontSize = 13.sp,
                    color = Paper.Muted,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Text("›", fontSize = 22.sp, fontWeight = FontWeight.Black, color = Paper.Ink)
        }
    }
}

@Composable
private fun ReceiptCard(total: Double?, queued: Int, onReceipts: () -> Unit, onStats: () -> Unit) {
    PaperCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("🧾", fontSize = 30.sp)
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text(
                    text = stringResource(R.string.today_receipts_title),
                    style = MaterialTheme.typography.headlineSmall,
                    color = Paper.Ink,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    text = stringResource(R.string.today_receipts_line),
                    style = MaterialTheme.typography.bodySmall,
                    color = Paper.Muted,
                )
            }
        }
        if (total != null || queued > 0) {
            Spacer(Modifier.height(12.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (total != null) {
                    Pill(stringResource(R.string.today_month_total, money(total)), accent = true)
                }
                if (queued > 0) Pill(pluralStringResource(R.plurals.receipts_queued_count, queued, queued))
            }
        }
        Spacer(Modifier.height(14.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            PaperButton(
                text = stringResource(R.string.today_scan),
                onClick = onReceipts,
                size = BtnSize.Small,
            )
            PaperButton(
                text = stringResource(R.string.today_stats),
                onClick = onStats,
                kind = BtnKind.Ghost,
                size = BtnSize.Small,
            )
        }
    }
}
