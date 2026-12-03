# 从零开始使用 / From zero

本目录（构建产物 `dist-portable/`）是**可直接分发**的成品目录。把这个文件夹整个复制给别人，对方不需要装 Node、Rust、Git，也不需要能访问 GitHub。

This folder is self-contained: copy it anywhere and the recipient needs no Node, Rust, Git, or GitHub access.

## 里面是什么

| 文件 | 作用 |
|---|---|
| `SteamShadowLauncher-v<版本>-x64-portable.exe` | 启动器本体，绿色免安装 |
| `Sandboxie-Plus-x64-*.exe` | Sandboxie 安装程序，**必须和启动器放在同一个文件夹**，程序会自动找到它离线安装 |
| `SHA256SUMS.txt` | 校验值 |

## 第一次使用（按顺序）

1. **双击** `SteamShadowLauncher-v<版本>-x64-portable.exe` 启动。
   **不要**右键「以管理员身份运行」。以管理员身份启动会让 Sandboxie 的 `Start.exe` 卡死，沙箱永远起不来 —— 这是这套工具最大的坑。
2. 首次向导第一页会显示 Sandboxie 状态。没装就点「立即安装 Sandboxie」；安装程序会自己弹 UAC，装完**用普通方式**重启启动器。
3. 选择工作区目录（存放各账号的影子数据）。
4. 导入本机 Steam 已保存的账号，或手动添加。
5. 选模式：
   - **切换**：关掉当前 Steam，换账号重启。只能同时玩一个号，但不需要 Sandboxie。
   - **沙箱**：在 Sandboxie 里再开一个 Steam，可同时双开。第一次创建沙箱时会**单独弹一次 UAC**，之后就再也不用了。

## 语言

首次启动按系统语言自动选择（中文 / English / Русский），侧边栏底部可随时切换。

## 游戏在哪

影子账号**不复制游戏**，直接共用你主 Steam 的库（包括 `E:\SteamLibrary` 这类其他盘）。只有账号配置和缓存进沙箱，每个沙箱通常几百 MB。

## 出问题看哪里

日志：`%LOCALAPPDATA%\io.kilocode.steamshadow\launcher.log`

`Stop` 报错、`Launch` 无反应之类的问题，日志里都有明确原因。
