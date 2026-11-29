package space.nazarii.kazanok.ui.screens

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
import space.nazarii.kazanok.BuildConfig
import space.nazarii.kazanok.R
import space.nazarii.kazanok.data.Account
import space.nazarii.kazanok.data.Api
import space.nazarii.kazanok.data.LocalStore
import space.nazarii.kazanok.data.ThemeMode
import space.nazarii.kazanok.ui.components.BtnKind
import space.nazarii.kazanok.ui.components.BtnSize
import space.nazarii.kazanok.ui.components.PaperButton
import space.nazarii.kazanok.ui.components.PaperCard
import space.nazarii.kazanok.ui.components.PaperInput
import space.nazarii.kazanok.ui.components.Segmented
import space.nazarii.kazanok.ui.theme.Paper

/**
 * "Ще": theme override, the owner's account, version and a server ping.
 * The account is optional — recipes, plan and shopping all work from the bundled seed offline.
 */
@Composable
fun MoreScreen(
    store: LocalStore,
    themeMode: ThemeMode,
    onThemeMode: (ThemeMode) -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var account by remember { mutableStateOf(store.account()) }
    var email by remember { mutableStateOf(account?.email ?: BuildConfig.ACCOUNT_EMAIL) }
    var password by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var health by remember { mutableStateOf<Boolean?>(null) }
    var checking by remember { mutableStateOf(false) }

    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(22.dp),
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
            val current = account
            if (current != null) {
                Text(
                    text = stringResource(R.string.account_signed_in, current.email),
                    style = MaterialTheme.typography.bodyMedium,
                    color = Paper.Ink,
                )
                Spacer(Modifier.height(14.dp))
                PaperButton(
                    text = stringResource(R.string.account_sign_out),
                    kind = BtnKind.Ghost,
                    onClick = {
                        scope.launch { withContext(Dispatchers.IO) { store.setAccount(null) } }
                        account = null
                        password = ""
                        error = null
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
                        if (address.isBlank() || password.isBlank()) {
                            error = context.getString(R.string.account_missing)
                        } else {
                            val secret = password
                            busy = true
                            error = null
                            scope.launch {
                                val result = withContext(Dispatchers.IO) {
                                    runCatching { Api.login(address, secret) }
                                }
                                result.onSuccess { token ->
                                    withContext(Dispatchers.IO) { store.setAccount(Account(address, token)) }
                                    account = Account(address, token)
                                    password = ""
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
            Row(
                horizontalArrangement = Arrangement.Start,
                verticalAlignment = Alignment.CenterVertically,
            ) {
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
        Spacer(Modifier.height(8.dp))
    }
}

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
