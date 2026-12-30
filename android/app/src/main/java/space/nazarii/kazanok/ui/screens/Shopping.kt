package space.nazarii.kazanok.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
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
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import android.widget.Toast
import androidx.compose.ui.platform.LocalContext
import space.nazarii.kazanok.R
import space.nazarii.kazanok.data.Api
import space.nazarii.kazanok.data.LocalStore
import space.nazarii.kazanok.data.Op
import space.nazarii.kazanok.data.ShopRow
import space.nazarii.kazanok.data.Session
import space.nazarii.kazanok.data.StoreJson
import space.nazarii.kazanok.data.Sync
import space.nazarii.kazanok.data.shopRowKey
import space.nazarii.kazanok.data.uuid7
import space.nazarii.kazanok.ui.components.BtnKind
import space.nazarii.kazanok.ui.components.BtnSize
import space.nazarii.kazanok.ui.components.EmptyState
import space.nazarii.kazanok.ui.components.PaperButton
import space.nazarii.kazanok.ui.components.PaperCard
import space.nazarii.kazanok.ui.components.PaperCheck
import space.nazarii.kazanok.ui.components.PaperInput
import space.nazarii.kazanok.ui.components.PaperSheet
import space.nazarii.kazanok.ui.components.tabBarRoom
import space.nazarii.kazanok.ui.qtyLabel
import space.nazarii.kazanok.ui.theme.Paper
import java.time.LocalDate

/**
 * The shopping list: local rows are the truth, edits are queued per row and pushed when a token
 * exists. "Generate from plan" is the one action that must reach the server.
 */
@Composable
fun ShoppingScreen(store: LocalStore) {
    val token = Session.token
    val scope = rememberCoroutineScope()
    val rev = store.rev
    val rows = remember(rev) { store.shopping() }
    val pending = remember(rev) { store.ops().count { it.entity == "shopping" } }
    var name by remember { mutableStateOf("") }
    var qty by remember { mutableStateOf("") }
    var edit by remember { mutableStateOf<ShopRow?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val context = LocalContext.current

    fun push() {
        val t = token ?: return
        scope.launch {
            error = Sync.drain(store, t) { label ->
                Toast.makeText(context, context.getString(R.string.sync_conflict, label), Toast.LENGTH_LONG).show()
            }
        }
    }

    /** One queued op per row: the newest edit wins, the older baseRev is kept. */
    fun enqueue(row: ShopRow, baseRev: Long) {
        store.enqueue(
            Op(
                opId = uuid7(),
                entity = "shopping",
                key = row.cid,
                baseRev = baseRev,
                payload = buildJsonObject {
                    put("name", JsonPrimitive(row.name))
                    row.qty?.let { put("qty", JsonPrimitive(it)) }
                    if (row.unit.isNotBlank()) put("unit", JsonPrimitive(row.unit))
                    put("category", JsonPrimitive(row.category))
                    put("source", JsonPrimitive(row.source))
                    put("done", JsonPrimitive(row.done))
                },
                createdAt = System.currentTimeMillis(),
            ),
        )
    }

    fun add() {
        val title = name.trim()
        if (title.isBlank()) return
        val row = ShopRow(
            name = title,
            qty = qty.replace(',', '.').toDoubleOrNull(),
            cid = uuid7(),
        )
        store.setShopping(store.shopping() + row)
        enqueue(row, 0)
        name = ""
        qty = ""
        push()
    }

    fun update(old: ShopRow, next: ShopRow) {
        val merged = next.copy(
            cid = next.cid.ifBlank { old.cid.ifBlank { uuid7() } },
            rev = old.rev,
        )
        store.setShopping(store.shopping().map { if (it == old) merged else it })
        enqueue(merged, old.rev)
        push()
    }

    LaunchedEffect(token) { if (token != null) push() }

    LazyColumn(
        contentPadding = PaddingValues(start = 22.dp, end = 22.dp, top = 22.dp, bottom = tabBarRoom()),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            PageHead(
                eyebrow = stringResource(R.string.shopping_eyebrow),
                title = stringResource(R.string.shopping_title),
                sub = stringResource(R.string.shopping_sub),
            )
        }
        item {
            PaperCard {
                PaperInput(
                    value = name,
                    onValueChange = { name = it },
                    label = stringResource(R.string.shopping_add_hint),
                )
                Spacer(Modifier.height(10.dp))
                Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    PaperInput(
                        value = qty,
                        onValueChange = { qty = it },
                        label = stringResource(R.string.shopping_qty),
                        keyboard = KeyboardType.Decimal,
                        modifier = Modifier.width(96.dp),
                    )
                    PaperButton(
                        text = stringResource(R.string.shopping_add),
                        onClick = { add() },
                        enabled = name.isNotBlank(),
                    )
                }
            }
        }
        item {
            Column {
                PaperButton(
                    text = stringResource(R.string.shopping_generate),
                    kind = BtnKind.Ghost,
                    size = BtnSize.Small,
                    enabled = token != null && !busy,
                    onClick = {
                        val t = token ?: return@PaperButton
                        busy = true
                        error = null
                        scope.launch {
                            // only upcoming days: the plan also holds past dates, and the user
                            // expects the list for what is actually ahead, not the history
                            val today = LocalDate.now().toString()
                            val dates = store.plan().map { it.date }.filter { it >= today }
                            if (dates.isEmpty()) {
                                // 1.2.2: say so instead of silently generating for arbitrary days
                                error = context.getString(R.string.shopping_no_plan)
                                busy = false
                                return@launch
                            }
                            runCatching { withContext(Dispatchers.IO) { Api.shoppingGenerate(t, dates) } }
                                .onSuccess { body ->
                                    // The server diffs by cid, so queued ops stay valid: never
                                    // clear the queue here, it would drop the user's own edits.
                                    store.setShopping(StoreJson.decodeFromString<List<ShopRow>>(body))
                                }
                                .onFailure { error = it.message }
                            busy = false
                        }
                    },
                )
                if (token == null) {
                    Text(
                        text = stringResource(R.string.shopping_generate_hint),
                        fontSize = 13.sp,
                        color = Paper.Muted,
                        modifier = Modifier.padding(top = 8.dp),
                    )
                }
            }
        }
        if (rows.isEmpty()) {
            item {
                EmptyState(
                    emoji = "🧺",
                    title = stringResource(R.string.shopping_empty_title),
                    line = stringResource(R.string.shopping_empty_line),
                )
            }
        }
        items(rows, key = { shopRowKey(it) }) { row ->
            PaperCard(onClick = { edit = row }, padding = 10.dp) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    PaperCheck(checked = row.done) { done -> update(row, row.copy(done = done)) }
                    Column(Modifier.weight(1f).padding(start = 4.dp)) {
                        Text(
                            text = row.name,
                            fontSize = 16.sp,
                            fontWeight = FontWeight.ExtraBold,
                            color = if (row.done) Paper.Muted else Paper.Ink,
                            textDecoration = if (row.done) TextDecoration.LineThrough else null,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                        if (row.qty != null) {
                            Text(
                                text = qtyLabel(row.qty) + if (row.unit.isBlank() || row.unit == "pcs") "" else " " + row.unit,
                                fontSize = 13.sp,
                                color = Paper.Muted,
                            )
                        }
                    }
                    Text("✎", fontSize = 17.sp, color = Paper.Muted)
                }
            }
        }
        if (error != null || pending > 0) {
            item {
                Text(
                    text = error ?: pluralStringResource(R.plurals.sync_queued, pending, pending),
                    fontSize = 13.sp,
                    color = if (error != null) Paper.Danger else Paper.Muted,
                )
            }
        }
    }

    val editing = edit
    if (editing != null) {
        var draftName by remember(editing) { mutableStateOf(editing.name) }
        var draftQty by remember(editing) { mutableStateOf(editing.qty?.let { qtyLabel(it) } ?: "") }
        PaperSheet(title = stringResource(R.string.shopping_edit), onClose = { edit = null }) {
            Column(Modifier.fillMaxWidth().padding(horizontal = 22.dp)) {
                PaperInput(
                    value = draftName,
                    onValueChange = { draftName = it },
                    label = stringResource(R.string.shopping_add_hint),
                )
                Spacer(Modifier.height(10.dp))
                PaperInput(
                    value = draftQty,
                    onValueChange = { draftQty = it },
                    label = stringResource(R.string.shopping_qty),
                    keyboard = KeyboardType.Decimal,
                )
                Spacer(Modifier.height(16.dp))
                PaperButton(
                    text = stringResource(R.string.shopping_save),
                    enabled = draftName.isNotBlank(),
                    onClick = {
                        update(
                            editing,
                            editing.copy(
                                name = draftName.trim(),
                                qty = draftQty.replace(',', '.').toDoubleOrNull(),
                            ),
                        )
                        edit = null
                    },
                )
                Spacer(Modifier.height(14.dp))
            }
        }
    }
}
