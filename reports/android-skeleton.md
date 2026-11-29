# Android skeleton — signed APK build report

Date: 2026-11-29. Scope: `android/` in this repo (single `:app` module, package `space.nazarii.kazanok`).
No server code was touched, nothing was committed, nothing was deployed.

## Result

| What | Value |
|---|---|
| APK | `D:/Ai/projects/cooker/android/dist/kazanok-0.1.0.apk` |
| Size | **3 242 696 bytes** (3.09 MiB) |
| SHA-256 | `e129b934b87f716515e67f3d18f0a9968e28ebd696d872bf857f44aeb32ac8be` |
| Certificate | `CN=Kazanok, O=Nazarii Space, C=PL` |
| Cert SHA-256 | `3ac0720081e4a7913482460171e5055fd35f8e80a2e01d16ecca6a0dc613c258` |
| versionCode / versionName | 1 / 0.1.0 |
| minSdk / target / compile | 33 / 34 / 34 |

## Exact invocation

```bash
export JAVA_HOME='C:/Users/Admin/AppData/Local/Android/jdk17'
export PATH="$JAVA_HOME/bin:$PATH"          # no gradle/java on PATH by default on this host
cd D:/Ai/projects/cooker/android
GRADLE=D:/tools/gradle-8.7/bin/gradle bash scripts/build_all.sh
```

`scripts/build_all.sh` reads `JAVA_HOME`, refuses to build without `keystore.properties`, runs
`"$GRADLE" assembleRelease --no-daemon`, copies the APK to `dist/kazanok-<version>.apk` and writes
`dist/SHA256SUMS`.

### Real tail of `scripts/build_all.sh`

```
> Task :app:minifyReleaseWithR8
> Task :app:compileReleaseArtProfile
> Task :app:shrinkReleaseRes
> Task :app:optimizeReleaseResources
> Task :app:packageRelease
> Task :app:createReleaseApkListingFileRedirect
> Task :app:assembleRelease

BUILD SUCCESSFUL in 1m 19s
49 actionable tasks: 30 executed, 19 up-to-date
== dist/ ==

total 3173
drwxr-xr-x 1 Admin 197121       0 Лис 29 02:11 .
drwxr-xr-x 1 Admin 197121       0 Лис 29 02:08 ..
-rw-r--r-- 1 Admin 197121 3242696 Лис 29 02:11 kazanok-0.1.0.apk
-rw-r--r-- 1 Admin 197121      84 Лис 29 02:11 SHA256SUMS
e129b934b87f716515e67f3d18f0a9968e28ebd696d872bf857f44aeb32ac8be *kazanok-0.1.0.apk
```

### Signature

`apksigner.bat` has to be run from its own directory on this host (cmd mangles an external MSYS path):

```bash
cd 'C:/Users/Admin/AppData/Local/Android/Sdk/build-tools/34.0.0'
./apksigner.bat verify --print-certs 'D:/Ai/projects/cooker/android/dist/kazanok-0.1.0.apk'
```

```
Signer #1 certificate DN: CN=Kazanok, O=Nazarii Space, C=PL
Signer #1 certificate SHA-256 digest: 3ac0720081e4a7913482460171e5055fd35f8e80a2e01d16ecca6a0dc613c258
Signer #1 certificate SHA-1 digest: 3eaf62aab15523df8f43ca13515304ac609dc471
Signer #1 certificate MD5 digest: 58cfabf96183bce12f8f45fde3ba8ba7
```

No `DOES NOT VERIFY` line: the APK verifies.

## Checks

```bash
export JAVA_HOME='C:/Users/Admin/AppData/Local/Android/jdk17'
D:/tools/gradle-8.7/bin/gradle testReleaseUnitTest --no-daemon
```

`app/src/test/.../SeedTest.kt`: **2 tests, 0 failures** — 46 distinct complete recipes, 44 photos,
exactly 2 known emoji-fallback dishes. AGP's `lintVitalRelease` also ran inside `assembleRelease`.

## Runtime smoke test (release/R8 build, emulator-5554)

Installed the signed release APK (x86_64 emulator, no native libs so any ABI works) and drove it over adb:

- grid renders 46 recipes with photos from `assets/dishes/*.webp` — R8 kept the kotlinx.serialization
  serializers (a stripped serializer would have thrown at `SeedData.load`);
- detail screen renders pills, ingredients and numbered steps (1…11 checked on a real dish);
- a dish without a photo (`podlyvka-yz-utynykh-zheludochkov-s-hrechkoi`) falls back to its duck emoji;
- Theme → Dark, then `am force-stop` + relaunch: still dark, so the atomic store survived process death;
- sign-in against the not-yet-implemented endpoint surfaces `Sign-in failed: HTTP 405 /api/auth/login`
  instead of hanging or crashing.

Screenshots: `reports/screens/android-{recipes,detail,more,dark,dark-restart,emoji-fallback,detail-emoji,steps,signin-error,final-light}.png`
(git-ignored directory).

## What is in `android/`

```
settings.gradle, build.gradle      AGP 8.5.2, Kotlin 1.9.24, serialization plugin 1.9.24
gradle.properties, local.properties
.gitignore                         keystore.properties, *.jks, local.properties, build/, dist/
keystore/release.jks               fresh RSA-2048 JKS, 30 years, alias "kazanok", DN CN=Kazanok
keystore.properties                git-ignored, store/key password
app/build.gradle                   minifyEnabled + shrinkResources, signingConfig from keystore.properties
app/proguard-rules.pro             official kotlinx.serialization keep set
app/src/main/assets/seed.json      46 recipes, 540 ingredients, 483 steps, 141 KB
app/src/main/assets/dishes/*.webp  44 photos, 1 475 586 bytes (2 dishes fall back to emoji)
app/src/main/java/...              MainActivity, ui/App.kt (tabs + root), ui/theme/PaperTheme.kt,
                                   ui/components/Paper.kt, ui/screens/{Recipes,Settings}.kt,
                                   data/{Seed,LocalStore,Api}.kt
app/src/test/.../SeedTest.kt       2 JVM tests: 46 complete recipes, 44 photos + 2 emoji fallbacks
scripts/build_all.sh, release.sh   mirror godzinywyplaty/scripts
```

Kotlin sources are ~1 700 lines total; the theme and component files are lifted from
`godzinywyplaty` (same Paper design system) and trimmed to what the skeleton uses.

## Design tokens

Light: `web/index.html` block `theme: Стікери` — bg `#F6F1E7`, card `#FFFAF0`, sand `#E8DFCC`,
ink `#22252A`, muted `#565A50`, sage `#6B7F5E`, sage-dark `#4F6044`, terra `#C4643F`/`#A9502C`.
Dark: the fixed handoff set — bg `#17181C`, card `#23252B`, text `#D9D2C3`, muted `#A39C8C`,
border `#4F4A41`, hairline `#3A362F`, shadow `#0A0B0D`.

Cards are a sibling ink/slab `Box` translated by the shadow offset, never `Modifier.shadow`; press and
tab motion animate translation only (`graphicsLayer`), 90/120/180 ms, and collapse to `snap()` when the
system animator scale is 0. Borders 2 dp, radius 3 dp, 22 dp dotted page grid.

## Data

`assets/seed.json` was generated from the live server once, then shipped read-only:

- `GET /api/bootstrap` → 46 recipe summaries;
- `GET /api/recipe/{slug}` ×46 → ingredients (`name/raw/qty/unit/optional`) and steps;
- fields kept: slug, title, emoji, kind, time_min, time_text, servings, portions_text, ingredients, steps.
- `source` and `generated` are stored inside the JSON for provenance.

`SeedData.load` parses it with `kotlinx.serialization` (`ignoreUnknownKeys`), on `Dispatchers.IO`, once
per process. Photos decode off the main thread into a byte-capped `LruCache` (16 MB).

## Locales

`values/` is Ukrainian (default). `values-uk`, `values-ru`, `values-en`, `values-pl` carry the same 40
keys, including `plurals` for dish counts and portions. `aapt2 dump resources` shows all four on
`string/tab_recipes`: default/uk `Рецепти`, ru `Рецепты`, en `Recipes`, pl `Przepisy`. The APK also
contains AndroidX's own translations; app-level locales are exactly uk/ru/en/pl.

## Account (owner decision, applied mid-task)

`Ще` → Account card: email prefilled from `BuildConfig.ACCOUNT_EMAIL`
(default `damagdpixl@users.noreply.github.com`, override with `-PaccountEmail=…`), password field,
`Sign in` → `POST /api/auth/login {"email","password"}` expecting `{"token": …}`, and `Sign out` that
deletes the stored account. The copy under the heading says the account is optional and the app works
offline. No registration, no reset, no Telegram flow.

The token + email are stored in `files/user.json` (plain bearer, app-private storage). Sign-out removes
the whole `account` object. When signed in, the card shows "Signed in as …" and only the sign-out button.

**Blocker:** the server has no `/api/auth/login` yet — POST hits the GET-only SPA fallback and returns
**405**, which the UI shows verbatim. That endpoint is part of another agent's server work
(`docs/PLAN-android-1.0.md`, server table).

## Deliberate cuts (and why)

- **No Room/KSP/Ktor** — per brief: KSP is not in the Gradle cache and would risk the proven build.
  The atomic JSON store is `LocalStore` (temp file + `fd.sync()` + `ATOMIC_MOVE`).
- **No tilt on cards** (web tilts −1.2°/+0.8°): rotation inside a `LazyVerticalGrid` clips against
  cell bounds; straight cards keep the slab, border and press travel.
- **No recipe tips screen section** — only ingredients and steps were asked for; `tips` is not in the seed.
- **No custom display font / launcher icon** — system sans-serif at Black weight; default icon.
- **No per-app language picker** — the 4 locales follow the system language.
- **No sync, plan, shopping, pantry, receipts, stats** — those tabs are honest placeholders.

## Risks

1. `release.jks` and `keystore.properties` exist only on this machine and are git-ignored. Losing the
   keystore means `INSTALL_FAILED_UPDATE_INCOMPATIBLE` for every future update — back it up.
2. The bearer token sits unencrypted in `files/user.json` (app-private, not world-readable). Before sync
   ships, move it to the Android Keystore as `docs/PLAN-android-1.0.md` intends.
3. `LocalStore` fsyncs the file but not the directory (java.io cannot), so a power cut at the exact moment
   of rename can fall back to the previous document. Acceptable for one preference; revisit with the
   real sync store.
4. `release.sh` is written but **cannot run here**: `gh` is not installed on this host (`gh: command not found`).
   It is otherwise identical to the reference flow (tag `v0.1.0`, APK + generated notes).
5. The seed is a snapshot. Recipes edited on the server after 2026-11-29 are not in the APK until the
   asset is regenerated.
