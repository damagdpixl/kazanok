package space.nazarii.kazanok.ui.screens

import android.app.LocaleManager
import android.os.LocaleList
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.decodeFromString
import org.json.JSONObject
import space.nazarii.kazanok.BuildConfig
import space.nazarii.kazanok.R
import space.nazarii.kazanok.data.Account
import space.nazarii.kazanok.data.Api
import space.nazarii.kazanok.data.LocalStore
import space.nazarii.kazanok.data.Planned
import space.nazarii.kazanok.data.Session
import space.nazarii.kazanok.data.ShopRow
import space.nazarii.kazanok.data.StoreJson
import space.nazarii.kazanok.data.Sync
import space.nazarii.kazanok.data.ThemeMode
import android.widget.Toast
import space.nazarii.kazanok.ui.components.BtnKind
import space.nazarii.kazanok.ui.components.BtnSize
import space.nazarii.kazanok.ui.components.PaperButton
import space.nazarii.kazanok.ui.components.PaperCard
import space.nazarii.kazanok.ui.components.PaperInput
import space.nazarii.kazanok.ui.components.Segmented
import space.nazarii.kazanok.ui.components.tabBarRoom
import space.nazarii.kazanok.ui.theme.Paper
import java.util.Locale

private val LANG_TAGS = listOf("uk", "ru", "en", "pl")

/** Endonyms: a language picker that translates itself is unreadable to the person who needs it. */
private val LANG_NAMES = listOf("Українська", "Русский", "English", "Polski")

/**
 * "Ще": theme, language, the owner's account, snapshot backup and the version line.
 * The account is optional — plan, shopping and receipts all work from the local store offline.
 */
@Composable
fun MoreScreen(
    store: LocalStore,
    themeMode: ThemeMode,
    onThemeMode: (ThemeMode) -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val account = Session.account
    var email by remember { mutableStateOf(account?.email ?: BuildConfig.ACCOUNT_EMAIL) }
    var password by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var health by remember { mutableStateOf<Boolean?>(null) }
    var checking by remember { mutableStateOf(false) }
    var backupNote by remember { mutableStateOf<String?>(null) }
    var backupBusy by remember { mutableStateOf(false) }
    var syncNote by remember { mutableStateOf<String?>(null) }
    var syncBusy by remember { mutableStateOf(false) }

    val locales = remember { context.getSystemService(LocaleManager::class.java) }
    var language by remember {
        val current = locales?.applicationLocales?.get(0)?.language ?: Locale.getDefault().language
        mutableStateOf(if (current in LANG_TAGS) current else LANG_TAGS[0])
    }

    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(start = 22.dp, end = 22.dp, top = 22.dp, bottom = tabBarRoom()),
    ) {
        PageHead(eyebrow = stringResource(R.string.app_name), title = stringResource(R.string.tab_more))
        Spacer(Modifier.height(22.dp))

        PaperCard {
            Text(
                text = stringResource(R.string.theme_title),
                style = MaterialTheme.typography.headlineSmall,
                color = Paper.Ink,
            )
            Spacer(Modifier.height(14.dp))
            Segmented(
                options = listOf(
                    stringResource(R.string.theme_auto),
                    stringResource(R.string.theme_light),
                    stringResource(R.string.theme_dark),
                ),
                selected = themeMode.ordinal,
                onSelect = { index -> onThemeMode(ThemeMode.entries[index]) },
            )
            Spacer(Modifier.height(18.dp))
            Text(
                text = stringResource(R.string.settings_language),
                style = MaterialTheme.typography.headlineSmall,
                color = Paper.Ink,
            )
            Spacer(Modifier.height(14.dp))
            Segmented(
                options = LANG_NAMES,
                selected = LANG_TAGS.indexOf(language).coerceAtLeast(0),
                onSelect = { index ->
                    language = LANG_TAGS[index]
                    // Per-app locale, API 33+: the system recreates the activity and stores the choice.
                    locales?.applicationLocales = LocaleList.forLanguageTags(LANG_TAGS[index])
                },
            )
        }

        Spacer(Modifier.height(18.dp))

        PaperCard {
            Text(
                text = stringResource(R.string.account_title),
                style = MaterialTheme.typography.headlineSmall,
                color = Paper.Ink,
            )
            Spacer(Modifier.height(8.dp))
            Text(
                text = stringResource(R.string.account_note),
                style = MaterialTheme.typography.bodyMedium,
                color = Paper.Muted,
            )
            Spacer(Modifier.height(16.dp))
            if (account != null) {
                Text(
                    text = stringResource(R.string.account_signed_in, account.email),
                    style = MaterialTheme.typography.bodyMedium,
                    color = Paper.Ink,
                )
                Spacer(Modifier.height(14.dp))
                PaperButton(
                    text = stringResource(R.string.account_sign_out),
                    kind = BtnKind.Ghost,
                    onClick = {
                        val token = account.token
                        Session.signOut(context)
                        password = ""
                        error = null
                        backupNote = null
                        scope.launch(Dispatchers.IO) { Api.logout(token) }
                    },
                )
            } else {
                PaperInput(
                    value = email,
                    onValueChange = { email = it },
                    label = stringResource(R.string.account_email),
                    keyboard = KeyboardType.Email,
                )
                Spacer(Modifier.height(12.dp))
                PaperInput(
                    value = password,
                    onValueChange = { password = it },
                    label = stringResource(R.string.account_password),
                    keyboard = KeyboardType.Password,
                    password = true,
                )
                if (error != null) {
                    Spacer(Modifier.height(10.dp))
                    Text(
                        text = error!!,
                        fontSize = 13.sp,
                        color = Paper.Danger,
                        modifier = Modifier.heightIn(min = 18.dp),
                    )
                }
                Spacer(Modifier.height(16.dp))
                PaperButton(
                    text = stringResource(R.string.account_sign_in),
                    enabled = !busy,
                    onClick = {
                        val address = email.trim()
                        val secret = password
                        if (address.isBlank() || secret.isBlank()) {
                            error = context.getString(R.string.account_missing)
                        } else {
                            busy = true
                            error = null
                            scope.launch {
                                val result = withContext(Dispatchers.IO) {
                                    runCatching { Api.loginAccount(address, secret) }
                                }
                                result.onSuccess { res ->
                                    val token = res.optString("token")
                                    if (token.isBlank()) {
                                        error = context.getString(R.string.account_error, "no token")
                                    } else {
                                        val id = res.optJSONObject("user")?.optLong("id") ?: 0L
                                        // A different account on this phone: its plan and list must
                                        // not be pushed into the new one. 0 means "never recorded".
                                        if (store.accountId() != 0L && store.accountId() != id) store.wipeAccount()
                                        store.setAccountId(id)
                                        Session.signIn(context, Account(address, token, id))
                                        password = ""
                                    }
                                }.onFailure { failure ->
                                    error = context.getString(
                                        R.string.account_error,
                                        failure.message ?: failure.javaClass.simpleName,
                                    )
                                }
                                busy = false
                            }
                        }
                    },
                )
            }
        }

        Spacer(Modifier.height(18.dp))

        PaperCard {
            Text(
                text = stringResource(R.string.sync_title),
                style = MaterialTheme.typography.headlineSmall,
                color = Paper.Ink,
            )
            Spacer(Modifier.height(8.dp))
            Text(
                text = stringResource(R.string.sync_note),
                style = MaterialTheme.typography.bodyMedium,
                color = Paper.Muted,
            )
            Spacer(Modifier.height(14.dp))
            Text(
                text = syncNote ?: stringResource(
                    if (store.lastRev() == 0L) R.string.sync_never else R.string.sync_last,
                    store.lastRev(),
                ),
                style = MaterialTheme.typography.bodyMedium,
                color = Paper.Ink,
            )
            Spacer(Modifier.height(14.dp))
            PaperButton(
                text = stringResource(R.string.sync_now),
                size = BtnSize.Small,
                enabled = account != null && !syncBusy,
                onClick = {
                    val token = account?.token ?: return@PaperButton
                    syncBusy = true
                    syncNote = null
                    scope.launch {
                        val error = Sync.drain(store, token) { label ->
                            Toast.makeText(
                                context,
                                context.getString(R.string.sync_conflict, label),
                                Toast.LENGTH_LONG,
                            ).show()
                        }
                        syncNote = context.getString(
                            if (error == null) R.string.sync_ok else R.string.sync_failed,
                            error ?: "",
                        )
                        syncBusy = false
                    }
                },
            )
        }

        Spacer(Modifier.height(18.dp))

        PaperCard {
            Text(
                text = stringResource(R.string.conflicts_title),
                style = MaterialTheme.typography.headlineSmall,
                color = Paper.Ink,
            )
            Spacer(Modifier.height(8.dp))
            Text(
                text = stringResource(R.string.conflicts_note),
                style = MaterialTheme.typography.bodyMedium,
                color = Paper.Muted,
            )
            Spacer(Modifier.height(14.dp))
            val conflicts = remember(store.rev) { store.conflicts() }
            if (conflicts.isEmpty()) {
                Text(
                    text = stringResource(R.string.conflicts_empty),
                    style = MaterialTheme.typography.bodyMedium,
                    color = Paper.Muted,
                )
            } else {
                conflicts.forEach { name ->
                    Text(name, fontSize = 13.sp, color = Paper.Ink)
                }
            }
        }

        Spacer(Modifier.height(18.dp))

        PaperCard {
            Text(
                text = stringResource(R.string.settings_backup),
                style = MaterialTheme.typography.headlineSmall,
                color = Paper.Ink,
            )
            Spacer(Modifier.height(8.dp))
            Text(
                text = stringResource(R.string.settings_backup_note),
                style = MaterialTheme.typography.bodyMedium,
                color = Paper.Muted,
            )
            Spacer(Modifier.height(14.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                PaperButton(
                    text = stringResource(R.string.settings_backup_now),
                    size = BtnSize.Small,
                    enabled = account != null && !backupBusy,
                    onClick = {
                        val token = account?.token ?: return@PaperButton
                        backupBusy = true
                        backupNote = null
                        scope.launch {
                            runCatching { withContext(Dispatchers.IO) { Api.snapshot(token) } }
                                .onSuccess { body ->
                                    val at = runCatching { JSONObject(body).optString("created_at") }
                                        .getOrDefault("")
                                    backupNote = context.getString(
                                        R.string.settings_backup_ok,
                                        at.ifBlank { body.take(40) },
                                    )
                                }
                                .onFailure { backupNote = it.message }
                            backupBusy = false
                        }
                    },
                )
                PaperButton(
                    text = stringResource(R.string.settings_restore),
                    kind = BtnKind.Ghost,
                    size = BtnSize.Small,
                    enabled = account != null && !backupBusy,
                    onClick = {
                        val token = account?.token ?: return@PaperButton
                        backupBusy = true
                        backupNote = null
                        scope.launch {
                            runCatching { withContext(Dispatchers.IO) { Api.snapshotLatest(token) } }
                                .onSuccess { body -> backupNote = restore(store, body, context) }
                                .onFailure { backupNote = it.message }
                            backupBusy = false
                        }
                    },
                )
            }
            if (account == null) {
                Spacer(Modifier.height(10.dp))
                Text(
                    text = stringResource(R.string.settings_need_auth),
                    fontSize = 13.sp,
                    color = Paper.Muted,
                )
            }
            val note = backupNote
            if (note != null) {
                Spacer(Modifier.height(10.dp))
                Text(note, fontSize = 13.sp, color = Paper.Ink)
            }
        }

        Spacer(Modifier.height(18.dp))

        PaperCard {
            Text(
                text = stringResource(R.string.more_version, BuildConfig.VERSION_NAME, BuildConfig.VERSION_CODE),
                style = MaterialTheme.typography.bodyMedium,
                color = Paper.Ink,
            )
            Spacer(Modifier.height(6.dp))
            Text(
                text = stringResource(R.string.more_note),
                style = MaterialTheme.typography.bodySmall,
                color = Paper.Muted,
            )
            Spacer(Modifier.height(14.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                PaperButton(
                    text = stringResource(R.string.more_server_check),
                    kind = BtnKind.Ghost,
                    size = BtnSize.Small,
                    enabled = !checking,
                    onClick = {
                        checking = true
                        scope.launch {
                            health = withContext(Dispatchers.IO) { Api.health() }
                            checking = false
                        }
                    },
                )
                val status = health
                if (status != null) {
                    Spacer(Modifier.width(12.dp))
                    Text(
                        text = stringResource(
                            if (status) R.string.more_server_ok else R.string.more_server_fail,
                        ),
                        fontSize = 13.sp,
                        color = if (status) Paper.Sage else Paper.Danger,
                    )
                }
            }
        }
        Spacer(Modifier.height(10.dp))
    }
}

/**
 * Applies the snapshot payload we know how to read (plan rows, shopping rows) and says what
 * happened; an unknown shape is reported instead of silently wiping the local store.
 */
private fun restore(store: LocalStore, body: String, context: android.content.Context): String = runCatching {
    val doc = JSONObject(body)
    var applied = 0
    doc.optJSONArray("plan")?.let { array ->
        store.setPlan(StoreJson.decodeFromString<List<Planned>>(array.toString()))
        applied += array.length()
    }
    doc.optJSONArray("shopping")?.let { array ->
        store.setShopping(StoreJson.decodeFromString<List<ShopRow>>(array.toString()))
        applied += array.length()
    }
    if (applied == 0) {
        context.getString(R.string.settings_restore_unknown, body.length)
    } else {
        context.getString(R.string.settings_restore_ok, applied)
    }
}.getOrElse { context.getString(R.string.settings_restore_unknown, body.length) }

/** Shared by every tab that has no screen yet: the placeholder is deliberate, not a stub toast. */
@Composable
fun CenteredMessage(text: String) {
    Column(
        Modifier
            .fillMaxSize()
            .padding(32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.bodyLarge,
            color = Paper.Muted,
        )
    }
}
