# Steam Shadow Launcher

Steam account switcher, parallel launcher and desktop authenticator for Windows.

[![License: MIT](https://img.shields.io/badge/license-MIT-66edb7)](LICENSE)
![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-242d29)
![Source version](https://img.shields.io/badge/source-v0.3.2-242d29)
[![Built with Tauri](https://img.shields.io/badge/Tauri-2-242d29)](https://tauri.app)

**Русский** · [English](#english) · [简体中文](#简体中文) · [Releases](https://github.com/liushengliuyun/steam-shadow-launcher/releases)

Компактные плитки аккаунтов, Steam Guard и запуск Steam в одном окне. Тёмный интерфейс с зелёными акцентами, пиксельным шрифтом, полупрозрачными панелями и плавными частицами на фоне.

## Скриншоты v0.2.5 (интерфейс без изменений)

Текущий интерфейс приложения с демонстрационными аккаунтами и операциями. Коды и идентификаторы на снимках вымышлены.

![Аккаунты: аватары, 2FA, последний запуск и работающая песочница](docs/screenshots/accounts-v025.jpg)

![Подтверждения: продажа с изображением и предметы обеих сторон обмена](docs/screenshots/confirmations-v025.jpg)

<details>
<summary>Настройки оформления</summary>

![Настройки плотности стекла, частиц и анимации](docs/screenshots/settings-v025.jpg)

</details>

## Возможности

- **Аккаунты и 2FA рядом.** Аватар, код с таймером и копированием, последний запуск, число запусков, избранное и состояние сессии внутри плитки. Есть поиск и режим списка.
- **Switch.** Переключение основного Steam на выбранный аккаунт с использованием сохранённой авторизации.
- **Sandbox.** Дополнительные клиенты Steam через Sandboxie-Plus, состояние песочниц и остановка выбранного клиента. Установка Sandboxie доступна из приложения.
- **Игры и ярлыки.** Запуск установленной игры с выбранного аккаунта, обложки из кэша Steam и создание ярлыка аккаунта.
- **Steam Guard.** Импорт и экспорт `.maFile`, локальная генерация кодов, мастер привязки нового аутентификатора и продолжение незавершённой привязки.
- **Подтверждения.** Общая очередь продаж и обменов, фильтр по аккаунту, изображения предметов, раскрываемые списки «Вы отдаёте / Вы получаете», подтверждение или отклонение выбранных операций.
- **Восстановление сессии.** Обновление токена; при необходимости — вход с сохранённым паролем и автоматическая отправка Steam Guard. Если Steam требует дополнительную проверку, приложение предлагает ручной вход.
- **Фоновый опрос.** Настраиваемый интервал и отдельные переключатели автоподтверждения исходящих обменов и продаж. Автоподтверждение по умолчанию выключено.
- **Оформление.** Плотность стекла, яркость частиц и анимация настраиваются. Размер окна можно менять; интерфейс на русском, английском и китайском; язык по умолчанию — системный.
- **Восстановление после переключения.** Согласованные бэкапы Steam, откат последнего переключения и обслуживание папки `backups`.

## Установка и первый запуск

Готовые сборки находятся в [Releases](https://github.com/liushengliuyun/steam-shadow-launcher/releases). Скачайте `SteamShadowLauncher-v<version>-x64-portable.exe`; контрольные суммы публикуются в `SHA256SUMS.txt`.

**Актуальная версия — [v0.3.2](https://github.com/liushengliuyun/steam-shadow-launcher/releases/tag/v0.3.2). [Скачать portable для Windows x64](https://github.com/liushengliuyun/steam-shadow-launcher/releases/download/v0.3.2/SteamShadowLauncher-v0.3.2-x64-portable.exe).** Установщик Sandboxie-Plus идёт в комплекте. Скриншоты выше сделаны на v0.2.5 — интерфейс с тех пор не менялся, кроме переключателя языка.

1. Запустите приложение и выберите папку данных (workspace).
2. Импортируйте аккаунты, сохранённые в локальном Steam, или добавьте аккаунт вручную. Если Steam больше не принимает сохранённую сессию, потребуется повторный вход.
3. Выберите **Switch** для переключения основного Steam или **Sandbox** для параллельного запуска. Для Sandbox приложение предложит установить Sandboxie-Plus (официальный установщик идёт в комплекте со сборкой).
4. Для 2FA импортируйте `.maFile` или откройте мастер в разделе **Steam Guard**. Привязка может потребовать проверку почты или телефона со стороны Steam.

Portable-сборка не требует установки лаунчера. Настройки хранятся в `%APPDATA%\SteamShadowLauncher\`, данные аккаунтов — в выбранной папке workspace.

> **Не запускайте лаунчер от имени администратора.** Запущенный с повышенными правами `Start.exe` из Sandboxie зависает, и песочница не стартует; обычный запуск двойным щелчком работает за секунды. Права администратора нужны только один раз — при установке Sandboxie (запрос UAC выдаёт сам установщик) и при создании песочницы.

### Switch и Sandbox

| | Switch | Sandbox |
|---|---|---|
| Основной Steam | Завершается и запускается с выбранным аккаунтом | Продолжает работать |
| Несколько клиентов одновременно | Нет | Да |
| Уже установленные игры | Используются напрямую | Доступны через общую библиотеку Steam |
| Права администратора | Не требуются | Требуются |
| Дополнительная зависимость | Нет | Sandboxie-Plus |

Совместимость игры с Sandbox зависит от её защиты и античита. Лаунчер не снимает ограничения Steam или самой игры.

## Пароли, секреты и бэкапы

- **Мастер-пароль** шифрует хранилище `.maFile` с помощью Argon2id и AES-256-GCM. Без включённого мастер-пароля файлы хранятся открыто. Закрытое хранилище нужно разблокировать перед работой с 2FA и подтверждениями.
- **«Запомнить пароль»** доступно при входе в Authenticator. После успешного входа пароль сохраняется отдельно от `.maFile`, под защитой Windows DPAPI текущего пользователя. Он используется для входа в Steam, не включается в экспорт `.maFile` и удаляется кнопкой **«Забыть сохранённый пароль»**. Переноса workspace недостаточно для переноса такого пароля на другой компьютер или профиль Windows.
- **Автовход** сначала пытается обновить токен. Сохранённый пароль и доступные секреты Steam Guard позволяют повторить вход автоматически; неверный пароль или дополнительная проверка Steam приостанавливают этот процесс.
- **Удаление аутентификатора из лаунчера** удаляет его локальную копию. Для отключения Steam Guard на аккаунте используйте Steam. Сохраните код восстановления и резервную копию `.maFile` в надёжном месте.
- **`<workspace>/backups/`** хранит `loginusers.vdf` и `AutoLoginUser` вместе в точке восстановления. Сохраняются до 10 последних точек; повтор текущего состояния не создаёт новую копию. Старые парные бэкапы преобразуются, лишние служебные файлы очищаются. Непарные и посторонние файлы сохраняются.
- В **Настройках** доступны откат последнего переключения и **«Упорядочить backups»**.

## Сборка из исходников

Нужны Windows 10/11 x64, Node.js 20+, [Rust stable](https://rustup.rs/) и MSVC Build Tools с компонентом **Desktop development with C++**.

```powershell
git clone https://github.com/liushengliuyun/steam-shadow-launcher.git
cd steam-shadow-launcher
npm ci
npm run tauri build -- --no-bundle
```

Исполняемый файл: `src-tauri/target/release/steam-shadow-launcher.exe`.

Для установщиков выполните `npm run tauri build`; они появятся в `src-tauri/target/release/bundle/`. Режим разработки: `npm run tauri dev`.

### Проверки

```powershell
npm test
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml -- --test-threads=1
```

Для просмотра собранного интерфейса с искусственными ответами Tauri:

```powershell
npm run build
python tests/ui/serve.py
```

Откройте `http://127.0.0.1:18743/showcase.html`. Этот стенд используется для скриншотов, не обращается к локальным аккаунтам и не выполняет операции в Steam. Изображения предметов загружаются с публичного CDN Steam. [Как обновить снимки](docs/screenshots/README.md).

История исправлений и проверок: [ревью и исправления](docs/review-2026-09-19/FIXES.md), [интерфейс v0.2.5](docs/review-2026-09-19/FLUENT-IMPLEMENTATION.md). Реальные сделки и совместимость всех игр с Sandboxie не входят в автоматические тесты. Заметки по устранению неполадок (диалог 1752 в песочнице, правка Sandboxie.ini, нюансы сборки, поиск локального прокси): [docs/TROUBLESHOOTING-zh.md](docs/TROUBLESHOOTING-zh.md).

## Благодарности и лицензия

- [Sandboxie-Plus](https://sandboxie-plus.com/) — внешний компонент для песочниц, GPLv3.
- [Tauri 2](https://tauri.app), [React](https://react.dev), [Vite](https://vite.dev), [Zustand](https://github.com/pmndrs/zustand).
- [Departure Mono](https://departuremono.com/) — пиксельный шрифт Helena Zhang, [SIL Open Font License](src/assets/DepartureMono-LICENSE.txt). Включён локально, без загрузки из Google Fonts.
- [Steam Desktop Authenticator](https://github.com/Jessecar96/SteamDesktopAuthenticator) и [steamguard-cli](https://github.com/dyc3/steamguard-cli) — материалы о протоколе Steam Mobile Authenticator.

Лицензия лаунчера — [MIT](LICENSE). Независимый проект, не связанный с Valve.

---

## English

Steam Shadow Launcher combines Steam account switching, parallel clients via Sandboxie-Plus and a desktop Steam Guard authenticator. Compact account tiles keep avatars, 2FA codes and launch history together. The dark interface uses green accents, a bundled pixel font, translucent panels and adjustable background particles.

### Current version and screenshots

The current release is **[v0.3.2](https://github.com/liushengliuyun/steam-shadow-launcher/releases/tag/v0.3.2)**. **[Download the Windows x64 portable build](https://github.com/liushengliuyun/steam-shadow-launcher/releases/download/v0.3.2/SteamShadowLauncher-v0.3.2-x64-portable.exe).** The Sandboxie-Plus installer ships with it. The screenshots above were taken on v0.2.5 — the UI is unchanged since, apart from the language switch; all accounts, codes and operations in them are synthetic.

- [Accounts and inline 2FA](docs/screenshots/accounts-v025.jpg)
- [Market confirmations and both sides of a trade](docs/screenshots/confirmations-v025.jpg)
- [Appearance settings](docs/screenshots/settings-v025.jpg)

### Features

- **Switch / Sandbox:** switch the main Steam client or run additional clients through Sandboxie-Plus. Reuse installed games, launch a game directly and create account shortcuts.
- **Compact account tiles:** avatars, 2FA code and timer, copy action, last launch, launch count, favorites, session state and sandbox controls. Search and list view are available.
- **Steam Guard:** `.maFile` import/export, locally generated codes, enrollment wizard and recovery of unfinished enrollment.
- **Confirmations:** a shared queue with account filtering, item images, expandable give/receive lists and bulk approval or rejection.
- **Session recovery:** refresh the token first, then use an optionally saved password and Steam Guard to sign in again. Additional Steam challenges require manual input.
- **Background polling:** adjustable interval and separate auto-confirm options for outgoing trades and market listings. Auto-confirm is off by default.
- **Appearance:** adjustable glass density, particle brightness and motion; resizable window; Chinese, English and Russian UI, defaulting to the system language.
- **Backups:** paired Steam restore points, rollback and cleanup of legacy backup files.

### Install and start

Download `SteamShadowLauncher-v<version>-x64-portable.exe` from [Releases](https://github.com/liushengliuyun/steam-shadow-launcher/releases). Checksums are provided in `SHA256SUMS.txt`.

Choose a workspace, then import accounts saved in the local Steam client or add an account manually. Steam may ask you to sign in again if its saved authorization has expired. Select **Switch** to restart the main client under another account, or **Sandbox** to launch an additional client. Sandbox requires Sandboxie-Plus — the official installer ships next to the portable build, so the app installs it without a download. Some games and anti-cheat systems do not support sandboxed execution. Troubleshooting notes (the sandbox 1752 dialog, manual Sandboxie.ini edits, build gotchas, finding a local proxy): [docs/TROUBLESHOOTING-zh.md](docs/TROUBLESHOOTING-zh.md).

Import a `.maFile` or use the **Steam Guard** enrollment wizard for 2FA. Steam may require email or phone verification during enrollment.

The portable launcher stores settings in `%APPDATA%\SteamShadowLauncher\` and account data in your chosen workspace.

> **Do not run the launcher as administrator.** An elevated launcher makes Sandboxie's `Start.exe` hang, and the sandbox never starts; a normal double-click launch takes seconds. Administrator rights are needed only once — for installing Sandboxie (the installer raises its own UAC prompt) and for creating a sandbox.

### Data and recovery

The optional master password encrypts `.maFile` storage with Argon2id and AES-256-GCM. Without it, these files remain unencrypted. Unlock the vault before generating codes, recovering sessions or handling confirmations.

An optionally remembered Steam password is saved only after successful authentication, separately from `.maFile`, protected by Windows DPAPI for the current user. It is excluded from `.maFile` exports and can be removed with **Forget saved password**. Moving the workspace alone does not transfer that password to another Windows profile or computer.

Removing an authenticator from the launcher removes its local copy; disabling Steam Guard on the account must be done in Steam. Keep your recovery code and a backup of the `.maFile` safe.

`<workspace>/backups/` retains up to 10 restore points, each containing `loginusers.vdf` and `AutoLoginUser`. Repeated identical states are skipped. Legacy pairs are migrated; unpaired and unrelated files are preserved. Rollback and cleanup are available in Settings.

### Dependencies

**If you are just using the app, you need none of this.** The portable build in Releases bundles everything, including the Sandboxie installer. Dependencies are only needed to build from source.

**1. Node.js 20+** — https://nodejs.org/en/download (Windows Installer, x64). Verify with `node -v`.

**2. Rust stable** — https://rustup.rs/ (run `rustup-init.exe`, choose the standard installation). If `static.rust-lang.org` is slow or blocked, point rustup at a mirror before installing:

```powershell
$env:RUSTUP_DIST_SERVER = "https://mirrors.ustc.edu.cn/rust-static"
$env:RUSTUP_UPDATE_ROOT = "https://mirrors.ustc.edu.cn/rust-static/rustup"
.\rustup-init.exe
```

If USTC is down, TUNA works too:

```powershell
$env:RUSTUP_DIST_SERVER = "https://mirrors.tuna.tsinghua.edu.cn/rustup"
$env:RUSTUP_UPDATE_ROOT = "https://mirrors.tuna.tsinghua.edu.cn/rustup/rustup"
.\rustup-init.exe
```

Then create `%USERPROFILE%\.cargo\config.toml` so cargo uses a crate mirror:

```toml
[source.crates-io]
replace-with = 'rsproxy-sparse'

[source.rsproxy-sparse]
registry = "sparse+https://rsproxy.cn/index/"

[net]
git-fetch-with-cli = true
```

Verify with `rustc --version` (1.70 or newer).

**3. MSVC C++ build tools** — https://visualstudio.microsoft.com/downloads/ (Community 2022). The **Desktop development with C++** workload is required; a default VS install is not enough and fails with `link.exe not found`. The standalone *Build Tools for Visual Studio* (bottom of the same page) works too and is much smaller.

Verify:
```powershell
& "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" `
  -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 `
  -property displayName
```

Before `npm ci`, switch the registry if npmjs.org is slow:

```powershell
npm config set registry https://registry.npmmirror.com
```

### Build and verify

Requirements: Windows 10/11 x64, Node.js 20+, Rust stable and MSVC Build Tools with **Desktop development with C++**.

```powershell
git clone https://github.com/liushengliuyun/steam-shadow-launcher.git
cd steam-shadow-launcher
npm ci
npm run tauri build -- --no-bundle
```

Binary: `src-tauri/target/release/steam-shadow-launcher.exe`. Use `npm run tauri build` for installers in `src-tauri/target/release/bundle/`, or `npm run tauri dev` for development.

For a distributable portable drop-in (launcher + bundled Sandboxie installer + checksums) run `npm run portable`; the result lands in `dist-portable/`. Put `Sandboxie-Plus-x64-*.exe` in `vendor/` first if you already have it, otherwise the script downloads it.

Run `npm test`, `npm run build` and `cargo test --locked --manifest-path src-tauri/Cargo.toml -- --test-threads=1` for automated checks. Live trades and compatibility with every sandboxed game are not covered by these tests.

For the synthetic screenshot fixture, run `npm run build`, then `python tests/ui/serve.py`, and open `http://127.0.0.1:18743/showcase.html`. It does not access local Steam accounts or perform Steam operations; item images load from Steam's public CDN.

### Credits and license

Built with Tauri, React, Vite and Zustand; Sandboxie-Plus provides the external sandbox component. Departure Mono by Helena Zhang is bundled under the [SIL Open Font License](src/assets/DepartureMono-LICENSE.txt). SDA and steamguard-cli provide reference material on the authenticator protocol.

[MIT](LICENSE). An independent project, not affiliated with Valve.

---

## 简体中文

Steam Shadow Launcher 把 Steam 账号切换、Sandboxie-Plus 多开和桌面 Steam 令牌合到一个窗口里。深色界面配绿色点缀、自带像素字体、半透明面板和可调背景粒子。界面语言：简体中文 / English / Русский（首次启动按系统语言自动选择）。

> 只想直接用？见 [从零开始使用](docs/QUICKSTART-zh.md)：下载哪两个文件、哪些事不能做、界面上每个按钮干什么，一页讲完。
>
> 遇到问题先查 [踩坑与排查记录](docs/TROUBLESHOOTING-zh.md)：SteamService 1752 弹窗、手工改 Sandboxie.ini、构建与代理探测。

### 功能

- **切换 / 沙箱：** 切换主 Steam 客户端，或通过 Sandboxie-Plus 并行运行多个客户端。共用已安装的游戏，可直接启动某个游戏，也能为账号创建桌面快捷方式。
- **账号磁贴：** 头像、2FA 验证码与倒计时、一键复制、上次启动时间、启动次数、收藏、会话状态与沙箱控制。支持搜索和列表视图。
- **Steam 令牌：** `.maFile` 导入/导出、本地生成验证码、绑定向导，以及未完成绑定的续做。
- **确认：** 汇总所有账号的出售与交易，支持按账号筛选、物品图片、展开「你付出 / 你获得」、批量允许或拒绝。
- **会话恢复：** 先刷新令牌；失败时用可选保存的密码 + Steam 令牌重新登录。Steam 需要额外验证时，会提示手动输入。
- **后台轮询：** 可调间隔，交易确认与市场上架分别开关。自动确认默认关闭。
- **外观：** 可调毛玻璃浓度、粒子亮度与动画；窗口可缩放。
- **备份：** 成对的 Steam 还原点、撤销上次切换、旧备份清理。

### 安装与首次启动

从 [Releases](https://github.com/liushengliuyun/steam-shadow-launcher/releases) 下载 `SteamShadowLauncher-v<version>-x64-portable.exe`，校验值见 `SHA256SUMS.txt`。安装包目录里同时附带 `Sandboxie-Plus-x64-*.exe`，首次使用沙箱时可离线安装。

1. 双击启动（**不要**右键「以管理员身份运行」），选择工作区目录。
2. 导入本机 Steam 中保存的账号，或手动添加。若 Steam 不再接受保存的会话，需要重新登录。
3. 选 **切换** 换号重启主 Steam；选 **沙箱** 并行开第二个 Steam。沙箱模式需要 Sandboxie-Plus，程序会提示安装。
4. 要用 2FA，导入 `.maFile`，或在「Steam 令牌」里走绑定向导。Steam 可能要求邮箱或手机验证。

> **千万别用管理员身份运行本程序。** 以管理员身份启动时，Sandboxie 的 `Start.exe` 会卡死，沙箱永远起不来；普通双击只要几秒钟。管理员权限只在两处需要：安装 Sandboxie（安装程序自己弹 UAC）和首次创建沙箱。

### 数据与恢复

可选的主密码用 Argon2id + AES-256-GCM 加密 `.maFile`。不设主密码时这些文件保持明文。生成验证码、恢复会话、处理确认前需先解锁保险库。

勾选「记住密码」后，Steam 密码只在认证成功后保存，与 `.maFile` 分开存放，由当前 Windows 用户的 DPAPI 保护；导出 `.maFile` 时不含该密码，可用「忘记已保存的密码」删除。**仅移动工作区目录不会把密码带到另一个 Windows 账户或另一台电脑。**

从程序中移除令牌只删除本地副本；在 Steam 一侧停用 Steam Guard 需要到 Steam 操作。请妥善保管撤销码和 `.maFile` 备份。

`<工作区>/backups/` 最多保留 10 个还原点，每个包含 `loginusers.vdf` 与 `AutoLoginUser`；完全相同的状态会跳过。旧格式成对备份会自动迁移，未配对与无关文件原样保留。撤销与清理在设置中。

### 依赖软件怎么下载

**如果你是普通用户，什么都不用装。** Release 里的便携包已包含全部内容（含 Sandboxie 安装程序），只有下面这些情况才需要依赖：

| 你要做的事 | 需要什么 |
|---|---|
| 正常使用（切换 / 沙箱 / 2FA） | **无** —— 下载 Release 的两个文件即可 |
| 自己从源码编译 | Node.js、Rust、MSVC 生成工具（见下） |

#### 从源码编译的三样依赖

**1. Node.js 20+**

官网直连：https://nodejs.org/zh-cn/download —— 选 **Windows Installer (.msi) x64**，一路下一步。

国内镜像（官网下载慢时用）：https://npmmirror.com/mirrors/node/ —— 挑 `v20.x.x` 或 `v22.x.x` 目录，下载 `node-vX.X.X-x64.msi`。

装完在终端确认：`node -v` 应输出 `v20` 或更高。

**2. Rust stable**

官方安装器：https://rustup.rs/ —— 下载 `rustup-init.exe` 运行，按提示选 `1) Proceed with standard installation`。

安装器本身要访问 `static.rust-lang.org`，国内经常很慢或失败。这种情况先设镜像再装：

```powershell
# 装 rustup 前先设环境变量，让安装器走中科大镜像
$env:RUSTUP_DIST_SERVER = "https://mirrors.ustc.edu.cn/rust-static"
$env:RUSTUP_UPDATE_ROOT = "https://mirrors.ustc.edu.cn/rust-static/rustup"
.\rustup-init.exe
```

中科大镜像不通时换清华（两者都验证可用）：

```powershell
$env:RUSTUP_DIST_SERVER = "https://mirrors.tuna.tsinghua.edu.cn/rustup"
$env:RUSTUP_UPDATE_ROOT = "https://mirrors.tuna.tsinghua.edu.cn/rustup/rustup"
.\rustup-init.exe
```

装完把 crates 源也换成镜像（否则 `cargo build` 拉依赖会卡住）—— 新建 `%USERPROFILE%\.cargo\config.toml`：

```toml
[source.crates-io]
replace-with = 'rsproxy-sparse'

[source.rsproxy-sparse]
registry = "sparse+https://rsproxy.cn/index/"

[net]
git-fetch-with-cli = true
```

确认：`rustc --version` 应输出 `1.70` 或更高。

**3. MSVC 生成工具（「使用 C++ 的桌面开发」）**

下载 **Visual Studio Community 2022**：https://visualstudio.microsoft.com/zh-hans/downloads/

安装时**必须勾选**「使用 C++ 的桌面开发」（Desktop development with C++）工作负载 —— 只装默认的 VS 是不够的，缺 C++ 工具链会在编译时报 `link.exe not found`。

> 不想装完整 VS 也可以用独立的 **Build Tools for Visual Studio**（同一页面底部「所有下载」→「用于 Visual Studio 的生成工具」），体积小很多，勾选同一个 C++ 工作负载即可。

确认：
```powershell
& "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" `
  -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 `
  -property displayName
```
有输出（如 `Visual Studio Community 2022`）即为装好。

#### 编译前的一个准备

`npm ci` 要访问 npm registry，国内建议先切镜像（只是本地配置，随时可改回）：

```powershell
npm config set registry https://registry.npmmirror.com
```

### 从源码构建

需要 Windows 10/11 x64、Node.js 20+、Rust stable、安装了「使用 C++ 的桌面开发」的 MSVC 生成工具。

```powershell
git clone https://github.com/liushengliuyun/steam-shadow-launcher.git
cd steam-shadow-launcher
npm ci
npm run tauri build -- --no-bundle
```

二进制位于 `src-tauri/target/release/steam-shadow-launcher.exe`。要生成安装包用 `npm run tauri build`（输出在 `src-tauri/target/release/bundle/`），开发模式用 `npm run tauri dev`。

要发布可用的便携包（启动器 + 附带 Sandboxie 安装程序 + 校验值）运行 `npm run portable`，结果在 `dist-portable/`。如果手上已有安装程序，先放进 `vendor/`；否则脚本会自动下载。

自动检查：`npm test`、`npm run build`、`cargo test --locked --manifest-path src-tauri/Cargo.toml -- --test-threads=1`。真实交易和各款游戏的沙箱兼容性不在这些测试覆盖范围内。

### 致谢与许可

基于 Tauri、React、Vite 和 Zustand 构建；沙箱能力来自外部的 Sandboxie-Plus。Departure Mono 字体由 Helena Zhang 以 [SIL Open Font License](src/assets/DepartureMono-LICENSE.txt) 提供。SDA 与 steamguard-cli 提供了认证器协议的参考资料。

[MIT](LICENSE)。独立项目，与 Valve 无关。
