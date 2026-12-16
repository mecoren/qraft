# 02 · desktop-nsh 对齐报告（功能 / 界面 / 工艺 / 发版）

> 基线：Qraft `0.3.8`（`main`）· 第四壳 `apps/desktop-nsh`（nsh 0.9.0 + nsh Kit 0.9.0）
> 参考：布局/信息架构以 Qraft Tauri / GPUI 为真相源；组件工艺、动效、运行时质量以
> 本机 Argus（`D:\DevTools\project\refproj\Argus`）为基准；功能清单逐项对照 GPUI / Tauri。
> 生成/复跑：`node scripts/check-nsh-parity.mjs`、`cargo test`、`--smoke-tools`、
> `scripts/nsh-perf.ps1`。

## 1. 自动校验结论

```text
node scripts/check-nsh-parity.mjs      # 见脚本实时输出
cd apps/desktop-nsh
cargo fmt -- --check                   # exit 0
cargo clippy --all-targets -- -D warnings   # exit 0
cargo test --locked                    # 199 passed
qraft-nsh --smoke                      # catalog=48 tools=46 backend=10
qraft-nsh --smoke-tools (×2)           # TOTAL 46 PASS 46 FAIL 0
```

## 2. 框架与约束

| 项 | 结果 | 证据 |
| --- | --- | --- |
| 最新 nsh / nsh Kit | `nsh-core 0.9.0`、`nsh-base 0.9.0`、`nsh-platform-windows 0.9.0` | `apps/desktop-nsh/Cargo.toml` / `Cargo.lock` |
| 无其它 UI 框架/组件库 | 仅 nsh + qraft-core/runtime + 算法 crate；无 React/Tauri/GPUI/egui/iced/Slint/miuix | `check-nsh-parity.mjs` 依赖扫描 |
| 前端代码仅在 `apps/desktop-nsh` | 是；共享逻辑用 `#[path]` 只读复用 GPUI/Rune 纯逻辑 | `src/logic.rs` |
| 独立 workspace | 是；不拖慢根 workspace / 其它壳构建 | `apps/desktop-nsh/Cargo.toml` `[workspace]` |
| 数据库/引擎复用 | `qraft-core`（10 后端工具）+ `qraft-runtime`（路径/配置/历史） | `--smoke` backend=10 |
| 本地优先 | 唯一出网：更新检查 `latest.json` 白名单；无遥测 | `state::check_update_sync` |
| 目录单一源 | 48 条（46 工具 + 2 特殊页），`#[path]` 复用 GPUI 生成物 | `src/catalog.rs` |
| 双语 | GPUI 2342 键中英表 + nsh 补充文案表；`en-locale-sweep` 继续守护前端 locale | `src/i18n.rs` |

## 3. 界面与交互（Argus 工艺基准 + Qraft 布局）

| 维度 | 规格（Argus / GPUI / Tauri） | nsh 落地 | 状态 |
| --- | --- | --- | --- |
| 窗口 | 默认 1200×800 逻辑；高 DPI 适配（本机 175% 实测） | 按 DPI 物理像素创建 + 根视口按逻辑点约束；最小 720×480 逻辑 | 已对齐（含 nsh 0.9 高 DPI 修正） |
| 标题栏 | 32 px；品牌 + 居中工具名 + 原生窗控 | 自绘 `title_bar` 32 px，`TitleBarStyle::Hidden` 保留原生窗控 | 已对齐 |
| 侧栏 | 224 / 56 px；52 px 顶栏（折叠 + 搜索）；所有工具/编辑器/收藏/8 分类/底部三项 | 完整实现；响应式 <760 px 自动 rail | 已对齐 |
| 欢迎页 | Hero + 4 KPI（<1024 两列）+ 最近/收藏（空隐藏）+ 分类工具卡网格 + 反馈栏 | 完整实现；卡宽按 `minmax(220px,1fr)` 公式计算 | 已对齐 |
| 工具卡 | 72 px；44 px 图标盒；13/12 px 文字；200 ms 悬停上浮/描边/阴影 | 完整实现（`transition_all` 200 ms + `cubic-bezier(.4,0,.2,1)`） | 已对齐 |
| 工具页布局 | 头部 + 配置栏（caption 96 px + 控件列）+ 执行条 + 左右分栏（可拖拽）+ 空态双向居中 | `h_resizable` 可拖拽左右分栏；caption 配置行；空态双向居中 | 已对齐 |
| 主题 | 7 套 Qraft 调色板 + 自定义强调色 + 明暗/系统 | 7 套 OKLCH 解析 + 自定义 accent（`#RGB/#RRGGBB`）+ System；GC 主题卡片即时切换 | 已对齐 |
| 动效 | 83 / 167 / 250 / 200 ms；ease-out / enter / move / card | `motion.rs` 常量 + 贝塞尔；减少动效开关（状态持久化） | 已对齐 |
| 浮层 | 设置 880×600 四区；命令面板；全局搜索；关于；扩展；历史；Toast 右下 380/5s | 全部可用 + 居中 + 遮罩；Esc 关闭；Toast 点击关闭/5s 过期 | 已对齐（键盘方向键未做全局列表导航） |
| 键盘 | Ctrl+B/K/P/,, H, Shift+F, L, Enter, Shift+C, Esc；启动路由 | 全部注册；开发 `QRAFT_NSH_ROUTE` / `QRAFT_NSH_SAMPLE` 验证钩子 | 已对齐 |
| 状态持久化 | 收藏/最近/展开分类/主题/语言/侧栏/字体写入 `prefs.json`；nsh 附加配置写 `config.json.tool_prefs.nsh_ui` | 复用 GPUI `PrefsStore`（与 `tool_prefs.shell_ui` 最后写入者胜出）；nsh_ui 保留其它字段 | 已对齐 |
| 窗态 | `.window-state.json` 共享格式（标签 `main`，物理像素） | 尺寸/最大化还原（屏幕夹取）、移动/缩放 250 ms 节流保存、关闭兜底 | 已对齐（位置恢复按尺寸优先，位置跨屏夹取未做） |
| 高 DPI | 175% 下正确逻辑尺寸 | 实测客户端 2100×1160 物理 = 1200×663 逻辑，四列 KPI / 侧栏比例正确 | 已对齐 |
| 无障碍 | role/label/开关状态 | 按钮/开关/侧栏行/输入均带 `accessibility_label`/`role` | 基础对齐（未做 NVDA 实测） |

## 4. 功能覆盖（46 工具 + 2 页）

与 GPUI / Tauri 目录 `toolId` 100% 一致（48 条），`--smoke-tools` 46/46 PASS。
后端 10 项直连 `qraft-core`：`base64_codec`、`jwt_parser`、`regex_tester`、
`json_formatter`、`toml_formatter`、`hash_calculator`、`uuid_generator`、
`folder_analyzer`、`timestamp_converter`、`color_converter`。

| 类别 | 工具 | nsh 实现 | 深度/边界 |
| --- | --- | --- | --- |
| 编解码 | Base64 / JWT / HTML / GZip / Basic Auth / 证书解码 / 公钥解析 | 后端 + 纯逻辑（PEM/DER 最小解析 + 指纹） | 证书不做签名链校验（与 GPUI 同口径） |
| 测试 | 正则 / XML-XSD | 后端 regex；`xsd-schema` 纯 Rust 校验 | 支持良构 + XSD 1.1 |
| 格式化 | JSON / TOML / SQL / XML / YAML / 文本处理 | 后端 JSON/TOML；其余共享 `sql_fmt`/`xml_fmt`/`yaml_fmt`/Rune `text_ops` | 文本处理含 30 项转换 + 统计 |
| 生成器 | 哈希 / UUID / ULID / NanoID / 密码 / Lorem / HMAC / OTP / AES / 二维码 / 视频转 GIF | 后端哈希/UUID；其余纯逻辑；视频 Media Foundation + 内置 GIF 编码 | 二维码生成 SVG / 读取 PNG Base64；视频支持截段/帧率/宽度 |
| 图像 | 色盲模拟 / 格式转换 / PNG 压缩 / 元数据 | `image` + `oxipng` + GPUI `image_meta`；输入路径或 Base64 | 无图片预览面板（输出 Base64/文本） |
| 文本/编辑器 | 文本比较 / Markdown / 列表比对 / 重复行 / 文件夹分析 / 文本编辑器 | 共享 `similar`/`markdown`/`list_compare`/`text_ops`；分析走后端；文本编辑器读写本地路径 | 编辑器为统一输入面板：无多标签、Monaco 高亮/LSP/Minimap/折叠 |
| 文档 | PDF / Office | `lopdf` 读取 + 页提取/合并（共享 `pdf_edit`）；Office 读取 docx/xlsx/pptx 文本（共享 `office`） | 无 PDF 位图/表单/标注/缩放；Office 不还原版式、只读 |
| 转换器 | Cron / IPv4 子网 / JSON↔CSV / IP 解析 / 时间戳 / 进制 / JSON 表格 / 颜色 | 后端时间戳/颜色；其余纯逻辑 | IP 解析为本地 IPv4 子网计算，无在线归属地/IPv6 |
| 特殊页 | 扩展 / 设置 / 历史 / 关于 | 内置扩展清单、4 分节设置、历史列表/清空/打开、关于 | 历史为同步读取最近 200 条；无跨窗口 popout |

### 4.1 与 GPUI / Tauri 的已登记能力边界

以下能力未在 nsh 壳内达到与 Tauri/GPUI 同深度，均已在上表/`check-nsh-parity`
文档边界登记，不以占位 UI 冒充：

1. **编辑器**：统一文本输入/输出面板，无 Monaco 级语法高亮、LSP、Minimap、多标签、
   查找替换面板；本地文件开/存通过配置栏路径完成。
2. **PDF**：支持读取元数据/逐页文本、按页码范围提取、合并多 PDF；无页面位图渲染、
   AcroForm 表单、叠加标注、缩放翻页、多文档标签。
3. **Office**：支持 docx/xlsx/pptx 读取文本/表格；无版式渲染、单元格/段落写回、导出。
4. **Markdown**：输出完整 HTML 文档（含导出 CSS）；无 WYSIWYG 排版编辑、Mermaid/KaTeX
   可视化预览。
5. **图像/媒体**：通过路径或 Base64 输入，无内置拖拽/系统文件对话框按钮、无原图
   预览；视频转 GIF 依赖 Windows Media Foundation（Windows）。
6. **文件关联/多窗口**：不消费打开文件参数，不注册文件关联，无 popout 多窗口；
   nsh 安装器仅快捷方式 + 卸载项。
7. **自动更新**：仅实现 `latest.json` 版本检查提示；不做下载、验签、静默安装。
8. **平台**：仅 Windows x64（nsh 0.9 的 GTK/AppKit 后端未在本机验收）。
9. **可访问性**：具备 role/label 基础接线；未做 NVDA/IME 实测清单。

## 5. 发版流程对齐

| 环节 | GPUI/Tauri 标准 | nsh 落地 | 状态 |
| --- | --- | --- | --- |
| 版本单一来源 | package.json → 6 处 | 扩展为 7 处（含 `apps/desktop-nsh/Cargo.toml`）；bump 脚本同步 + verify-release-tag 校验 | 已对齐 |
| CI | fmt/clippy/test + 静态门禁 | `.github/workflows/ci-nsh.yml`：parity + fmt/clippy/test/build/smoke/smoke-tools ×2 | 已对齐 |
| 打包 | 便携归档 + NSIS + SHA256 + manifest | `package-windows.mjs`（zip/manifest/SHA）+ `package-nsh-installer.ps1` / `nsh-installer.nsi` | 已对齐（Windows x64） |
| 发布流水线 | tag 门禁 → 矩阵构建 → 资产校验 → Release | `.github/workflows/release-nsh.yml`：audit → Windows build/smoke/package → checksum 复算 → gh release（rc 标 prerelease） | 已对齐 |
| 灰度/回滚 | rc soak + 资产级回滚 | `01-release-process.md` §5–§7：rc tag、24h soak、保留两稳定版、撤包、数据兼容回滚 | 已对齐 |
| 定期对标 | 每周 parity 报告 | `check-nsh-parity.mjs` 纳入 CI；`nsh-perf.ps1` 性能基线可重复采样 | 已接线 |

## 6. 性能与资源（本机实测，release）

> 机器：Windows 10.0.26300 / DPI 175% / 同机运行其它构建任务。采样命令：
> `powershell -File scripts/nsh-perf.ps1 -Rounds 3`。读数会随系统负载波动，
> 以 `docs/performance-baseline.md` 的 nsh 节为准。

| 指标 | 实测 | 参考（GPUI / Argus） | 说明 |
| --- | --- | --- | --- |
| 冷启动（进程→窗口可见） | 中位 **1392.7 ms**（1319.5–1602.3；系统负载 100% 时采样，PARTIAL） | GPUI ~298 ms、Argus ~299 ms（空载） | 单进程无 WebView；启动阈值 550 ms 受外部负载污染未定稿 |
| 稳态 RSS（3 轮中位） | **73.29 MB**（72.91–73.55） | GPUI ~75–85 MB、Argus ~128 MB | 单进程；低于 GPUI/Argus |
| 空闲 CPU（3 轮中位） | **0.043%**（0–0.087%） | 0–0.4% | 仅 1 s Toast 过期计时，无后台轮询 |
| 工具执行路径 | 纯逻辑同进程直调；后端 10 项 Tokio 执行器 | 无 IPC | 小输入亚毫秒–数毫秒 |
| 发布包体积 | exe 31.80 MiB / zip 12.71 MiB（NSIS CI 产出） | GPUI zip ~24.9 MiB / Setup ~18 MB | 体积显著更小 |

## 7. 结论

- **框架/目录/发版**：nsh 0.9 + nsh Kit 为唯一 UI 栈，46 工具 100% 目录覆盖并可执行，
  7 处版本同步、CI/打包/发布/回滚流程与 GPUI/Tauri 同构。
- **界面/交互**：Qraft 布局与 Argus 组件工艺（节拍、曲线、悬停/焦点、浮层、卡片）
  已对齐，7 主题 + 双语 + 高 DPI 实测可用。
- **功能深度**：核心 36 工具达到可用执行；PDF/Office/Markdown/编辑器/图像预览、
  文件关联、自动安装更新与多平台为已登记边界，未宣称完全等价。
