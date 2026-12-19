# Qraft GPUI 全面复刻 · 详细开发实施计划

> 版本：v1.0（2026-12-04）
> 状态：执行中（本计划即开工基线，不再等待逐项确认）
> 上游依据：`00-master-plan.md`（架构/验收）、`01-ui-parity-inventory.md`（逐行台账）、`02-gpui-kit-api-map.md`（API 映射）、`04-capability-decision-table.md`（能力决策）
> 参考基准：`C:\Develop\project\00_AI\Argus`（GPUI 视觉 / 组件 / 性能范式，唯一实现基准）
> 布局基准：Qraft Tauri 壳（`apps/desktop-tauri/src/` + `apps/desktop-tauri/src-tauri`），信息架构与工具布局以它为准

---

## 0. 总目标与完成定义

**目标**：交付一个可直接运行、可日常使用的 GPUI 原生 Qraft（`qraft-gpui.exe`），43 个纳入范围工具全部可用，壳层五页 + 浮层 + popout + 持久化完整；视觉/交互/性能按 Argus 的 GPUI 范式实现，布局按 Qraft Tauri 版复刻。

**完成条件（Oracle，缺一不可）**：

| # | 判据 | 验证命令 |
| - | ---- | -------- |
| O1 | GPUI crate 编译通过 | `cargo check -p qraft-gpui` |
| O2 | 无占位工具视图 | `ToolView::Empty` 仅出现在未知 id；`catalog::visible_tools()` 每项在 `ToolView::create` 有分支；脚本 `scripts/check-gpui-tools.mjs` 校验 |
| O3 | 质量门禁全绿 | `cargo fmt --check` + `cargo clippy -p qraft-gpui --all-targets -- -D warnings` + `cargo test -p qraft-gpui` |
| O4 | Tauri 侧零回归 | `pnpm test` + `cargo test`（根包 / core / runtime） |
| O5 | 无 `todo!()` / `unimplemented!()` / 占位文案 | `rg 'todo!|unimplemented!|preview_notice' apps/desktop-gpui/src` 零命中 |
| O6 | 每个工具至少 1 条纯逻辑单测（有逻辑的）| `cargo test -p qraft-gpui` 覆盖 43 工具逻辑模块 |

---

## 1. 阶段拆解、交付物与时间节点

> 时间节点按单会话连续推进估算；每阶段结束提交一次（Conventional Commits），可独立回滚。
> 依赖关系：P1 → P2 → P3 可并行化；P6 依赖 P1 的共享面板件；P9 依赖全部。

| 阶段 | 名称 | 目标日期 | 交付物 | 交付标准 |
| ---- | ---- | -------- | ------ | -------- |
| **P0** | 基线与计划 | 2026-12-04 | 本文件；`05-execution-plan.md` | 计划入库；当前代码基线 `cargo check` 绿 |
| **P1** | 简单工具齐套（M3 剩余 8） | 2026-12-04 | `base64_codec`、`gzip_codec`、`otp_generator`、`color_converter`、`color_blindness_simulator`、`ip_parser`、`json_minifier`、`json_array_table` | 8 工具主路径可用；逻辑单测；构建绿 |
| **P2** | 中等工具（M4，7 个） | 2026-12-04 | `certificate_decoder`、`public_key_decoder`、`duplicate_detector`、`folder_analyzer`、`image_metadata`、`qrcode_tool`、`regex_tester` | 7 工具主路径 + 错误路径；目录/文件/图片拖放；构建绿 |
| **P3** | 复杂工具（M5，3 个） | 2026-12-05 | `json_formatter`（格式化 + 树视图 + 统计）、`text_compare`（并排 diff + 折叠 + 块复制）、`image_converter` | 主路径 + 边界（大输入 / 空输入 / 非法输入）；性能记录 |
| **P4** | 图像/视频（M7，3 个） | 2026-12-05 | `png_compressor`、`video_to_gif`、图片批量入口（`image_converter` 复用） | 真实图片/视频跑通；失败显式提示；性能记录 |
| **P5** | 编辑器工作区（M6，1 个） | 2026-12-05 | `text_editor`：多标签、打开/保存/另存、查找替换、编码切换、大文件只读窗口、文件树 | 10 万行文件可用；保存往返一致；构建绿 |
| **P6** | 壳层收口（M2 剩余） | 2026-12-05 | 历史页（虚拟列表）、全局搜索、剪贴板检测条、Toast、右键菜单、模态栈增强、popout 全部工具 | 各页可用；Esc/焦点/模态唯一性测试 |
| **P7** | 系统集成（M8） | 2026-12-06 | 单实例（已完成）、文件关联 argv、拖放路由、窗口态 prune、更新检查、便携打包说明 | `qraft-gpui.exe` 双击文件打开对应工具；窗口态恢复 |
| **P8** | 验收（M9） | 2026-12-06 | 台账回填、`evidence/` 截图、性能对照、smoke 清单 | O1–O6 全部满足；证据文件齐全 |

### 1.1 P1 任务节点（简单工具）

| 节点 | 任务 | 交付标准 | 依赖 |
| ---- | ---- | -------- | ---- |
| P1-1 | `logic/base64.rs`：编解码 + 字母表/换行/URL-safe + data URL | 单测覆盖编码/解码/非法输入 | — |
| P1-2 | `ui/tools/base64_codec.rs`：方向 Tab、模式、双编辑器、复制/下载 | 双向主路径；错误条 | P1-1 |
| P1-3 | `logic/gzip.rs` + `ui/tools/gzip_codec.rs`（flate2，base64 包装） | 压缩/解压往返；非法输入提示 | — |
| P1-4 | `logic/otp.rs` + `ui/tools/otp_generator.rs`（TOTP/HOTP，base32 密钥，RFC 6238 向量） | RFC 向量通过；进度环刷新 | — |
| P1-5 | `color_converter`：hex/rgb/hsl/oklch + 实时预览（复用 core 后端？→ 改用本地逻辑，避免异步延迟） | 四格式互转；无效输入提示 | — |
| P1-6 | `color_blindness_simulator`：三类色盲矩阵 + 原图/模拟分栏 | 分栏预览；矩阵单测 | — |
| P1-7 | `ip_parser`：v4/v6 解析、类型、范围、二进制/十六进制展示 | IPv4/IPv6 主路径；非法输入 | — |
| P1-8 | `json_minifier`：压缩 + 键排序 + 统计 | 往返与统计单测 | — |
| P1-9 | `json_array_table`：数组对象 → 虚拟表格（排序、复制、CSV） | 万行滚动；排序 | P2 表格基座 |

### 1.2 P2 任务节点（中等工具）

| 节点 | 任务 | 交付标准 |
| ---- | ---- | -------- |
| P2-1 | `logic/certificate.rs`：DER/X.509 最小解析（subject/issuer/validity/SAN/指纹） | 真实证书夹具解析；单测 |
| P2-2 | `ui/tools/certificate_decoder.rs` | 字段面板 + PEM 输入 + 复制 |
| P2-3 | `logic/public_key.rs`：SPKI/PKCS#8 解析 + 指纹 | RSA/EC/Ed25519 夹具 |
| P2-4 | `ui/tools/public_key_decoder.rs` | 字段面板 |
| P2-5 | `logic/duplicate.rs` + UI：重复行/分组/统计/去重导出 | 万行去重性能 |
| P2-6 | `logic/folder_scan.rs` + UI：目录扫描（大小/类型/ Top N） | 异步扫描 + 进度 + 取消 |
| P2-7 | `logic/image_meta.rs` + UI：尺寸/格式/EXIF/色彩 | 真实图片夹具 |
| P2-8 | `qrcode_tool`：生成 + 读取（qrcode + rqrr） | 生成 PNG 预览；解码粘贴图 |
| P2-9 | `regex_tester`：匹配/高亮/分组/替换/代码生成 | 与 Rust regex 语义一致；错误提示 |

### 1.3 P3–P5 任务节点（复杂工具）

| 节点 | 任务 | 交付标准 |
| ---- | ---- | -------- |
| P3-1 | `json_formatter`：格式化/压缩/排序/统计/树视图/JSONPath 拷贝 | 对齐 Tauri 主路径（无 Monaco） |
| P3-2 | `text_compare`：并排 diff、同步滚动、统计、块复制、补丁导出 | 1 万行 diff < 500ms；折叠 |
| P3-3 | `image_converter`：格式转换/质量/尺寸/批量 | 真实图片往返 |
| P4-1 | `png_compressor`：无损（oxipng）/有损（量化） | 压缩率与耗时展示 |
| P4-2 | `video_to_gif`：帧采样 + GIF 编码（gif crate） | 短视频跑通；进度/取消 |
| P5-1 | `text_editor`：多标签 + 打开/保存/另存 + 查找替换 + 编码 + 大文件 | 10 万行可滚动；保存一致 |

### 1.4 P6–P8 任务节点（壳层与验收）

| 节点 | 任务 | 交付标准 |
| ---- | ---- | -------- |
| P6-1 | 历史页（`uniform_list`，行高 56） | 点击回开工具；清空历史 |
| P6-2 | 全局搜索（搜索索引 + 结果高亮 + 键盘导航） | Ctrl+Shift+F 打开；Esc 关闭 |
| P6-3 | 剪贴板检测条 + Toast 统一宿 | 检测到 JSON/Base64 时提示并可跳转 |
| P6-4 | 右键菜单 / Tooltip / 模态栈 | 同时只开一个；Esc 关顶层；焦点归还 |
| P6-5 | popout 全部工具 + 窗口态 prune | 43 工具可弹出；关闭删除 entry |
| P7-1 | 文件关联 argv + 拖放路由 | `.json` 双击打开 JSON 工具 |
| P7-2 | 更新检查（检查+打开下载页） | 设置页可见状态 |
| P7-3 | 便携打包说明 + smoke 脚本 | `evidence/release-notes.md` |
| P8-1 | 台账回填 + 截图 | 台账零 `待实现`（范围内） |
| P8-2 | 性能对照（启动/内存/滚动/编辑器） | `evidence/performance.md` |

---

## 2. 技术实现规格（所有阶段共用）

### 2.1 工具视图统一结构

```
ui/tools/<tool>.rs
  struct XView { 控件 Entity<InputState/TextareaState/SelectState>, 参数, 结果, error }
  impl XView {
      fn new(lang, window, cx) -> Self
      fn run(&mut self, window, cx)     // 逻辑 + 写回结果
      fn render(&self, lang, window, cx) -> AnyElement
  }
```

- 配置区一律 `config_section` + `config_row`（96px caption 微标签），控件 `Input/Select/Switch/TabBar` 紧凑尺寸。
- 主区一律 `h_resizable` 左右分栏（左右各 50%），面板标题栏用 `config::pane_header`（26px），内容区 `flex_1 + min_h_0 + overflow`。
- 方向/模式用 `TabBar`（`h-7 text-xs` 语义），数值/算法用 `Select`。
- 复制统一写 `cx.write_to_clipboard`；错误统一 `config::error_banner`；空态双向居中。
- 有后端实现的工具（base64/json_formatter/regex_tester/folder_analyzer/color_converter）优先走 `ToolService::execute`；纯前端工具在 `logic/` 重写并单测。

### 2.2 依赖新增（P1–P4）

| crate | 用途 | 来源 |
| ----- | ---- | ---- |
| `flate2` | GZip 压缩/解压 | 已缓存 |
| `similar` | text_compare 行级 diff | 已缓存 |
| `png` + `oxipng` | PNG 压缩 | 已缓存 |
| `image` | 图片转换/元数据 | 已缓存 |
| `gif` | 视频转 GIF 编码 | 已缓存 |
| `qrcode` + `rqrr` | 二维码生成/读取 | 已缓存 |
| `base32`（自实现，RFC 4648） | TOTP/HOTP | 无依赖 |
| `rsa`/`p256`/`ed25519-dalek` + 自研 DER | 公钥/证书解析 | 已缓存 |

> 证书/公钥解析优先自研最小 DER 读取器（~300 行，零新依赖风险）；只有在需要完整 X.509 扩展时再引入 `x509-parser`。

### 2.3 性能约束（Argus 范式）

- 列表/表格一律虚拟化：固定行高 `uniform_list`，变高 `virtual_list`；禁止全量 `children()`。
- 文本测量/格式化结果按输入哈希缓存；滚动期间不重新解析。
- 工具逻辑在大输入（>1MB）时走 `cx.background_executor` + 结果回传，不阻塞 UI 帧。
- 图片解码/编码不在渲染路径；预览用 `RenderImage`。

### 2.4 验收脚本

- `scripts/check-gpui-tools.mjs`：解析 `tool-catalog.ts` 可见工具 ↔ `ui/tools/mod.rs` 分支，缺一即失败。
- `cargo test -p qraft-gpui`、`cargo clippy -p qraft-gpui --all-targets -D warnings`、`cargo fmt --check`。
- 真实窗口冒烟：启动 → 打开每个工具 → 主路径一次 → 退出。

---

## 3. 风险与既定降级

| 风险 | 处置 |
| ---- | ---- |
| GPUI Kit 编辑器无 Monaco 能力（折叠/多光标/LSP） | 按 CAP-01 已批准降级；编辑器提供行号/选区/撤销/查找替换/编码 |
| PDF/Office/Markdown | 按 CAP-02/03/04 砍入口，台账登记，不实现假界面 |
| 证书解析依赖风险 | 自研 DER；失败显式提示「不支持的证书格式」 |
| 视频解码依赖（无 ffmpeg） | 用 `gif` + 系统解码能力受限时显式提示；支持 GIF/APNG 与图片序列 |
| 大文件编辑器 | 只读窗口化（行索引 + 行窗口），超过 50MB 拒编辑 |
| 非 Windows | 平台 stub 保持可编译；交付以 Windows 为准 |

---

## 4. 提交与回滚

- 每阶段一个提交：`feat(gpui): …`；阶段内可多个原子提交。
- 提交前本地跑：`cargo fmt`、`cargo clippy -p qraft-gpui --all-targets -- -D warnings`、`cargo test -p qraft-gpui`；涉及共享层再跑根包测试。
- 不删除 Tauri 代码；不改已发布数据格式；不回滚非本轮改动。

---

## 5. 执行记录与验证证据（2026-12-05）

| 项 | 结果 | 命令/证据 |
| -- | ---- | --------- |
| GPUI 编译 | 通过 | `cargo check -p qraft-gpui` |
| 工具覆盖 | 43/43 | `node scripts/check-gpui-tools.mjs` → `43 registered, 43 expected (3 cut) — OK` |
| 单测 | 250 passed / 0 failed | `cargo test -p qraft-gpui` |
| Lint | 通过 | `cargo clippy -p qraft-gpui --all-targets -- -D warnings` |
| 格式 | 通过 | `cargo fmt --check`（workspace） |
| 后端回归 | 通过 | `cargo test`（Tauri 根包 + `qraft-core` + `qraft-runtime`） |
| 启动冒烟 | 7/7 存活 5s、无 stderr | `json_formatter` / `text_editor` / `qrcode_tool` / `video_to_gif` / `png_compressor` / `base64_codec` / `regex_tester` |
| 生成物 | 一致 | `gen-gpui-i18n/theme/catalog --check` |
| 台账 | 非 strict 通过 | `node scripts/check-gpui-ledger.mjs`（逐行证据回填留待 M9） |

### 5.1 已知降级（UI 可见，非静默）

- CAP-07：`video_to_gif` 无真实视频解码（GIF 编码管线完整；mp4/webm 显示明确提示）。
- CAP-08：`text_editor` 无语法高亮/多光标/折叠/跨文件替换（CAP-01 已批准）。
- `regex_tester` 无替换页签（`qraft-core` 仅提供匹配；GPUI 侧不引 `regex` 依赖）。
- 证书/公钥解析为自研最小 DER（覆盖常见 X.509/SPKI/PKCS#8；非常见扩展省略）。
