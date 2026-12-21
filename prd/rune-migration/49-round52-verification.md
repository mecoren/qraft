# Rune 第 52 轮验收记录（UI / 功能对齐与长尾补齐）

> 2026-12-20 · 基线 `main @ 03009f00` · 分支 `feat/rune-round52-parity-exceed`
> 范围：`apps/desktop-rune`、`docs/three-shell-comparison.md`、`scripts/four-shell-scorecard.mjs`、账本与文档。
> 计划：`prd/rune-migration/48-round52-parity-exceed-plan.md`。

## 1. 结论

| 项 | 结果 |
| --- | --- |
| 主题与字体 | 7 档主题（System / Obsidian / Deep Sea / Twilight / Emerald Night / Daylight / Custom）；Custom 支持 `#RRGGBB`/`RRGGBB` + 12 个预设色块；Windows 字体注册表枚举（本机 371 个字体族）；5 档字号 0.875×–1.375×；5 档字重（300–700，相对常规全局偏移） |
| JSON 工具 | 数组表格支持排序列/升序降序/Markdown/CSV/TSV（CSV 引号转义）；JSON 历史支持固定置顶/取消/删除/二段确认清空，`prefs.json#jsonHistoryPinned` 兼容旧数据；JSON 文档标签支持右键激活/固定/重命名/关闭、固定星标、重命名条、脏内容关闭确认条 |
| 证书/公钥 | 输入支持 PEM / 原始 DER / HEX DER / Base64 DER；公钥解析新增 PKCS#8 / PKCS#1 / SEC1 私钥元数据（RSA/EC/Ed25519/Ed448、位数、SHA-256），不回显私钥材料；加密私钥明确报不支持 |
| 全局搜索 | 工具配置字段命中带 `ToolField` 锚点并滚动到 `config-field-*`；设置字段级命中带 `SettingsField` 锚点并打开设置滚动到对应 section/control |
| 文本比较 | 新增 `similarity`（similar 行级 ratio）、隐藏未变更行、Replace 行内差异范围高亮；状态栏显示相似度百分比 |
| 质量门禁 | `check.sh` ×2 全绿 **558 passed / 2 ignored**；`check-rune-parity --release --write` 23/23；installer / release `--check` 通过 |
| 截图矩阵 | 54 场景 ×1200×800 全部非空（135,704–590,222 B）；24 张窄宽（900×640/800×600 ×12）全部非空（106,689–305,684 B）；新增 `settings-font` / `settings-custom` 场景 |
| 四壳评分 | U1 Rune 5.5→10，UI 折算 22.20→24.00，总分 83.45→**85.25**；`four-shell-scorecard.mjs` 复算 Tauri 88.55 / Rune 85.25 / GPUI 82.20 / NSH 77.85 |

## 2. 逐节点提交

| 节点 | 提交 | 内容 |
| --- | --- | --- |
| N0 | `ec268d7e` | 第 52 轮计划与账本 |
| N1 | `4f3a28de` → merge `d96d083c` | 7 档主题、Custom 强调色、系统字体枚举、字号字重、设置 UI、场景 |
| N2 | `c5a2b905` → merge `dc8e1a85` | JSON 表格排序/CSV/TSV、历史固定/删除/清空、JSON 文档标签管理 |
| N3 | `13b0c6f9` → merge `cda96b17` | 证书/公钥 DER+私钥元数据、搜索字段锚点、文本比较相似度/隐藏未变更/行内高亮 |
| N4 | 本文件与文档/评分同步 | 双门禁、parity、矩阵、release/便携与性能验证 |

## 3. 验证读数

### 3.1 质量门禁

```text
check.sh #1: exit 0
check.sh #2: exit 0 — 558 passed; 0 failed; 2 ignored; finished in 5.47s
check-rune-parity --release --write: tools 46/46 · versions 0.3.8 · shortcuts 42/42 · todo 0 · release 23/23 — 通过
check-rune-installer: OK（扩展名 40，ProgID Qraft.Rune，exe qraft-rune.exe）
release --check: 静态接线通过（未编译）
```

### 3.2 截图矩阵

- 54 场景 ×1200×800：**54/54 非空**（FULL_COUNT=54 FAIL=0），异步场景 `pdf` / `pdf-continuous` / `pdf-form` /
  `pdf-mark` / `office` / `markdown-math` 以 `--at 2 --settle --realtime` 运行，样例取
  `apps/desktop-nsh/assets/fixtures/sample.{pdf,docx}`。
- 窄宽 24 张（900×640 / 800×600 × 12 场景：welcome / settings / settings-font / settings-custom / about /
  about-changelog / palette / search / compare / json / json-tree / pdf）：**24/24 非空**（NARROW_COUNT=24 FAIL=0）。
- 人工核对：`settings` 主题网格 3 列 7 卡；`settings-font` 371 个系统字体 / 5 档字号 / 5 档字重；`settings-custom`
  hex 输入 + 12 预设色块 + 颜色系统读数；`compare` 隐藏未变更按钮、beta/BETA 行内高亮、相似度 66.7%；
  800×600 `settings-custom` 浮层位于标题栏下方、内容滚动正常无横向溢出。
- 截图存于本地 `dist/rune-r52/`（不入库）。

### 3.3 Release / 便携包

- release 构建：`cargo build --release --locked --no-default-features` 退出 0，耗时 **20m59s**；
  `qraft-rune.exe` **76,649,984 B（73.10 MiB）**，sha256 `132b76e5b946bed4fd12bb9cbf71b2da0bdf87f73fe48072366cdd5d824103bc`。
- 便携包（干净 main @ `49663a6d`，`QRAFT_TARGET_DIR` 指向本机 target）：`Qraft-0.3.8-Windows-Amd64-Rune-Portable.zip`
  **30,708,764 B（29.29 MiB）**，sha256 `44f7f431a331495b1c8b963e26fb3d9bd2fa0fe784eb8765f50f56acf27c9a0a`；
  内含 exe 76,649,984 B / README / VERSION.txt / SBOM 526 组件。
- `node apps/desktop-rune/scripts/verify-portable.mjs --require-clean` → **5/5 OK**（SHA-256、4/4 条目无目录壳、
  exe FileVersion 0.3.8、VERSION 版本/git/rune 快照/rustc 齐全、SBOM 526 组件/serial 一致）。
- 包体仍高于 28MiB 档（较第 51 轮 29.22MiB +0.07MiB，因主题/字体/JSON/证书等功能新增），P4 维持 4 分并登记为后续优化项。

### 3.4 真窗性能

命令：`powershell -NoProfile -ExecutionPolicy Bypass -File scripts/three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10 -RuneExe apps/desktop-rune/target/release/qraft-rune.exe -JsonOut dist/rune-r52/rune-perf-r52.json`；
采样时系统负载 54%→76%（非空载定稿）。

| 轮次 | external (ms) | firstFrame (ms) | rssTree (MB) | idleCpu (%) | 进程数 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 2756（Defender 首扫） | 37.8 | 57.23 | 0 | 1 |
| 2 | 43 | 23 | 57.06 | 0 | 1 |
| 3 | 59 | 36 | 57.53 | 0 | 1 |
| 中位 | **59** | **36** | **57.23** | **0** | 1 |

- 预算门禁：firstFrame ≤550ms（36ms）、RSS ≤100MB（57.23MB）、idle CPU ≤1%（0%），三项全部通过；
  首轮 external 2756ms 为新二进制 Defender 首扫。

## 4. 已知边界（未冒充完成）

- 编辑器 Minimap / 吸顶 / 缩进参考线 / 自动补全仍受上游 rune-kit `CodeEditor` 绘制钩子限制；LSP 未实现。
- Office 版式还原、Markdown WYSIWYG、PDF 缩略图 / 表单外观流 / CMap·CJK 仍未实现。
- 正则工作台仍无步进调试器；文本比较仍无折叠块与块复制。
- 外部签名/公证、NVDA/IME 真机、macOS/Linux 实机仍为外部门禁，仅如实登记。
