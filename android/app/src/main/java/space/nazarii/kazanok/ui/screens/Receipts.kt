package space.nazarii.kazanok.ui.screens

import android.content.ContentValues
import android.net.Uri
import android.os.Environment
import android.provider.MediaStore
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.decodeFromString
import space.nazarii.kazanok.R
import space.nazarii.kazanok.data.Api
import space.nazarii.kazanok.data.LocalStore
import space.nazarii.kazanok.data.Receipt
import space.nazarii.kazanok.data.Session
import space.nazarii.kazanok.data.StoreJson
import space.nazarii.kazanok.data.Sync
import space.nazarii.kazanok.data.queueReceipt
import space.nazarii.kazanok.ui.components.BtnKind
import space.nazarii.kazanok.ui.components.BtnSize
import space.nazarii.kazanok.ui.components.EmptyState
import space.nazarii.kazanok.ui.components.Hairline
import space.nazarii.kazanok.ui.components.PaperButton
import space.nazarii.kazanok.ui.components.PaperCard
import space.nazarii.kazanok.ui.components.Pill
import space.nazarii.kazanok.ui.components.tabBarRoom
import space.nazarii.kazanok.ui.money
import space.nazarii.kazanok.ui.monthLabel
import space.nazarii.kazanok.ui.qtyLabel
import space.nazarii.kazanok.ui.theme.Paper
import java.time.YearMonth

/** Receipts: a month at a time, detail in place, photo upload with an offline queue. */
@Composable
fun ReceiptsScreen(store: LocalStore) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val token = Session.token
    var month by remember { mutableStateOf(YearMonth.now()) }
    var receipts by remember { mutableStateOf<List<Receipt>>(emptyList()) }
    var loading by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var open by remember { mutableStateOf<Long?>(null) }
    val rev = store.rev
    val queued = remember(rev) { store.receiptQueue().size }

    suspend fun load() {
        val key = month.toString()
        receipts = store.receipts(key)
        val t = token ?: run {
            if (receipts.isEmpty()) error = context.getString(R.string.receipts_need_auth)
            return
        }
        loading = true
        runCatching { withContext(Dispatchers.IO) { Api.receipts(t, key) } }
            .onSuccess { body ->
                val list = StoreJson.decodeFromString<List<Receipt>>(body)
                store.setReceipts(key, list)
                receipts = list
                error = null
            }
            .onFailure { error = it.message }
        loading = false
    }

    fun keep(bytes: ByteArray) {
        val ok = queueReceipt(store, bytes)
        note = context.getString(if (ok) R.string.receipts_queued else R.string.receipts_write_failed, store.receiptQueue().size)
    }

    fun upload(uri: Uri) {
        scope.launch {
            val bytes = withContext(Dispatchers.IO) {
                runCatching { context.contentResolver.openInputStream(uri)?.use { it.readBytes() } }.getOrNull()
            }
            if (bytes == null) {
                error = context.getString(R.string.receipts_read_failed)
                return@launch
            }
            val t = token
            if (t == null) {
                keep(bytes)
                return@launch
            }
            busy = true
            note = context.getString(R.string.receipts_sending, bytes.size / 1024)
            runCatching { withContext(Dispatchers.IO) { Api.receiptUpload(t, bytes, "receipt.jpg") } }
                .onSuccess {
                    note = context.getString(R.string.receipts_sent)
                    load()
                }
                .onFailure { failure ->
                    keep(bytes)
                    error = failure.message
                }
            busy = false
        }
    }

    var cameraUri by remember { mutableStateOf<Uri?>(null) }
    val camera = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { ok ->
        if (ok) cameraUri?.let { upload(it) }
    }
    val gallery = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        if (uri != null) upload(uri)
    }

    LaunchedEffect(month, token) {
        load()
        val t = token
        if (t != null) {
            val sent = withContext(Dispatchers.IO) { Sync.receipts(store, t) }
            if (sent > 0) load()
        }
    }

    LazyColumn(
        contentPadding = PaddingValues(start = 22.dp, end = 22.dp, top = 22.dp, bottom = tabBarRoom()),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            PageHead(
                eyebrow = stringResource(R.string.receipts_eyebrow),
                title = stringResource(R.string.receipts_title),
                sub = null,
            )
        }
        item {
            Row(verticalAlignment = Alignment.CenterVertically) {
                PaperButton(
                    text = "‹",
                    onClick = { month = month.minusMonths(1) },
                    kind = BtnKind.Ghost,
                    size = BtnSize.Icon,
                    contentDescription = stringResource(R.string.receipts_prev_month),
                )
                Spacer(Modifier.width(10.dp))
                Text(
                    text = monthLabel(month),
                    style = MaterialTheme.typography.headlineSmall,
                    color = Paper.Ink,
                    modifier = Modifier.weight(1f),
                )
                Text(
                    text = money(receipts.sumOf { it.total ?: 0.0 }),
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Black,
                    color = Paper.Ink,
                    modifier = Modifier.padding(end = 6.dp),
                )
                PaperButton(
                    text = "›",
                    onClick = { month = month.plusMonths(1) },
                    kind = BtnKind.Ghost,
                    size = BtnSize.Icon,
                    contentDescription = stringResource(R.string.receipts_next_month),
                )
            }
        }
        item {
            PaperCard {
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    PaperButton(
                        text = stringResource(R.string.receipts_camera),
                        enabled = !busy,
                        size = BtnSize.Small,
                        onClick = {
                            val values = ContentValues().apply {
                                put(MediaStore.Images.Media.DISPLAY_NAME, "receipt-${System.currentTimeMillis()}.jpg")
                                put(MediaStore.Images.Media.MIME_TYPE, "image/jpeg")
                                put(
                                    MediaStore.Images.Media.RELATIVE_PATH,
                                    Environment.DIRECTORY_PICTURES + "/Kazanok",
                                )
                            }
                            val uri = context.contentResolver
                                .insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
                            cameraUri = uri
                            if (uri != null) {
                                camera.launch(uri)
                            } else {
                                error = context.getString(R.string.receipts_camera_failed)
                            }
                        },
                    )
                    PaperButton(
                        text = stringResource(R.string.receipts_gallery),
                        kind = BtnKind.Ghost,
                        enabled = !busy,
                        size = BtnSize.Small,
                        onClick = { gallery.launch("image/*") },
                    )
                }
                // Both, not one: the sign-in hint stays true while a queued photo still needs saying.
                if (error != null) {
                    Spacer(Modifier.height(10.dp))
                    Text(error!!, fontSize = 13.sp, color = Paper.Danger)
                }
                if (note != null) {
                    Spacer(Modifier.height(10.dp))
                    Text(note!!, fontSize = 13.sp, color = Paper.Muted)
                }
                if (queued > 0) {
                    Spacer(Modifier.height(10.dp))
                    Pill(pluralStringResource(R.plurals.receipts_queued_count, queued, queued))
                }
            }
        }
        if (loading && receipts.isEmpty()) {
            item { Text(stringResource(R.string.loading), color = Paper.Muted) }
        }
        if (receipts.isEmpty() && !loading) {
            item {
                EmptyState(
                    emoji = "🧾",
                    title = stringResource(R.string.receipts_empty_title),
                    line = stringResource(R.string.receipts_empty_line),
                )
            }
        }
        items(receipts, key = { it.id }) { receipt ->
            ReceiptCard(receipt, expanded = open == receipt.id) {
                open = if (open == receipt.id) null else receipt.id
            }
        }
    }
}

@Composable
private fun ReceiptCard(receipt: Receipt, expanded: Boolean, onClick: () -> Unit) {
    PaperCard(onClick = onClick) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(
                    text = receipt.store ?: stringResource(R.string.receipts_no_store),
                    style = MaterialTheme.typography.headlineSmall,
                    color = Paper.Ink,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = receipt.day ?: "",
                    fontSize = 13.sp,
                    color = Paper.Muted,
                )
            }
            Column(horizontalAlignment = Alignment.End) {
                Text(
                    // 1.2 P4: the receipt total is the only price source, PLN only
                    text = money(receipt.total) + " " + (receipt.currency ?: "PLN"),
                    fontSize = 17.sp,
                    fontWeight = FontWeight.Black,
                    color = Paper.Ink,
                )
                Text(
                    text = pluralStringResource(R.plurals.receipts_items, receipt.items.size, receipt.items.size),
                    fontSize = 12.sp,
                    color = Paper.Muted,
                )
            }
        }
        if (expanded) {
            Spacer(Modifier.height(10.dp))
            Hairline()
            receipt.items.forEach { item ->
                Row(
                    Modifier.fillMaxWidth().padding(vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(Modifier.weight(1f)) {
                        // 1.2 P3: a weak OCR line is marked, never silently trusted
                        Text(
                            text = if (item.confidence < 0.6f) "⚠ " + item.name else item.name,
                            fontSize = 15.sp,
                            color = if (item.confidence < 0.6f) Paper.TerraInk else Paper.Ink,
                            maxLines = 2,
                        )
                        val qty = qtyLabel(item.qty)
                        if (qty.isNotBlank()) {
                            Text(qty, fontSize = 12.sp, color = Paper.Muted)
                        }
                    }
                    val category = item.category
                    if (!category.isNullOrBlank()) {
                        Pill(category)
                        Spacer(Modifier.width(8.dp))
                    }
                    Text(
                        text = money(item.price),
                        fontSize = 14.sp,
                        fontWeight = FontWeight.ExtraBold,
                        color = Paper.Ink,
                    )
                }
            }
        }
    }
}
