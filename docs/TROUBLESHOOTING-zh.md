# 踩坑与排查记录

来自 v0.3.2 修复过程的实测笔记：沙箱内 SteamService 弹窗、Sandboxie.ini 手工修改、构建与网络环境。按现象组织，每节：现象 → 根因 → 处理。

## 1. 游戏启动时弹 SteamService.exe 错误框（Win32 1752）

**现象**：沙箱内 Steam 的游戏启动时，弹出标题为 `C:\program files (x86)\steam\bin\SteamService.exe`、正文「服务器终结点无法运行操作。」的错误框，点掉后一切正常，但拖慢启动。只有部分游戏触发。

**根因**：旧版模板给每个 `[SteamShadow_*]` 段写入的 `OpenIpcPath=\RPC Control\steam*`。`OpenIpcPath` 的语义是「匹配的名字绕过沙盒虚拟化、直通真实内核对象命名空间」，而 `\RPC Control` 正是 RPC 端点（ALPC 端口）所在目录。沙盒内的 SteamService.exe 因此在真实命名空间做端点注册/连接，撞上宿主机正在运行的 Steam Client Service 已占用的端点名，失败码 Win32 **1752**（EPT_S_CANT_PERFORM_OP）。

- 触发条件：宿主机 Steam Client Service 在运行（多开场景必然在跑）。服务没装/没跑反而不会弹——所以「没装服务」不是原因，别去重装服务。
- 只有需要 Client Service 干活的游戏（DRM/服务校验类）才会把服务拉起来，所以表现为「有的游戏弹、有的不弹」。

**修复**（v0.3.2 起）：模板不再生成该规则；`isolate_steam` 在每次 ensure_box 时把旧沙箱遗留的这行自动删除——老沙箱下次启动时自动迁移，无需手工改。

**仍在用旧版时的手工迁移**：编辑 `C:\Windows\Sandboxie.ini`，删掉 `[SteamShadow_*]` 段里的 `OpenIpcPath=\RPC Control\steam*` 行（编辑注意事项见第 2 节），然后重启该沙箱的 Steam。

**诊断技巧**：

- 查错误码用 `net helpmsg 1752`。注意：.NET `Win32Exception.Message` 在 zh-CN 系统上也返回**英文**消息表文本，别用它按中文关键字扫错误码。
- 判断一个窗口是否在沙箱内：标题带 Sandboxie 的 `[#]` 标记。按「标题含 `[#]` 且含 `SteamService.exe`」就能精准识别这个弹窗（自动点窗看护就是这么做的）。
- `repair_templates()` 只校验 `Template=` 行（Steam/OpenBluetooth/SkipHook），不会把 OpenIpcPath 之类的箱级规则补回来，手工删行不会被它打架。

## 2. 手工改 Sandboxie.ini 的坑

- `C:\Windows\Sandboxie.ini` 是 **UTF-16LE 编码 + 仅管理员可写**。cmd 的 `for /f` 读不了，要用 PowerShell `Get-Content`（自动识别 BOM）；写入需要 UAC 提权（临时 ps1 + `Start-Process -Verb RunAs` 这条路实测可行）。
- 改完**不需要手动 reload**：Sandboxie 5.5+ 的 SbieSvc 和 SandMan 会监听文件变化自动重载。`Start.exe /reload` 在 5.74.1 实测退出码 1（别依赖）；`SbieIni.exe <box> <setting>` 查询语法实测 exit 1 无输出——验证改动直接读文件最可靠。
- 回滚用完整备份整文件还原，比逐行插回稳（`Copy-Item` 备份 + UAC 还原一条龙）。

## 3. Launcher 报「Start.exe exit=Some(1073807364)」红色错误框是误判

`1073807364` = `0x40010004` = `DBG_TERMINATE_PROCESS`。UI 用 `CREATE_NO_WINDOW` + 同步 `.output()` 调用 Start.exe：Start.exe 拉起 Steam 后以此码退出且无 stdout，被判定为启动失败。**Steam 其实已经启动了。** 判断成功与否看进程（`Get-Process steam`）或沙箱内 `console_log.txt`，不看弹窗。绕过 UI 可用 `Start.exe /box:<沙箱名> <Steam.exe 路径>` 直接启动。

## 4. 构建坑

- **Tauri2 + cargo test**：必须先 `npm run build` 生成 `dist/`，否则 `cargo test` / `cargo build` 死在 `generate_context!` 的 `frontendDist "../dist" doesn't exist`。清理过 dist 后再跑测试也一样。
- **管道会吃掉退出码**：`cargo test 2>&1 | tail` 这类写法，管道退出码是 `tail` 的——编译失败照样显示 exit 0。判断成败用 `$LASTEXITCODE`（PowerShell）或 `set -o pipefail`（bash）。
- **make-portable.ps1 查找 Sandboxie 安装包**只看 `vendor\` 和 Downloads **根目录**，子目录（比如 `Downloads\SteamMultibox\`）找不到——用 `-SandboxieInstaller <路径>` 显式指定。

## 5. 网络：找可用本地代理的笨办法

GitHub 直连时通时断；代理客户端明明在跑，但系统代理（注册表 `ProxyEnable`）经常是 0，注册表里记的 `ProxyServer` 端口还是过期的。与其猜端口，直接枚举本机回环监听端口逐个试：

```bash
for p in $(netstat -ano | grep -E "127\.0\.0\.1:[0-9]+ +0\.0\.0\.0:0 +LISTENING" | awk '{print $2}' | sed 's/127\.0\.0\.1://' | sort -u); do
  code=$(curl -s -m 5 -x http://127.0.0.1:$p -o /dev/null -w "%{http_code}" https://api.github.com/ 2>/dev/null)
  [ "$code" = "200" ] && echo "PROXY-OK $p"
done
```

npm / crates.io 直连一般可用；`git push`、`gh` 走探测到的端口：`export HTTPS_PROXY=http://127.0.0.1:<端口>`。
