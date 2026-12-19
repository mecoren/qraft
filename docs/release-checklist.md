# Qraft 发布前冒烟测试 Checklist

> 每次发布前必须完整执行本 Checklist,所有项打勾后才可发布到 GitHub Release。

## 1. 三平台手动冒烟测试

### 1.1 Windows(Windows 10/11 x64)

- [ ] 从 Release 下载 `Qraft_<版本>_x64-setup.exe`,双击安装
- [ ] 安装过程无报错,安装完成后桌面/开始菜单出现 Qraft 快捷方式
- [ ] 安装器向导各页面(欢迎页/右上角图标/任务栏)均显示 Qraft 项目图标,无 NSIS 默认占位图标
- [ ] 覆盖安装:在已装有旧版本 Qraft 的机器上直接运行新安装包,不出现「Uninstall before installing」选择页,直接覆盖安装且用户配置与历史数据保留
- [ ] 文件类型图标:对 json/md/csv/log/xml/yaml/toml/ini/js/ts/jsx/tsx/py/rs/go/java/c/cpp/sh/sql/vue/svelte/txt 等扩展名在「打开方式 → 始终使用」设为 Qraft 后,资源管理器中各类型文件显示与应用内一致的 material-icon-theme 图标(如 json 为橙色花括号、java 为红色咖啡杯),而非统一的应用图标
- [ ] 启动 Qraft,主窗口正常显示,标题为 `Qraft`,尺寸 1200×800
- [ ] 依次打开并验证 P0 工具:
  - [ ] `json_formatter`:粘贴 `{"a":1}` → 输出格式化后 JSON
  - [ ] `json_minifier`:粘贴格式化 JSON → 输出单行
  - [ ] `base64_codec`:输入 `hello` → 编码 `aGVsbG8=`,反向解码一致
  - [ ] `jwt_parser`:粘贴示例 JWT → 显示 header/payload 解析
  - [ ] `uuid_generator`:点击生成 → 输出 v4 UUID
  - [ ] `hash_calculator`:输入 `abc` → 输出 SHA-256 哈希
  - [ ] `timestamp_converter`:输入 `0` → 显示 1970-01-01 UTC
  - [ ] `color_converter`:输入 `#FF0000` → 显示 RGB/HSL
  - [ ] `regex_tester`:输入正则 `\d+` 与 `abc123` → 匹配 `123`
- [ ] 「检查更新」按钮可点击,显示「已是最新版本」
- [ ] 关闭窗口后任务管理器中无 Qraft 进程残留

### 1.2 macOS(macOS 11+ Intel 与 Apple Silicon 各一次)

- [ ] 从 Release 下载 `Qraft_0.1.0_universal.dmg`,挂载
- [ ] 拖动 Qraft.app 到 Applications 文件夹
- [ ] 首次启动右键打开 → 允许(Gatekeeper 提示 ad-hoc 签名)
- [ ] 主窗口正常显示,Universal Binary 在 Intel 与 Apple Silicon 均可运行
- [ ] 执行与 1.1 相同的 10 个 P0 工具验证
- [ ] 「检查更新」按钮功能正常
- [ ] 退出后 Dock 中无 Qraft 图标残留

### 1.3 Linux(Ubuntu 22.04 + Fedora 38 各一次)

- [ ] 从 Release 下载 `Qraft_0.1.0_amd64.AppImage`
- [ ] `chmod +x Qraft_0.1.0_amd64.AppImage && ./Qraft_0.1.0_amd64.AppImage`
- [ ] 主窗口正常显示
- [ ] 执行与 1.1 相同的 10 个 P0 工具验证
- [ ] 「检查更新」按钮功能正常
- [ ] 验证 deb 包安装:`sudo dpkg -i qraft_0.1.0_amd64.deb`,启动后功能一致

## 2. 自动更新端到端验证

- [ ] 在本机构建 v0.0.1 安装包,安装并运行
- [ ] 推送 v0.0.2 tag,等待 CI 构建完成
- [ ] 在 v0.0.1 应用中点击「检查更新」
- [ ] 显示「发现新版本 v0.0.2」对话框
- [ ] 点击「立即更新」,等待下载安装,应用自动重启
- [ ] 重启后版本号显示为 v0.0.2
- [ ] 验证 latest.json 在 Release assets 中可见

## 3. 性能验证(参考 PRD 19-roadmap.md §3.2 成功标准)

- [ ] Windows 冷启动/内存基线:`powershell -NoProfile -ExecutionPolicy Bypass -File scripts/perf-baseline.ps1 -ExePath "<安装产物>"`(需先退出已运行的 Qraft 实例,single-instance 会拦截第二个进程),数值回填 `docs/performance-baseline.md`
- [ ] Rust 基准无 >10% 退化:`cargo bench --bench json_formatter`,对比 `docs/performance-baseline.md`
- [ ] 冷启动时间 <500ms(用秒表或 `time ./Qraft` 测量,从启动到窗口可见)
- [ ] 空闲内存 <150MB(任务管理器/活动监视器查看 Qraft 进程 RSS)
- [ ] 10MB JSON 文件通过 `json_formatter` 处理 <500ms(用文件输入计时)
- [ ] 包体积 <30MB(三平台安装包大小,Windows .exe、macOS .dmg、Linux .AppImage)

## 4. 安全验证(参考 PRD 13-security.md)

- [ ] CSP 生效:DevTools Console 无 CSP 违规警告
- [ ] 零网络请求:用 Wireshark 或系统防火墙监控,启动 + 使用 10 个工具过程中,除 updater 主动检查外无任何外网请求
- [ ] 文件沙箱:尝试通过 UI 输入 `/etc/passwd` 或 `C:\Windows\System32\config\SAM` 路径,应被拒绝
- [ ] 剪贴板:「剪贴板智能检测」默认关闭;关闭态启动 + 使用 10 个工具过程中无任何剪贴板读取。开启后仅在窗口聚焦时本地探测(Ctrl+K 面板顶部给出建议),仍无网络上传
- [ ] 历史记录:历史文件位于应用专属目录(`directories::ProjectDirs`),不含其他应用数据
- [ ] `cargo audit` 无漏洞(见 CI audit job)
- [ ] `pnpm audit` 无 moderate 及以上漏洞(见 CI audit job)

## 5. 签名与公证状态(正式发布前)

### MVP 阶段(允许的占位)

- [ ] Tauri 更新签名:已启用(pubkey 已写入 tauri.conf.json)
- [ ] Windows Authenticode:未签名(用户首次运行会看到 SmartScreen 警告,需右键 → 属性 → 解除阻止)
- [ ] macOS 代码签名:ad-hoc 签名(`-`),用户首次运行需右键打开

### 正式发布所需证书(必须在 v1.0 前获取)

- [ ] Windows EV 代码签名证书(DigiCert / Sectigo),消除 SmartScreen 警告
- [ ] Apple Developer ID Application 证书($99/年 Apple Developer Program),用于 macOS 代码签名
- [ ] Apple App-Specific Password,用于 notarytool 公证
- [ ] Apple Team ID,配置到 CI Secret `APPLE_TEAM_ID`
- [ ] 公证流程在 CI 中自动化(见 `.github/workflows/release.yml` 的 `APPLE_*` 环境变量)

## 6. 版本与发布物料

- [ ] `apps/desktop-tauri/package.json`、根 `Cargo.toml` `[workspace.package]`、`apps/desktop-tauri/src-tauri/Cargo.toml`、`apps/desktop-tauri/src-tauri/tauri.conf.json`、`apps/desktop-gpui/Cargo.toml`、`apps/desktop-rune/Cargo.toml` 版本号一致(用 `scripts/bump-version.sh` 同步)
- [ ] CI 已配置 `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`(updater 签名产物 *.sig / latest.json 所需;本地构建无该变量时签名步骤报错属预期,setup 包在此之前已产出)
- [ ] `CHANGELOG.md` 已更新本次版本条目
- [ ] SBOM(`qraft-rust-sbom.json`、`qraft-npm-sbom.json`)已生成并附加到 Release
- [ ] `latest.json` 已自动由 tauri-action 生成并附加到 Release
- [ ] Release Notes 引用 CHANGELOG 链接
- [ ] Release 不再标记为 Draft
- [ ] Release 不标记为 Pre-release(若是稳定版)

## 7. 回滚预案(参考 PRD 14-build-and-distribution.md §6.3)

- [ ] 确认旧版本 latest.json 已备份(可用 GitHub Release 历史 tag 重新生成)
- [ ] 若发现严重 bug:将新版本 Release 标记为 Pre-release,重新发布旧 tag 触发 CI 重建 latest.json
- [ ] 在应用内通过「检查更新」可让用户回退到旧版本

## 8. Rune 便携版(实验壳,Windows x64)

完整流程见 `prd/rune-migration/04-release-process.md`;以下为发版前逐项勾选。

- [ ] 版本五处一致:`node scripts/check-rune-parity.mjs` 退出码 0
- [ ] 静态接线:`cd apps/desktop-rune && node scripts/release.mjs --check` 退出码 0
- [ ] 一键预检:`node scripts/release.mjs`(check.sh / 46 工具冒烟 ×2 / 对齐 / audit / `--locked` 构建 / 打包 / 独立复验 / 上传清单)
- [ ] 打包产物:`dist/Qraft-<ver>-Windows-Amd64-Rune-Portable.zip` + `.sha256`(由 release.mjs 生成)
- [ ] 安装器产物:`dist/Qraft-<ver>-Windows-Amd64-Rune-Setup.exe` + `.sha256`(NSIS currentUser,只写 HKCU;体积 ≤ `installerMb` 24MB)
- [ ] 安装器接线:`node apps/desktop-rune/scripts/check-rune-installer.mjs` 退出码 0(40 扩展名/ProgID/宏/HKCU 漂移)
- [ ] 对齐接线:`node scripts/check-rune-parity.mjs --release --write`(报告入库)
- [ ] 产物复验:`node scripts/verify-portable.mjs --require-clean` 退出码 0(SHA-256 / 条目 / VERSIONINFO / SBOM serial)
- [ ] 依赖清单:`dist/qraft-rune-sbom.cdx.json`(`bomFormat=CycloneDX`,组件数 = Cargo.lock 包数)
- [ ] 可复现元数据:`VERSION.txt` 与 SBOM 含 git HEAD、`rune-snapshot-sha256`、`rustc`
- [ ] 解压启动,执行 §1.1 的 10 个 P0 工具与编辑器/文档三件套冒烟
- [ ] 数据隔离:确认写入 `%APPDATA%\cn.wait.qraft.rune`,不改写 Tauri/GPUI 目录
- [ ] 关闭窗口后任务管理器无 `qraft-rune.exe` 残留
- [ ] 性能读数回填 `prd/rune-migration/13-round28-verification.md`(可见时间 / RSS / 空闲 CPU)
- [ ] Release 附 zip、Setup.exe、各自 `.sha256`、`qraft-rune-sbom.cdx.json` 与 `rune-release-manifest-v<ver>.json`;若为灰度,标记 Pre-release 并保留上一稳定版资产
- [ ] 安装/卸载冒烟:Setup.exe 安装 → 开始菜单启动 →「打开方式」出现 Qraft Rune(非默认) → 卸载后快捷方式/关联/卸载项清空,用户数据保留
- [ ] 回滚演练:`node scripts/verify-portable.mjs --history` 核验历史 zip + `.sha256`,删除本版资产不影响用户数据

## 多壳发布通道（P3-4）

- **默认通道**：Tauri 的 `vX.Y.Z` tag 创建 GitHub Release，`/releases/latest` 指向它；
  `latest.json` 只由 Tauri 矩阵任务生成，GPUI / Rune 资产**不进入**更新清单。
- **灰度通道**：tag 含 `-`（如 `v0.3.9-rc.1`）时 `tauri-action` 自动 `prerelease: true`，
  normalize 任务读取并保留该值，避免把灰度版顶到 `latest`。
- **GPUI / Rune 资产**：追加到同一个 Release（便携 zip / Setup / SBOM / 校验和），
  不单独创建 Release；这样版本号、校验和与回滚记录同源。若将来拆独立通道，
  需要新的 tag 命名空间与独立 `latest.json`，不在当前版本范围。
- **核对**：`grep -n "prerelease: \${{\\s*contains" .github/workflows/release.yml`；
  `grep -n "PRERELEASE=" .github/workflows/release.yml`；两项同时存在才允许发灰度。
