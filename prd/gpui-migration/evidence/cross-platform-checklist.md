# GPUI 跨平台真机验证清单

> 状态：**未执行**（本机只有 Windows 11；Linux/macOS 目前仅 CI 编译、`cargo test`
> 与诊断冒烟）。目的：把 `42-parity-report.md` 的「非 Windows 无真机」边界落成
> 可复现步骤；完成前不得在发布说明中写「三平台已验证」。

## 1. 构建与冒烟

| 平台 | 构建 | 冒烟 |
| --- | --- | --- |
| Linux x64 | `cargo build --release --locked`（安装 X11/Wayland/fontconfig） | `xvfb-run -a bash scripts/gpui-smoke.sh target/release/qraft-gpui 3` |
| Linux arm64 | 同 x64（原生 runner 或交叉编译） | 同上；Wayland 会话再跑一次 |
| macOS arm64/x64 | `cargo build --release --locked` | `bash scripts/gpui-smoke.sh target/release/qraft-gpui 3` |

## 2. 必测路径

| # | 路径 | 期望 |
| --- | --- | --- |
| C1 | 首次启动（无 `prefs.json`） | 欢迎页显示，默认 daylight；不崩 |
| C2 | 打开 46 个工具各一次 | 工具面板渲染；`TOTAL 46 FAIL 0` |
| C3 | 文本编辑器打开 10 万行文件 | 可滚动/查找；RSS 与 Windows 基线同量级 |
| C4 | PDF/Office/Markdown 只读入口 | 能打开样例；限制提示可见 |
| C5 | 文件关联/命令行打开 `.md` | 进入 Markdown 工具；路径正确 |
| C6 | 单实例转发 | 第二个进程退出，首实例打开文件 |
| C7 | 窗口状态恢复 | 位置/尺寸/最大化保持；负坐标多显示器可用 |
| C8 | 更新检查 | 非 Windows 回退下载页，不误装 |
| C9 | 中文显示/输入 | 字体不缺字；IME 按 a11y-ime-checklist 执行 |

## 3. 平台风险

| 平台 | 风险 | 处置 |
| --- | --- | --- |
| Linux | Vulkan 驱动缺失、Wayland/X11 差异 | 启动失败时记录 `RUST_LOG=debug` 与 GPU 信息；回退 X11 |
| macOS | Intel/Apple Silicon 字体与窗口行为 | 两架构各跑一次 C1–C7 |
| Windows | Defender 首扫导致首启慢 | 首轮不计入中位，按 `docs/performance-baseline.md` 口径 |

## 4. 记录

| 日期 | 平台 | 构建 | C1–C9 | 结果 | 问题 |
| --- | --- | --- | --- | --- | --- |
| 待填 | Linux x64 | 0.3.8 | — | 未执行 | — |
| 待填 | macOS arm64 | 0.3.8 | — | 未执行 | — |
