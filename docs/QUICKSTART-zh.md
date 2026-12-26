# 从零开始使用 Steam Shadow Launcher

一页讲完：下载哪两个文件、哪些事不能做、界面上每个按钮干什么。

---

## 一、下载与放置

从 [Releases](https://github.com/liushengliuyun/steam-shadow-launcher/releases) 下载这两个文件，**放进同一个文件夹**：

> 如果别人已经把整个文件夹给你了，或者你已经解压到本地，这步可以跳过 —— 确认下面这两个文件在同一个目录即可。

| 文件 | 作用 |
|---|---|
| `SteamShadowLauncher-v0.3.2-x64-portable.exe` | 启动器本体，绿色免安装 |
| `Sandboxie-Plus-x64-v1.19.1.exe` | 沙箱引擎安装程序。放在启动器旁边，程序会自动找到它，**离线**安装 |
| `SHA256SUMS.txt` | 校验值，可选 |

不需要装 Node、Rust、Git，也不需要能访问 GitHub。整个文件夹可以直接复制给别人。

---

## 二、最重要的一条

> ### 不要用「以管理员身份运行」
>
> 直接双击即可。以管理员身份启动会让 Sandboxie 的 `Start.exe` 卡死，沙箱永远起不来 —— 这是这套工具最深的坑。
>
> 需要管理员权限的只有两件事，程序会自己单独弹 UAC，各一次：
> 1. 安装 Sandboxie（安装程序自己申请）
> 2. 首次为某个账号创建沙箱

---

## 三、第一次使用

1. **双击**启动器。
2. 向导第 0 步显示 Sandboxie 状态。显示「未安装」就点「立即安装 Sandboxie」，装完**用普通方式**重启启动器。
3. 选择工作区目录 —— 各账号的影子数据（配置、缓存、会话）放这里。
4. 导入本机 Steam 已保存的账号，或手动「+ 添加」。
5. 进入主界面，开始用。

> 界面首次启动按系统语言自动选择（中文 / English / Русский），侧边栏底部随时可切换。
>
> 启动器每次启动会自动检查新版本（api.github.com 连不上时自动改走 gh-proxy.com / ghfast.top 镜像）。有新版本时会弹窗提示，弹窗里「立即更新」即可原地升级；下载会显示实时进度，并按发布页的 SHA256SUMS.txt 校验通过后才替换主程序。

---

## 四、界面怎么用

### 账号卡片

每个账号一张卡片，从上到下：

| 元素 | 含义 |
|---|---|
| 头像 + 名字 + `@登录名` | 账号身份。点进去可打开 Steam 个人资料 |
| **沙箱 / 就绪 / 未就绪** 绿点 | 该账号当前能不能正常启动 |
| `Sandbox 12m` / `Sandbox 1h5m` | 这个账号的沙箱正在运行，已运行 12 分钟 / 1 小时 5 分 |
| 上次启动 / 启动次数 | 使用记录 |
| **启动 / 停止** | 未运行时是「启动」；沙箱运行中变成「停止」 |
| **游戏** | 选一个已安装的游戏，直接用这个账号启动它 |
| **无令牌 / 添加 2FA** | 是否绑定了 Steam 令牌（桌面 2FA） |

右上角 `☆` 收藏、`⋯` 更多菜单（打开资料 / 库存 / 建桌面快捷方式 / 修复 / 删除）。

### 两种模式：切换 vs 沙箱

顶部这个开关决定「启动」按钮的行为：

| | **切换** | **沙箱** |
|---|---|---|
| 主 Steam | 关掉，换账号重启 | 保持不动 |
| 同时开几个号 | 只能 1 个 | 可以多个 |
| 需要 Sandboxie | 不需要 | 需要 |
| 适合场景 | 只想换号玩，省内存 | 大号小号同时在线 |

- **只想换号** → 选「切换」，不必装 Sandboxie。
- **要双开** → 选「沙箱」。第一次会弹一次 UAC 创建沙箱，之后不再需要。

### 2FA 与交易确认

左侧「Steam Guard」：

- 导入 `.maFile`（来自 SDA / steamguard-cli），或走绑定向导新建令牌
- 绑定后在卡片上直接看到倒计时验证码，点一下复制
- 「确认」页汇总所有账号的出售与交易，可筛选、可批量允许/拒绝

绑定向导可能需要邮箱或手机验证。**撤销码务必抄下来** —— 没有它，手机丢了就等于账号丢了。

---

## 五、游戏在哪，会不会占空间

**不会把游戏复制进沙箱。** 影子账号直接共用主 Steam 的库，包括 `E:\SteamLibrary` 这类其他盘。

只有账号配置和缓存在沙箱里，每个沙箱通常几百 MB。

> 如果你用的是 v0.3.0 之前的版本，且沙箱目录异常巨大，那是旧版 bug（外部库缺少 `OpenFilePath` 规则，Steam 往沙箱里重下了整个游戏）。v0.3.0 已修复。

---

## 六、出问题看哪里

**日志：** `%LOCALAPPDATA%\io.kilocode.steamshadow\launcher.log`

`停止` 没反应、`启动` 失败之类的问题，日志里都有明确原因。

| 现象 | 处理 |
|---|---|
| 点「启动」没反应 | 用普通方式（非管理员）重新启动本程序 |
| 沙箱起不来 | 确认 `SandMan.exe` 在托盘运行；没运行就启动它 |
| 游戏在沙箱里起不来 | EAC / BattlEye / Vanguard 等反作弊不支持沙箱，无解，用「切换」模式 |
| 想彻底卸载 | 删掉程序文件夹和工作区；Sandboxie 单独在控制面板卸载 |

---

## English summary

Download the two files into one folder, then double-click the launcher — **never** with "Run as administrator" (an elevated launcher makes Sandboxie's `Start.exe` hang and the sandbox never opens). The wizard installs Sandboxie offline from the bundled installer. Pick a workspace, import your accounts, then choose **Switch** (restart the main Steam under another account) or **Sandbox** (run a second Steam side by side). Games are shared with your main Steam library, never copied into the sandbox. Logs: `%LOCALAPPDATA%\io.kilocode.steamshadow\launcher.log`.
