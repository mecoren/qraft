# 02 · desktop-nsh 对齐报告（功能 / 界面 / 工艺 / 发版）

> 基线：Qraft `0.3.8`（`main`）· 第四壳 `apps/desktop-nsh`（nsh 0.10.0 + nsh Kit 0.10.0）
> 参考：布局/信息架构以 Qraft Tauri / GPUI 为真相源；组件工艺、动效、运行时质量以
> 本机 Argus（`D:\DevTools\project\refproj\Argus`）为基准；功能清单逐项对照 GPUI / Tauri。
> 生成/复跑：`node scripts/check-nsh-parity.mjs`、`cargo test`、`--smoke-tools`、
> `scripts/nsh-perf.ps1`。

## 1. 自动校验结论

```text
node scripts/check-nsh-parity.mjs      # 10/10 PASS
cd apps/desktop-nsh
cargo fmt -- --check                   # exit 0
cargo clippy --all-targets -- -D warnings   # exit 0
cargo test --locked                    # 236 passed
qraft-nsh --smoke                      # catalog=48 tools=46 backend=10
qraft-nsh --smoke-tools (×2)           # TOTAL 46 PASS 46 FAIL 0
cargo build --release --locked         # exit 0（产物读数见 03-verification-log.md）
```

## 2. 框架与约束

| 项 | 结果 | 证据 |
| --- | --- | --- |
| 最新 nsh / nsh Kit | `nsh-core 0.10.0`、`nsh-base 0.10.0`（`editor`/`highlight`/`math`）、`nsh-platform-windows 0.10.0`、`nsh-testing 0.10.0` | `apps/desktop-nsh/Cargo.toml` / `Cargo.lock` |
| 无其它 UI 框架/组件库 | 仅 nsh + qraft-core/runtime + 算法 crate；无 React/Tauri/GPUI/egui/iced/Slint/miuix | `check-nsh-parity.mjs` 依赖扫描 |
| 前端代码仅在 `apps/desktop-nsh` | 是；共享逻辑用 `#[path]` 只读复用 GPUI/Rune 纯逻辑 | `src/logic.rs` |
| 独立 workspace | 是；不拖慢根 workspace / 其它壳构建 | `apps/desktop-nsh/Cargo.toml` `[workspace]` |
| 数据库/引擎复用 | `qraft-core`（10 后端工具）+ `qraft-runtime`（路径/配置/历史） | `--smoke` backend=10 |
| 本地优先 | 唯一出网：更新检查 `latest.json` 白名单；无遥测 | `state::fetch_update_manifest` |
| 目录单一源 | 48 条（46 工具 + 2 特殊页），`#[path]` 复用 GPUI 生成物 | `src/catalog.rs` |
| 双语 | GPUI 2342 键中英表 + nsh 补充文案 431 条；`en-locale-sweep` 继续守护前端 locale | `src/i18n.rs` |
| 0.10 新增能力 | `Editor` 语法高亮、`TextView` Markdown/KaTeX、原生文件对话框、`on_file_drop`、`open_window`、`set_font_scale`、`reduce_motion`、`accent_color` 可用；已接线：Editor/TextView/对话框/拖放/popout/字体缩放/减少动效 | `check-nsh-parity` 第 8 项 |

## 3. 界面与交互（Argus 工艺基准 + Qraft 布局）

| 维度 | 规格 | nsh 落地 | 状态 |
| --- | --- | --- | --- |
| 窗口 | 默认 1200×800；高 DPI 适配（175% 实测） | DPI 物理像素创建 + 逻辑视口约束；最小 720×480 | 已对齐 |
| 标题栏 | 32 px；品牌 + 居中工具名 + 原生窗控 | 自绘 `title_bar` 32 px，`TitleBarStyle::Hidden` | 已对齐 |
| 侧栏 | 224 / 56 px；52 px 顶栏；所有工具/编辑器/收藏/8 分类/底部三项 | 完整实现；<760 px 自动 rail | 已对齐 |
| 欢迎页 | Hero + 4 KPI（<1024 两列）+ 最近/收藏 + 分类卡网格 + 反馈栏 | 完整实现 | 已对齐 |
| 工具卡 | 72 px；200 ms 悬停上浮/描边/阴影 | 200 ms + cubic-bezier(.4,0,.2,1)，减少动效归零 | 已对齐 |
| 工具页 | 配置栏 + 左右分栏 + 空态双向居中 + 样例/文件选择/保存结果/图片预览 | 完整实现；拖放文件按扩展名路由 | 已对齐 |
| 文本编辑器 | 多标签 + 打开编辑器列表 + 语法高亮 + 查找替换 + 持久化 | 4 个专用工作区之编辑器（nsh-base Editor + 侧栏 + `editor-workspace.json`） | 已对齐（无 LSP/Minimap） |
| Markdown | 多标签 + 大纲 + 5 主题 + 源码/分屏/预览 + Mermaid/KaTeX + 导出 | nsh-base TextView + Mermaid SVG + 持久化与 GPUI 同 key | 已对齐（非 WYSIWYG） |
| PDF | 多标签 + 页面渲染 + 缩放 + 表单 + 标注 + 提取/合并/导出 | hayro 后台栅格化 + AcroForm/叠加标注 + 页面操作 | 已对齐（单页翻转查看，非连续虚拟化） |
| Office | 多标签 + docx 段落编辑 + xlsx 单元格编辑/导出 + pptx 大纲 | `office_edit` / `office_export` 复用，完整工作区 | 已对齐（不还原版式） |
| 文件交互 | 打开/保存对话框 + 拖放 + 文件关联 + popout | `pick_paths` / `pick_save_path` / `on_file_drop` / HKCU 关联 + NSIS 40 扩展名 / `open_window` | 已对齐 |
| 主题 | 7 套 Qraft 调色板 + 自定义强调色 + 明暗/系统 | 7 套 OKLCH + 自定义 accent + System | 已对齐 |
| 动效 | 83/167/250/200 ms；ease-out/enter/move/card；减少动效 | 常量 + 贝塞尔；`motion::duration` 联动开关与系统 `reduce_motion()` | 已对齐 |
| 浮层 | 设置 880×600、命令面板、全局搜索、关于、扩展、历史、更新、Toast | 全部可用 + 居中 + 遮罩；Esc 关闭；Enter 确认；Toast 5s | 已对齐（方向键未做全局列表导航） |
| 键盘 | Ctrl+B/K/P/,/H, Shift+F, L, Enter, Shift+C, S, O, Esc | 全部注册；开发 `QRAFT_NSH_ROUTE/SAMPLE/POPOUT` | 已对齐 |
| 设置 | 主题/字体/常规/关于；界面缩放、文件关联 | 4 分节 + 字号档位（`set_font_scale`）+ 文件关联注册/撤销 | 已对齐 |
| 状态持久化 | prefs + config tool_prefs + editor workspace | `prefs.json` ↔ `shell_ui`、`markdown_preview_docs_v1`/`markdown_editor_ui_v1`、`editor-workspace.json` | 已对齐 |
| 窗态 | `.window-state.json` 共享格式 | 尺寸/位置/最大化还原（屏幕夹取）+ 250 ms 节流保存 | 已对齐 |
| 无障碍 | role/label/开关状态 | 按钮/开关/侧栏/输入/图片均带标签；NVDA 真机未测 | 基础对齐 |

## 4. 功能覆盖（46 工具 + 2 页）

与 GPUI / Tauri 目录 `toolId` 100% 一致（48 条），`--smoke-tools` 46/46 PASS。
后端 10 项直连 `qraft-core`。4 个文档工具具备专用工作区，其余 42 项共享通用面板：

| 类别 | 工具 | nsh 实现 | 深度/边界 |
| --- | --- | --- | --- |
| 编解码 | Base64 / JWT / HTML / GZip / Basic Auth / 证书解码 / 公钥解析 | 后端 + 纯逻辑（PEM/DER 解析 + 指纹） | 证书不做签名链校验（与 GPUI 同口径） |
| 测试 | 正则 / XML-XSD | 后端 regex；`xsd-schema` 纯 Rust 校验 | 支持良构 + XSD 1.1 |
| 格式化 | JSON / TOML / SQL / XML / YAML / 文本处理 | 后端 JSON/TOML；其余共享 `sql_fmt`/`xml_fmt`/`yaml_fmt`/Rune `text_ops` | 文本处理含 30 项转换 + 统计 |
| 生成器 | 哈希 / UUID / ULID / NanoID / 密码 / Lorem / HMAC / OTP / AES / 二维码 / 视频转 GIF | 后端哈希/UUID；其余纯逻辑；媒体解码 Media Foundation + 内置 GIF 编码 | 二维码生成 SVG / 读取 PNG Base64 |
| 图像 | 色盲模拟 / 格式转换 / PNG 压缩 / 元数据 | `image` + `oxipng` + 图片预览（转换/压缩/色盲）+ 文件选择/拖放 | 预览按内容哈希缓存 RGBA |
| 文本/编辑器 | 文本比较 / Markdown / 列表比对 / 重复行 / 文件夹分析 / 文本编辑器 | Markdown 与文本编辑器为专用工作区；其余共享纯逻辑 + 后端分析 | 编辑器无 LSP/Minimap |
| 文档 | PDF / Office | PDF 与 Office 为专用工作区（渲染/表单/标注/编辑/导出） | 见 §4.1 |
| 转换器 | Cron / IPv4 子网 / JSON↔CSV / IP 解析 / 时间戳 / 进制 / JSON 表格 / 颜色 | 后端时间戳/颜色；其余纯逻辑 | IP 解析为本地 IPv4 子网计算，无在线归属地/IPv6 |
| 特殊页 | 扩展 / 设置 / 历史 / 关于 / 更新 | 内置扩展清单、4 分节设置、历史列表/清空、关于、更新弹窗 | 历史同步读取最近 200 条 |

### 4.1 与 GPUI / Tauri 的已登记能力边界

1. **编辑器**：nsh-base `Editor` 提供语法高亮、折叠、多光标、查找替换、软换行与
   `editor-workspace.json` 持久化；无 Tauri 的 LSP 语义补全 / Monaco / Minimap。
2. **Markdown**：TextView 原生预览支持 CommonMark/GFM 表格、任务列表、脚注、KaTeX
   （`math` 特性）、Mermaid 围栏 → 内联 SVG；非 WYSIWYG 富文本编辑，无 Tab 右键菜单。
3. **PDF**：hayro 页面位图 + 缩放/翻页，AcroForm 读写不重建外观流、标注为增量内容流；
   单页翻转查看，未做 GPUI 的连续多页虚拟化；不导出批注外观流；上限 100MB。
4. **Office**：docx 段落文本写回（保留段落/首个 run 样式）、xlsx 单元格编辑与最小
   OOXML 导出、pptx 大纲；不还原版式、不改 docx 表格结构。
5. **图像/媒体**：通用面板提供图片预览（转换/压缩/色盲/元数据读取）；视频转 GIF 依赖
   Windows Media Foundation，支持 GIF 重编码；不支持系统相机/图片选择器移动端行为。
6. **文件关联/多窗口**：消费 `[file]` / `--open`，HKCU OpenWith（40 扩展名，可撤销），
   NSIS 安装器对称注册；工具支持 popout 独立窗口。
7. **自动更新**：仅 `latest.json` 版本检查与更新弹窗（打开 Releases 页），不做下载、
   验签、静默安装。
8. **平台**：仅 Windows x64（GTK/AppKit 后端未在本机验收）。
9. **可访问性**：role/label 基础接线；未做 NVDA/IME 真机清单。

## 5. 发版流程对齐

| 环节 | GPUI/Tauri 标准 | nsh 落地 | 状态 |
| --- | --- | --- | --- |
| 版本单一来源 | package.json → 6 处 | 7 处（含 `apps/desktop-nsh/Cargo.toml`）；bump / verify-release-tag | 已对齐 |
| CI | fmt/clippy/test + 静态门禁 | `ci-nsh.yml`：parity + fmt/clippy/test/build/smoke/smoke-tools ×2 | 已对齐 |
| 打包 | 便携归档 + NSIS + SHA256 + manifest | `package-windows.mjs` + `package-nsh-installer.ps1` + `nsh-installer.nsi`（含 40 扩展名关联） | 已对齐 |
| 发布流水线 | tag 门禁 → 矩阵构建 → 资产校验 → Release | `release-nsh.yml` | 已对齐 |
| 灰度/回滚 | rc soak + 资产级回滚 | `01-release-process.md` §5–§7 | 已对齐 |
| 定期对标 | 每周 parity 报告 | `check-nsh-parity.mjs` 纳入 CI | 已接线 |

## 6. 性能与资源

release 构建实测见 `03-verification-log.md` §7；本轮新增的 PDF 栅格化在 Tokio
阻塞线程池执行并缓存位图（上限 48 页），Markdown Mermaid 结果按源码哈希缓存（16 条），
图片预览按内容哈希缓存；编辑器 / Markdown 持久化 800 ms 节流合并写盘。

## 7. 结论

- **框架/目录/发版**：nsh 0.10 + nsh Kit 为唯一 UI 栈，46 工具 100% 目录覆盖并可执行，
  7 处版本同步、CI/打包/发布/回滚与 GPUI/Tauri 同构。
- **界面/交互**：Qraft 布局与 Argus 工艺对齐；新增文件对话框/拖放/文件关联/popout/
  更新弹窗/字体缩放/减少动效；4 个专用工作区（编辑器/Markdown/PDF/Office）真实可用。
- **功能深度**：§4.1 登记项保持边界，未宣称完全等价。
