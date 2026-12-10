# desktop-rune

Qraft 桌面版，使用 [Rune](https://github.com/anomalyco/rune) + rune-kit 实现：原生 GPU 渲染、无 WebView、无遥测、无账号。

## 功能

- **43 个工具**：Base64/GZip/HTML/JWT/Basic Auth、证书/公钥解码、正则、XML/XSD、JSON 格式化/压缩/修复、SQL/XML/YAML/TOML、哈希、Lorem、密码、二维码、UUID/ULID/NanoID、HMAC、OTP、AES、色盲模拟、图片转换/PNG 压缩/元数据、视频转 GIF、文本比较、列表比较、重复检测、文件夹分析、文本编辑器、Cron、IPv4 子网、JSON↔CSV、IP 解析、时间戳、进制、JSON 数组表格、颜色转换。
- **壳层**：32px 自绘标题栏、224/56px 侧栏、欢迎页 KPI/最近/分类网格、历史页、扩展页。
- **浮层**：设置（主题/字体/通用/工具/快捷键）、关于（信息/更新日志/许可/组件）、命令面板（Ctrl+P）、全局搜索（Ctrl+Shift+F）。
- **工作流**：收藏与最近使用、剪贴板智能检测建议条、文件选择/拖放、图片与二维码预览、结果另存为、Toast、单实例。
- **7 套主题**（跟随系统/黑曜石/深海/暮光/翡翠夜/日光/自定义强调色）与 zh-CN / en-US 双语。
- **数据隔离**：`%APPDATA%\cn.wait.qraft.rune\`，不改写 Tauri/GPUI 的已发布文件。

## 快捷键

| 快捷键 | 动作 |
| --- | --- |
| `Ctrl+P` | 命令面板 |
| `Ctrl+Shift+F` | 全局搜索 |
| `Ctrl+Shift+B` | 折叠 / 展开侧栏 |
| `Ctrl+Enter` | 执行当前工具 |
| `Ctrl+,` | 设置 |
| `Esc` | 关闭浮层 |

## 构建

Rune 为预发布框架，本包固定到本机 `D:\DevTools\project\rune-dev` 快照（与其
`[patch.crates-io]` 一致）。`Cargo.lock` 入库保证可复现。

```bash
cd apps/desktop-rune
cargo run --release
```

首次构建需要 Rust 1.99+ 与 Visual Studio C++ 工具链；`.cargo/config.toml` 为
libdeflater 设置了 `CFLAGS=/std:c11`（VS 2026 必需）。

## 无头验证

```bash
cargo run -- --snap welcome.png --scene welcome
cargo run -- --script scripts/base64.json --frames 120 --every 30 --strip run.png --scene base64
cargo run -- --tree tree.json --frames 1
```

可用场景：`welcome` `light` `dark` `base64` `json` `qr` `image` `settings`
`settings-tools` `about` `palette` `search` `history` `extensions` `en`。

## 质量门禁

```bash
bash scripts/check.sh   # fmt --check + clippy -D warnings + test
```

## 已知边界

- 视频转 GIF 依赖 Windows Media Foundation；非 Windows 返回明确错误，不打包 ffmpeg。
- 大文件哈希/图片处理在后台线程执行；结果预览走内存，超大文件请使用专门工具。
- 多标签文本编辑器、Monaco 级语法高亮/多光标、PDF/Office 编辑器不在 43 项目标内。
- 更新检查未接入（本地优先；不主动出网）。
