# Changelog

## v0.3.4 — 2026-12-26

One fix, found while debugging why Crimson Desert could not launch from a
sandboxed Steam: the launcher itself was leaving a stealth host Steam
running in the tray.

### The service bootstrap left a stray host Steam running

`ensure_steam_client_service` spawns the host `steam.exe -silent` to bring
up steamservice.exe when no Steam client is running (a sandboxed Steam
cannot start it from inside the box). The doc comment always promised the
bootstrap client gets shut down afterwards — but the code never did it, so
every sandbox launch that had to bootstrap the service left a host
`steam.exe -silent` resident in the tray. That stray client owns the real
Steam* IPC objects and answers the in-box game's SteamAPI identity/licence
probes as whatever account it silently logged into, and it defeats any
"is a host Steam running?" check during troubleshooting.

The bootstrap client is now killed and reaped on every exit path of the
bootstrap, including the service-timeout path.

## v0.3.3 — 2026-12-26

Three fixes to the self-update path, all aimed at the same symptom: the
launcher promised silent background updates, but for users on mainland-China
networks the update prompt almost never appeared and downloads ran blind.

### The startup update prompt was effectively invisible for CN users

`check_update` called `api.github.com` directly, with no fallback. The
Sandboxie installer has used a direct-then-mirror getter (`get_with_mirrors`,
gh-proxy.com / ghfast.top) since v0.3.0, but the self-update check — which
runs automatically at every startup — kept hitting the one endpoint that is
most frequently unreachable. When the direct call failed there was no retry:
the error was logged-and-dropped, and no update prompt ever showed.

`check_update` now goes through the same mirror-capable getter as the rest of
the app. The success path is unchanged (direct first, mirrors only after a
logged failure), so users with normal GitHub access see identical behavior.

### Downloads are verified before the live exe is swapped

`apply_update` previously promoted whatever bytes arrived. Truncation was
caught (download.rs checks Content-Length), but content was not — a proxy
that served a corrupted or tampered body would have become the next
launcher. Releases already ship a `SHA256SUMS.txt` asset; `check_update`
now fetches and parses it (best-effort, warning-logged, and never a reason
to fail the check) and returns the expected hash alongside the download
URL. `apply_update` streams the staged `.new` file through SHA-256 before
any rename; on mismatch the file is deleted and the swap aborts with a
clear error, leaving the current build untouched. When no hash is
available the update still proceeds — unverified, with a warning in the
log.

### Live download progress

The download progress callback was discarded, so the modal showed an
indefinite spinner for the whole download. `apply_update` now forwards
progress over the `update:progress` event ({received, total} bytes,
throttled by the existing 150 ms emit cadence), and the modal renders
percent, received/total MB and a thin progress bar. The listener is
unsubscribed on unmount and whenever the flow leaves the installing
phase.

## v0.3.1 — 2026-12-11

Two regressions in v0.3.0, both of the same shape: a check that looked right
but tested the wrong thing.

### Language choice was never saved

`save_settings` clamped the incoming value with `if language == "en" { "en" }
else { "ru" }`. Picking 中文 therefore persisted `"ru"`, and the next launch
came up Russian again — the switcher appeared to do nothing across restarts.

The mapping now lives in `locale::normalize_lang`, which round-trips every
value the UI can send (`zh`, `en`, `ru`, and `zh-CN`-style tags), trims
whitespace, and only falls back to the OS language when the value is empty.
Covered by `ui_language_choices_survive_persisting`.

### "Invalid sandbox name" when launching an account

`ensure_box` merged the new `[SteamShadow_*]` section into the in-memory
config text and *then* asked `managed_boxes()` whether the box already
existed. Merging had just inserted it, so the answer was always yes, the
"needs admin to create" guard never fired, and an unelevated launcher passed
`Start.exe` a box name that had never been written to `Sandboxie.ini`.
Sandboxie rejected it with "invalid sandbox name".

The existence check now runs against the on-disk text *before* merging
(`sandbox_config::has_box`), so `launch_in_box` takes its one-shot UAC path
and creates the box first. Covered by
`has_box_is_false_before_merge_and_true_after`.

## v0.3.0 — 2026-12-03

Makes the project usable from a clean machine, fixes sandbox launching for
good, and adds a Simplified Chinese UI.

The headline bug: pressing **Sandbox** did nothing but show
`LAUNCH FAILED: Sandboxie Start.exe exit=Some(1073807364) (no output).`

### Sandbox launch

- **Removed `/wait` from the prepare step.** On some Windows installs
  `Start.exe /wait` waits on a handle that is never signalled, so the call
  blocked forever (or returned 1 immediately, depending on timing) and the
  launch never reached the `steam.exe` invocation. The helper is now spawned
  without `/wait` and its result is confirmed by polling the `loginusers.vdf`
  it rewrites — host copy first, then the box's virtual copy under
  `C:\Sandbox\<user>\<box>\drive\...`.
- **Prepare is no longer fatal.** A prepare that does not land within 20 s is
  logged and ignored; the box still starts Steam, it just presents the account
  picker instead of auto-logging in.
- **No more blocking on inherited pipes.** The Steam launch used
  `.output()`, which waits for stdout/stderr to close. Sandboxed Steam's
  long-lived children (`steamwebhelper.exe`) inherit those handles, so the
  call never returned — that is why launching hung and left `Start.exe`
  processes behind for ever. It now uses `.spawn()` and confirms the launch by
  looking for a sandboxed `steam.exe` (up to 60 s).
- **Window is brought on-screen.** Sandboxed Steam often creates its window at
  `(-21333,-21333)` (tray position) or fully off-screen. After a successful
  launch a background thread waits up to 240 s for the window owned by the new
  sandboxed `steamwebhelper.exe` processes (the real UI host — `steam.exe`'s
  `MainWindowHandle` is always zero) and restores it to 120,120 1400×900.

### Sandbox stop

- **Stop now actually stops.** It used `.status()` for both `-shutdown` and
  `/terminate`, which blocks on the same inherited pipes, and treated
  `/terminate`'s exit code as proof of success even when nothing had exited.
  It now spawns without waiting, terminates the box's PIDs directly through
  `SbieDll`'s `SbieApi_EnumProcessEx` + `TerminateProcess`, re-checks until the
  box is empty, and reports the surviving PIDs instead of pretending success.

### The real root cause: elevation

- **An elevated launcher breaks Start.exe.** When the launcher runs with
  administrator rights, Sandboxie's `Start.exe` hangs in a single-threaded
  wait and the sandbox never starts; the same call from an unelevated process
  returns in about a second. The `NEED_ADMIN` gate, the UAC relaunch and the
  `<AdminRestartDialog>` are gone. The launcher now runs unelevated, as it
  should, and the first box creation is the only place that asks for
  administrator rights.
- **File logging.** Release builds are `windows_subsystem = "windows"`, so
  every `tracing` line went nowhere and field problems were undiagnosable.
  Logs now go to `%LOCALAPPDATA%\io.kilocode.steamshadow\launcher.log` (4 MB
  rotation).

### First run from zero

- **Sandboxie installer ships with the build.** `download::find_bundled_installer`
  looks for `Sandboxie-Plus-x64-*.exe` next to the launcher (and in `vendor/`,
  `sandboxie/`, `resources/`), and installs it without touching the network.
  `npm run portable` (scripts/make-portable.ps1) builds and stages the launcher
  + installer + SHA256SUMS into `dist-portable/`.
- **GitHub mirrors.** When the installer is not bundled, API and asset
  downloads fall back through `ghfast.top`, `gh-proxy.com`, `ghproxy.net` and
  `mirror.ghproxy.com`. Truncated downloads (a proxy dying mid-stream with
  HTTP 200) are rejected instead of handing a broken .exe to the installer.
- **First-run wizard explains the prerequisites:** Sandboxie is required for
  sandbox mode, and the launcher must not be started as administrator. Status
  of the Sandboxie installation is shown with an inline install button.
- **The launcher never has to be started as administrator.** Creating a box
  still needs admin once, so `launch_in_box` now runs a one-shot elevated copy
  of itself (`--create-box=<login>`) through a UAC prompt; that helper only
  writes `Sandboxie.ini` and never spawns `Start.exe`. Previously an unelevated
  launcher dead-ended with "not configured yet".
- **Language follows the OS.** `default_lang()` used to hardcode `"ru"`. It now
  reads `GetUserDefaultLocaleName()` and maps `zh*` → Chinese, `ru*` → Russian,
  everything else → English.

### 中文 / Chinese

- **简体中文界面.** Full `zh` dictionary (`src/i18n.zh.ts`), language switch in
  the sidebar (中文 / RU / EN), system-language default. `tests/i18n.test.mjs`
  enforces key parity, non-empty strings, placeholder agreement and that the
  Chinese dictionary is actually Chinese.

### UI fixes

- **The 中文 button no longer wraps into two vertical glyphs.** `theme.css`
  loads after `styles.css` and overrode the toggle with `flex: 0`, which
  collapsed the button below its text width. It now uses `flex: 0 0 auto`,
  `min-width: 34px` and `white-space: nowrap`.
- **CJK font fallback.** The bundled Departure Mono pixel font has no Han
  glyphs; the stack now falls back to Microsoft YaHei UI / PingFang SC /
  Noto Sans SC instead of rendering tofu boxes.
- **Self-update points at the fork** (`liushengliuyun/steam-shadow-launcher`).
  Upstream stopped publishing at v0.2.5, so a build pointing there would never
  see an update.

## v0.2.5 — 2026-09-20

Обновление относительно опубликованной v0.2.3 включает исправления Steam/Sandboxie, работу с подтверждениями и новый компактный интерфейс.

### Интерфейс

- Компактные плитки аккаунтов с аватаром, Steam Guard, таймером и копированием кода, последним запуском, числом запусков, избранным и состоянием Sandbox.
- Тёмная тема с зелёным акцентом, локальный пиксельный Departure Mono, полупрозрачные поверхности и плавные фоновые частицы.
- Настройки плотности стекла, яркости частиц и анимации сохраняются. Учитывается системное уменьшение движения; фон приостанавливается в скрытом окне.
- Поиск и режим списка, изменяемый размер окна, управление диалогами с клавиатуры. Меню и диалоги не обрезаются стеклянными плитками.
- Общая очередь подтверждений с фильтром по аккаунту. Переход из плитки открывает очередь выбранного аккаунта.
- Изображения продаж и раскрываемый состав обмена: предметы, количество, обе стороны и SteamID участника. Недоступные изображения имеют заглушку; источники ограничены публичными CDN Steam.

### Steam Guard и подтверждения

- Обновление access token и однократный повтор запросов при потере сессии; восстановление отсутствующего SessionID. Временная сетевая ошибка не требует повторного входа.
- Сохранение пароля после успешного входа через Windows DPAPI текущего пользователя. Пароль хранится отдельно от `.maFile`, не экспортируется и удаляется через «Забыть сохранённый пароль».
- Автоматическая отправка доступного Steam Guard при входе. Восстановление сессии сохранённым паролем, проверка SteamID, паузы между попытками и ручной вход при дополнительной проверке Steam.
- Автоподтверждение исходящих трейдов проверяет `is_our_offer`; отказ Steam и невозможность проверки не считаются успехом. Типы подтверждений исправлены.
- «Проверить сейчас» работает при выключенном фоновом опросе и не запускает автоподтверждение.
- Исправлены срок отображения и копирование OTP, параллельные запросы входа и поздние ответы после отмены, блокировки или смены workspace.
- Секреты нового аутентификатора сохраняются до активации. Незавершённый мастер можно продолжить после перезапуска; повторы активации ограничены.

### Sandbox, хранилище и бэкапы

- Исправлена SBIE1411: отсутствующие шаблоны удаляются из секций `SteamShadow_*`, новые ссылки добавляются только для установленных шаблонов.
- Выбор `Sandboxie.ini` соответствует порядку драйвера. Сохраняются кодировка, комментарии и пользовательские настройки; перед изменениями создаётся резервная копия.
- Конфиги Steam и AutoLoginUser готовятся внутри выбранной песочницы. Остановка ограничена нужным экземпляром, устранены коллизии имён песочниц.
- До 10 точек восстановления с `loginusers.vdf` и `AutoLoginUser` вместе. Соседние одинаковые состояния не дублируются; старые парные бэкапы преобразуются, служебные `PATCHED` очищаются.
- Исправлены перенос workspace, проверка соответствия аккаунтов, смена мастер-пароля с восстановлением после сбоя, работа закрытого хранилища и восстановление повреждённых настроек.
- Исправлены выбор аккаунтов в импорте и запуск игр через общие проверки.

Подробности: [исправления после ревью](docs/review-2026-09-19/FIXES.md), [изображения предметов](docs/review-2026-09-19/DESIGN-UPDATE.md), [интерфейс v0.2.5](docs/review-2026-09-19/FLUENT-IMPLEMENTATION.md). Эти документы описывают внутренние этапы работы; отдельного релиза v0.2.4 не было.

## v0.2.3 — 2026-05-13

- Импорт `.maFile` принимает SteamID и server_time как числа или JSON-строки.

## v0.2.2 — 2026-05-07

- Импорт `.maFile` допускает `Session: null`.
- Добавлено отображение состояния сессии Steam Guard.

## v0.2.1 — Auto-updater

### Added

- **Проверка обновлений при старте.** Через ~4 с после запуска лаунчер тихо спрашивает GitHub Releases о последней версии. Если доступна новее — показывается модалка с release-notes и кнопками «Обновить» / «Позже».
- **Обновление в один клик.** По «Обновить» свежий `*-portable.exe` скачивается рядом с текущим, старый бинарь переименовывается в `*.old`, новый занимает его место, затем детач-скрипт (`%TEMP%\ssl-update-*.cmd`) ждёт завершения процесса, чистит `.old` и заново запускает лаунчер. Юзеру не надо ничего перетаскивать.
- Ссылка «На GitHub» в модалке — открывает страницу релиза.

### Notes

- Обновление работает только для портативной сборки (скачивает asset c именем, содержащим `portable` и заканчивающимся на `.exe`).
- Проверка best-effort: офлайн / rate-limit / отсутствие asset'а не ломают загрузку лаунчера.
- Никаких скрытых автообновлений без явного подтверждения.

## v0.2.0 — Steam Desktop Authenticator

Лаунчер теперь умеет работать со Steam Guard сам, без мобильного приложения.

### Added

- **Steam Guard TOTP** рядом с каждой карточкой аккаунта, который привязан к лаунчеру.
- **Импорт `.maFile`** из SDA / steamguard-cli. Поддерживается и plain, и encrypted (PBKDF2 + AES-CBC, SDA-совместимый формат).
- **Экспорт `.maFile`** обратно.
- **Мастер привязки нового Steam Guard** (13 фаз): login → diagnose (QueryStatus + PhoneStatus) → phone / email-Guard путь → activation → revocation-code → persist. Работает и для аккаунтов без привязанного телефона (email-Guard, `validate_sms_code=1` с активационным кодом из письма).
- **Список подтверждений** (trades / market / phone / login) с allow/reject и bulk-операциями.
- **Фоновый поллер подтверждений** с настраиваемым интервалом. Умеет авто-подтверждать только исходящие трейды (`creator_id == our steam_id`) и любые market-листинги.
- **Мастер-пароль** для всех `.maFile` в workspace — Argon2id (64 MiB, t=3, p=1) + AES-256-GCM. Ключ живёт только в памяти до `lock`.
- **Отвязка аутентификатора** через revocation-код прямо из UI.
- Вкладки `Accounts / Authenticator` в сайдбаре.
- RU/EN локализация всех новых строк.

### Changed

- Сайдбар перерисован: табы теперь стекаются вертикально с левой полосой-индикатором активной вкладки (pixel-шрифт не умещал два таба в grid 1fr/1fr).
- Destructive-confirm диалоги (remove account, remove authenticator, disable master password) — type-to-confirm с 600 мс grace и авто-фокусом на Cancel.
- Confirm-диалоги перекрывают обычные модалки (z-index 210 через `:has()`).

### Fixed

- `BeginAuthSessionViaCredentials/v1` теперь отправляет `input_json` вместо `input_protobuf_encoded` (Steam отклонял protobuf для web-login).
- `submit_code` корректно читает `x-eresult`-заголовок (Steam отвечает HTTP 200 даже на неверный Guard-код, настоящий статус только в header).
- Константы `EAuthSessionGuardType` приведены в соответствие со Steam (EmailCode=2, DeviceCode=3, DeviceConfirmation=4, EmailConfirmation=5, MachineToken=6).
- Email-Guard детектится через `allowed_confirmations` из login-шага (`QueryStatus` не различает «нет Guard» и «email Guard on» — оба возвращают `state=0`).
- `access_token` автоматически обновляется через `refresh_token` при HTTP 401 во всех authed-запросах модуля add (раньше recovery был только в `diagnose`).
- **Защита от потери ключей**: после `AddAuthenticator/v1` партиальный `.maFile` с `fully_enrolled=false` пишется на диск немедленно, до показа revocation-UI. Если окно закроется — секреты не потеряются.
- `FinalizeAddAuthenticator/v1` для email-Guard аккаунтов теперь требует `validate_sms_code=1` с кодом из письма (пробовать «без SMS» бесполезно, Steam всё равно отвергает).
- Поллер: per-login экспоненциальный backoff (15 → 300 с), полу-привязанные аккаунты (`fully_enrolled=false`) пропускаются.
- `diagnose` троттлится на 2 с — UI дёргает её по несколько раз подряд на каждый phase change.
- `LoginFlowModal`: поле Guard-кода сбрасывается при возврате в фазу `code` (Steam отверг старый код).
- TitleBar close prompts при активном wizard-е.
- Warning-checkbox при включении master-password («восстановить нельзя»).
- Status-body в логах `diagnose` обрезается до 200 символов.

### Security

- `shared_secret`, `identity_secret`, `refresh_token` не попадают в логи ни на одном этапе.
- `revocation_code` показывается в UI ровно один раз, после чего живёт только в `.maFile` на диске (в шифрованном виде, если мастер-пароль включён).
- Все секреты держатся в Rust-процессе и никогда не отправляются на JS-слой в plaintext, кроме revocation-кода на этапе «покажи юзеру один раз».

### Notes

- Clean-room реализация протокола Steam Mobile Authenticator. Код SDA и steamguard-cli (оба GPL-3.0) не копировался — использовались только публичные описания endpoint'ов.

---

## v0.1.0 — Initial release

- SWITCH mode — account switching via `loginusers.vdf` + registry.
- SANDBOX mode — parallel Steam clients via Sandboxie-Plus.
- Game picker, per-account shortcuts, favorites, launch counters.
- Backups & Revert last switch.
- Portable + NSIS installer builds.
