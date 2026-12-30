package space.nazarii.kazanok.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.decodeFromString
import space.nazarii.kazanok.R
import space.nazarii.kazanok.data.Api
import space.nazarii.kazanok.data.LocalStore
import space.nazarii.kazanok.data.MonthStats
import space.nazarii.kazanok.data.Session
import space.nazarii.kazanok.data.Slice
import space.nazarii.kazanok.data.StoreJson
import space.nazarii.kazanok.ui.components.BtnKind
import space.nazarii.kazanok.ui.components.BtnSize
import space.nazarii.kazanok.ui.components.PaperButton
import space.nazarii.kazanok.ui.components.PaperCard
import space.nazarii.kazanok.ui.components.tabBarRoom
import space.nazarii.kazanok.ui.money
import space.nazarii.kazanok.ui.monthLabel
import space.nazarii.kazanok.ui.theme.Paper
import java.time.YearMonth

/** Spend for one month: total, per-category bars drawn with plain boxes, biggest store. */
@Composable
fun StatsScreen(store: LocalStore, onBack: () -> Unit) {
    val context = LocalContext.current
    val token = Session.token
    var month by remember { mutableStateOf(YearMonth.now()) }
    var stats by remember { mutableStateOf<MonthStats?>(store.stats(month.toString())) }
    var error by remember { mutableStateOf<String?>(null) }
    var loading by remember { mutableStateOf(false) }

    suspend fun load() {
        val key = month.toString()
        stats = store.stats(key)
        error = null
        val t = token ?: run {
            error = context.getString(R.string.stats_need_auth)
            return
        }
        loading = true
        runCatching { withContext(Dispatchers.IO) { Api.stats(t, key) } }
            .onSuccess { body ->
                val fresh = StoreJson.decodeFromString<MonthStats>(body)
                store.setStats(key, fresh)
                stats = fresh
            }
            .onFailure { error = it.message }
        loading = false
    }

    LaunchedEffect(month, token) { load() }

    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(start = 22.dp, end = 22.dp, top = 22.dp, bottom = tabBarRoom()),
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
                text = stringResource(R.string.stats_eyebrow).uppercase(),
                fontSize = 13.sp,
                fontWeight = FontWeight.ExtraBold,
                letterSpacing = 1.3.sp,
                color = Paper.Muted,
            )
        }
        Spacer(Modifier.height(14.dp))
        Text(monthLabel(month), style = MaterialTheme.typography.displayMedium, color = Paper.Ink)
        Spacer(Modifier.height(14.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            PaperButton(
                text = "‹",
                onClick = { month = month.minusMonths(1) },
                kind = BtnKind.Ghost,
                size = BtnSize.Icon,
                contentDescription = stringResource(R.string.receipts_prev_month),
            )
            Spacer(Modifier.width(10.dp))
            PaperButton(
                text = "›",
                onClick = { month = month.plusMonths(1) },
                kind = BtnKind.Ghost,
                size = BtnSize.Icon,
                contentDescription = stringResource(R.string.receipts_next_month),
            )
        }

        val current = stats
        Spacer(Modifier.height(18.dp))
        PaperCard {
            Text(
                text = stringResource(R.string.stats_total),
                fontSize = 13.sp,
                fontWeight = FontWeight.ExtraBold,
                letterSpacing = 1.3.sp,
                color = Paper.Muted,
            )
            Spacer(Modifier.height(6.dp))
            Text(
                text = money(current?.total),
                style = MaterialTheme.typography.displayMedium,
                color = Paper.Ink,
            )
            if (loading) {
                Spacer(Modifier.height(6.dp))
                Text(stringResource(R.string.loading), fontSize = 13.sp, color = Paper.Muted)
            }
            val line = error
            if (line != null) {
                Spacer(Modifier.height(8.dp))
                Text(line, fontSize = 13.sp, color = Paper.Danger)
            }
        }

        val categories = current?.byCategory.orEmpty()
        if (categories.isNotEmpty()) {
            Spacer(Modifier.height(18.dp))
            PaperCard {
                Text(
                    text = stringResource(R.string.stats_by_category),
                    style = MaterialTheme.typography.headlineSmall,
                    color = Paper.Ink,
                )
                Spacer(Modifier.height(14.dp))
                val max = categories.maxOf { it.value }.coerceAtLeast(0.01)
                categories.forEach { slice ->
                    SliceRow(slice, (slice.value / max).toFloat())
                    Spacer(Modifier.height(12.dp))
                }
            }
        }

        val stores = current?.byStore.orEmpty()
        if (stores.isNotEmpty()) {
            Spacer(Modifier.height(18.dp))
            PaperCard {
                Text(
                    text = stringResource(R.string.stats_top_store),
                    style = MaterialTheme.typography.headlineSmall,
                    color = Paper.Ink,
                )
                Spacer(Modifier.height(12.dp))
                stores.take(3).forEachIndexed { index, slice ->
                    Row(Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
                        Text(
                            text = "${index + 1}.",
                            fontSize = 15.sp,
                            fontWeight = FontWeight.Black,
                            color = Paper.Muted,
                            modifier = Modifier.width(24.dp),
                        )
                        Text(
                            text = slice.name,
                            fontSize = 15.sp,
                            fontWeight = FontWeight.ExtraBold,
                            color = Paper.Ink,
                            modifier = Modifier.weight(1f),
                        )
                        Text(
                            text = money(slice.value),
                            fontSize = 15.sp,
                            fontWeight = FontWeight.Black,
                            color = Paper.Ink,
                        )
                    }
                }
            }
        }
        if (categories.isEmpty() && stores.isEmpty() && !loading && error == null) {
            Spacer(Modifier.height(18.dp))
            Text(
                text = stringResource(R.string.stats_empty),
                style = MaterialTheme.typography.bodyMedium,
                color = Paper.Muted,
            )
        }
        Spacer(Modifier.height(10.dp))
    }
}

/** One category: name, amount and a bar whose width is its share of the biggest category. */
@Composable
private fun SliceRow(slice: Slice, fraction: Float) {
    Column {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = slice.name,
                fontSize = 15.sp,
                fontWeight = FontWeight.ExtraBold,
                color = Paper.Ink,
                modifier = Modifier.weight(1f),
            )
            Text(
                text = money(slice.value),
                fontSize = 15.sp,
                fontWeight = FontWeight.Black,
                color = Paper.Ink,
            )
        }
        Spacer(Modifier.height(6.dp))
        Box(
            Modifier
                .fillMaxWidth()
                .height(12.dp)
                .background(Paper.Sand),
        ) {
            Box(
                Modifier
                    .fillMaxWidth(fraction.coerceIn(0.03f, 1f))
                    .fillMaxHeight()
                    .background(Paper.TerraInk),
            )
        }
    }
}
