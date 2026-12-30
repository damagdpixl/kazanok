# Emulator smoke — debug APK on AVD `niagara` (kazanok-bughunt-1230, 2026-12-30)

Package: `space.nazarii.kazanok` (versionName 1.2.4, versionCode 8). Host: Windows 11, git-bash.
AVD `niagara` (android-34 google_apis x86_64, WHPX accelerator active). Emulator was run
headless in a 4096 MiB Windows Job Object via `D:/Ai/scripts/win/winproc.py`.

Outcome: debug APK built (up-to-date), installed, launched, and key offline flows exercised.
**Logcat FATAL exceptions: 0** in both captured runs (actual `logcat -d` output, counts below).
Signed-in/server-side sync and camera receipt capture are not exercisable without owner
credentials / camera; see "Not exercisable".

## 1. Build

APK already present from fix-android lane at 03:09; `assembleDebug` was re-run to confirm the
worktree (including fix-android's uncommitted edits) builds the APK. Output went to
`emulator-shots/build.log`.

```
cd D:/Ai/projects/cooker/android
JAVA_HOME=C:/Users/Admin/AppData/Local/Android/jdk17 \
ANDROID_HOME=C:/Users/Admin/AppData/Local/Android/Sdk \
python D:/Ai/scripts/win/winproc.py run --mem-mb 4096 --timeout 1200 -- \
  cmd /c "C:\Users\Admin\.gradle\wrapper\dists\gradle-8.7-bin\bhs2wmbdwecv87pi65oeuq5iu\gradle-8.7\bin\gradle.bat --no-daemon assembleDebug > D:\Ai\projects\cooker\docs\audit-2026-12-30\emulator-shots\build.log 2>&1"
```

Result: `BUILD SUCCESSFUL in 18s` (37 actionable tasks: 1 executed, 36 up-to-date);
`app/build/outputs/apk/debug/app-debug.apk` = 42,156,096 bytes.
Toolchain: Gradle 8.7 (no daemon), JDK17, Android SDK platform-tools/adb below.
No dev server was needed: `Api.BASE` is hardcoded to `https://kazanok.nazarii.space` in
`data/Api.kt`, so a local `docker compose` stack would not be reached by the APK. Docker was
not started.

## 2. Emulator launch and environment constraint

Command used for the final (successful, long-lived) boot:

```
cd D:/Ai/projects/cooker/android
ANDROID_HOME=C:/Users/Admin/AppData/Local/Android/Sdk \
JAVA_HOME=C:/Users/Admin/AppData/Local/Android/jdk17 \
python D:/Ai/scripts/win/winproc.py run --mem-mb 4096 --timeout 3600 -- \
  cmd /c "C:\Users\Admin\AppData\Local\Android\Sdk\emulator\emulator.exe -avd niagara \
  -no-window -no-audio -no-boot-anim -no-snapshot -feature -Vulkan -no-metrics -cores 2 \
  > D:\Ai\projects\cooker\docs\audit-2026-12-30\emulator-shots\emulator7.log 2>&1"
```

- First `adb` setup:
  `adb -s emulator-5554 shell settings put global {window_animation_scale,transition_animation_scale,animator_duration_scale} 0`
  (all three set to 0).
- Install: `adb -s emulator-5554 install -r D:/Ai/projects/cooker/android/app/build/outputs/apk/debug/app-debug.apk` → `Performing Streamed Install / Success`.
- Launch: `adb -s emulator-5554 shell am start -W -n space.nazarii.kazanok/.MainActivity`
  → `Status: ok / LaunchState: COLD / Activity: space.nazarii.kazanok/.MainActivity / TotalTime: 7861`.

Why several boots: the emulator ignores the AVD's `hw.ramSize = 1536M` and logs
`Increasing RAM size to 2560MB` (emulator7.log:5). Under the required 4096 MiB Job Object cap,
`qemu-system-x86_64-headless.exe` commit reached **4061 MiB** (measured via
`GetProcessMemoryInfo`), after which the guest stalled (adb shell timeouts) after ~2–4 minutes.
Runs with `-memory 1024`, `-gpu swiftshader_indirect`, `-gpu swangle` or `-gpu software` also
ran out of job headroom (`Out of memory.` in guest, or exit code 139).
Mitigation that gave a stable ~7-minute session: no `-gpu` override (AVD `hw.gpu.enabled=no`,
emulator still selected SwiftShader), `-cores 2`, `-feature -Vulkan`, and a logical display
override `adb shell wm size 540x1200` + `wm density 210` (same 411dp layout, 4× fewer pixels).
Commit after boot in the final run: ~3606 MiB. Emulator/guest data (installed app, plan,
shopping list, theme/locale) persisted across cold boots, which is also evidence the local
store is on disk.

AVD screen: physical 1080x2400, density 420; Android 14 (API 34). Screenshots `01`–`11` were
taken at native 1080x2400 before the override; `20`–`37` at 540x1200 after it.

## 3. Flows exercised (final evidence set + earlier captures)

Launch and Today
- Cold launch → Today tab (`Сьогодні` / `Today`), Ukrainian, light/Auto theme.
- Screenshot: `emulator-shots/01-launch.png` (empty day state, tabs, receipts shortcut).
- After planning a dish, Today shows the dish card with photo, time, portions:
  `emulator-shots/06-today-with-dish.png`; after reinstall/relaunch the dish persisted:
  `emulator-shots/10-relaunch-today.png` (1.5 portions); English+dark variant:
  `emulator-shots/35-today-dark-en.png`.

Recipes
- Tabs → `Рецепти` shows seeded recipe grid, "46 dishes": `emulator-shots/33-recipes.png`.
- Tapping the Today dish card opens recipe detail with photo, chips (~150 хв / 4 порції /
  солоне), ingredient list (15): `emulator-shots/07-recipe-detail.png`.

Plan / day
- `План` tab shows 7 day cards with `+ Додати страву`: `emulator-shots/02-plan.png`.
- Tapped 30.12 `+ Додати страву` → dish picker sheet with search and seeded dishes:
  `emulator-shots/03-plan-add-dish.png`.
- Selected `Борщ` → planned on 30.12, header shows `Офлайн: 1 зміна в черзі`:
  `emulator-shots/04-plan-dish-added.png`.
- Tapped `+` portions (×1 → ×1.5): `emulator-shots/05-plan-portions-plus.png`; Today confirms
  `1,5 порції`.

Shopping
- `Покупки` tab initially empty with local add form and disabled server generate
  (`Увійдіть, щоб згенерувати список із плану на сервері`): `emulator-shots/08-shopping.png`.
- Typed item `Milk` and qty `2`: `emulator-shots/11-shopping-input.png` (native),
  `emulator-shots/22-shopping-typed.png`, `emulator-shots/23-shopping-before-add.png`.
- Tapped `Додати` → item `Milk / 2` in list, `Офлайн: 1 зміна в черзі`:
  `emulator-shots/24-shopping-added.png`.
- Tapped item checkbox → checked: `emulator-shots/25-shopping-checked.png`.

Settings (More / `Ще`)
- Top: Theme segmented (Авто/Світла/Темна), Мова (Українська/Русский/English/Polski),
  Account (prefilled email `damagdpixl@proton.me`, empty password field, `Увійти`):
  `emulator-shots/27-settings.png`.
- Tapped `Темна` → dark palette applied and persisted across language-change recreation:
  `emulator-shots/28-settings-dark.png`.
- Tapped `English` → activity recreated; UI strings switched to English, Dark still selected:
  `emulator-shots/29-settings-english.png`.
- Scrolled to Sync / Sync conflicts / Backup / Version section:
  `emulator-shots/30-settings-sync-section.png` — "Not synced yet", `Sync now` greyed
  (disabled while signed out), "No conflicts", `Back up now`/`Restore latest` greyed with
  "Sign in to back up.", `Version 1.2.4 (build 8)`.
- Tapped `Sync now` while signed out → no change (button disabled by `enabled = account != null`
  in `Settings.kt`): `emulator-shots/31-sync-now-tap.png`.
- Sign-in validation path: tapped `Sign in` with empty password → inline error
  `Enter email and password` (no network call): `emulator-shots/32-signin-empty-validation.png`.
- Restored defaults (theme Авто, language Українська) and confirmed:
  `emulator-shots/37-restored-defaults.png`.

Receipts and Stats
- `Чеки` / `Receipts`: month header "December 2026", 0.00 zł, `Camera`/`Gallery` buttons,
  "Sign in to see receipts from the server.", empty state "No receipts this month":
  `emulator-shots/34-receipts.png`.
- Today → `Статистика` / `Stats`: "December 2026", "This month 0.00 zł", "Sign in to total the
  receipts.": `emulator-shots/36-stats.png`.

Sync path (honest scope)
- Offline queue works: Plan and Shopping show `Офлайн: 1 зміна в черзі` (one queued local
  change each), persisted across app relaunch/emulator reboot.
- Server-bound sync (`Sync.drain`, snapshot backup) could not be exercised because it requires
  an authenticated account; `Sync now` is disabled when signed out. No login request was made.

## 4. Logcat and FATAL count

Streamed during the final run:
```
adb -s emulator-5554 logcat -c
adb -s emulator-5554 logcat -v threadtime > D:/Ai/projects/cooker/docs/audit-2026-12-30/emulator-shots/logcat-final-dump.txt
```
(equivalent final dump: `adb -s emulator-5554 logcat -d -v threadtime > .../logcat-final-dump.txt`)

Actual results:
- `grep -c "FATAL EXCEPTION" emulator-shots/logcat-final-dump.txt` → **0** (11,361 lines).
- `grep -c "FATAL EXCEPTION" emulator-shots/logcat-run-540x1200.txt` → **0** (16,610 lines; run C).
- Final run: no `ANR in` lines; app started at 02:43:12.668 (`Start proc 2727:space.nazarii.kazanok/u0a197`)
  and `Displayed space.nazarii.kazanok/.MainActivity for user 0: +7s861ms` at 02:43:20.280.
- Run C (before the display/cores mitigation) logged environment ANRs not in the app:
  `ANR in com.android.systemui` (02:38:41), `ANR in com.google.android.gms.persistent`,
  `ANR in com.google.android.apps.nexuslauncher`, plus one visible "System UI isn't responding"
  dialog (`21-shopping-item-added.png`, dismissed with Wait). No `FATAL EXCEPTION` and no ANR
  for `space.nazarii.kazanok`.
- No code was modified for this task; no git commands run.

## 5. Not exercisable (honest list)

- **Sign-in with the owner account**: email is prefilled from `BuildConfig.ACCOUNT_EMAIL`, the
  password is not available to this task and secrets must not be used. Only the local
  empty-password validation (`Enter email and password`) was exercised. `POST /api/auth/login`,
  token storage, signed-in account card, sign-out and server `Api.logout` were not exercised.
- **Server sync path**: `Sync now` is disabled while signed out; `Sync.drain` push/pull,
  conflict toasts and `lastSyncAt` update were not exercised. Only the local offline queue was
  observed.
- **Snapshot backup / restore**: `Back up now` and `Restore latest` are disabled while signed
  out ("Sign in to back up.").
- **Generate shopping list from plan on server**: requires sign-in
  ("Sign in to generate list from plan on the server"); disabled/blocked by design when signed out.
- **Receipt camera capture and OCR upload**: `Camera`/`Gallery` buttons are present, but the
  headless AVD has no usable camera and no receipt fixture was uploaded; `Api.receiptUpload`
  and server OCR flow were not exercised.
- **Recipes sync from server / receipt totals**: require sign-in; Stats and Receipts showed
  their signed-out guidance states only.
- **Niagara launcher widget placement**: not exercisable — this APK has only `MainActivity` in
  `AndroidManifest.xml` (no `AppWidgetProvider`/widget receiver), so there is no widget
  component in the debug APK to place in Niagara.
- **Push notifications / deep links / background sync**: no manifest receivers/deep links; not
  present or not exercised.
- **Emulator stability caveat**: under the 4096 MiB winproc cap the AVD's forced 2560 MB guest
  stalls after several minutes (qemu commit 4061 MiB). Flows were split across boots; all
  screenshots are authentic captures, and no flow was reported done without a screenshot/UI
  observation. Two captures that produced 0-byte files when the guest stalled
  (`12-shopping-item-added.png`, `26-settings-top.png`) were deleted and the flows re-captured
  in later runs.

## 6. Processes and cleanup

- Background jobs started: emulator wrapper PIDs 8620, 15972, 14092, 6896, 1320, 15388, 20952
  (final qemu PID 21244) and `adb logcat` stream PIDs 5132, 21808; all killed
  (`process_manage kill`, qemu/emulator confirmed absent from `tasklist`).
- `adb kill-server` run; no leftover `qemu-system-x86_64-headless.exe`, `emulator.exe`,
  `netsimd.exe` or `adb.exe` processes. No Docker containers/Desktop were started.
- Temporary zero-byte screenshots and earlier emulator logs removed; kept evidence in
  `emulator-shots/`: 27 PNGs, `build.log`, `emulator7.log`, `logcat-final-dump.txt`,
  `logcat-run-540x1200.txt`.

## 7. VERIFY

- Screenshots exist under `docs/audit-2026-12-30/emulator-shots/` (27 non-empty PNGs; list above
  and in section 6); each flow above is backed by a viewed screenshot.
- Logcat command output shown in section 4: `grep -c "FATAL EXCEPTION"` = 0 on
  `logcat-final-dump.txt` (11,361 lines) and 0 on `logcat-run-540x1200.txt` (16,610 lines).
- FATAL count is from the actual logcat files in this directory.
