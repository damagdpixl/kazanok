package space.nazarii.kazanok

import android.content.res.Configuration
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.toArgb
import androidx.core.view.WindowCompat
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import space.nazarii.kazanok.data.LocalStore
import space.nazarii.kazanok.data.Seed
import space.nazarii.kazanok.data.Session
import space.nazarii.kazanok.data.SeedData
import space.nazarii.kazanok.data.ThemeMode
import space.nazarii.kazanok.ui.AppRoot
import space.nazarii.kazanok.ui.theme.DarkPaper
import space.nazarii.kazanok.ui.theme.LightPaper
import space.nazarii.kazanok.ui.theme.LocalReduceMotion
import space.nazarii.kazanok.ui.theme.Paper
import space.nazarii.kazanok.ui.theme.PaperBackground
import space.nazarii.kazanok.ui.theme.PaperTheme

class MainActivity : ComponentActivity() {

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val store = LocalStore(applicationContext)
        Session.load(applicationContext, store)
        val coldMode = ThemeMode.from(store.theme())
        val coldDark = resolveDark(coldMode, nightMode())

        // Seed the palette before the first frame: a dark cold start must not flash light.
        Paper.applyPalette(if (coldDark) DarkPaper else LightPaper)
        applySystemBars(coldDark)

        setContent {
            var themeMode by remember { mutableStateOf(coldMode) }
            var seed by remember { mutableStateOf<Seed?>(null) }
            var failed by remember { mutableStateOf(false) }
            val scope = rememberCoroutineScope()
            val dark = resolveDark(themeMode, isSystemInDarkTheme())

            LaunchedEffect(dark) { applySystemBars(dark) }
            LaunchedEffect(Unit) {
                runCatching { withContext(Dispatchers.IO) { SeedData.load(this@MainActivity) } }
                    .onSuccess { seed = it }
                    .onFailure { failed = true }
            }
            val animationsOff = remember {
                Settings.Global.getFloat(contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f
            }

            CompositionLocalProvider(LocalReduceMotion provides animationsOff) {
                PaperTheme(darkTheme = dark) {
                    PaperBackground {
                        AppRoot(
                            seed = seed,
                            failed = failed,
                            store = store,
                            themeMode = themeMode,
                            onThemeMode = { mode ->
                                themeMode = mode
                                scope.launch(Dispatchers.IO) { store.setTheme(mode.name.lowercase()) }
                            },
                        )
                    }
                }
            }
        }
    }

    private fun resolveDark(mode: ThemeMode, systemDark: Boolean): Boolean = when (mode) {
        ThemeMode.Dark -> true
        ThemeMode.Light -> false
        ThemeMode.Auto -> systemDark
    }

    private fun nightMode(): Boolean =
        resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES

    /** Runtime bars, not values-night: they must follow the app's own override, not the system's. */
    private fun applySystemBars(dark: Boolean) {
        val bg = (if (dark) DarkPaper else LightPaper).cream.toArgb()
        window.statusBarColor = bg
        window.navigationBarColor = bg
        WindowCompat.getInsetsController(window, window.decorView).apply {
            isAppearanceLightStatusBars = !dark
            isAppearanceLightNavigationBars = !dark
        }
    }
}
