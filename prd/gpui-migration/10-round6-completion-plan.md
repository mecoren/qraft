# Qraft GPUI 第六轮完整平价计划（v6.0）

> 日期：2026-12-07 · 基线：`main` @ `78f48ae`（第五轮验收归档）+ 工作区在途批次
> 布局 / 页面结构 / 功能以 Qraft Tauri 壳（`apps/desktop-tauri/src/` + `apps/desktop-tauri/src-tauri`）为准；
> 组件工艺、动效时长与性能范式以本地 Argus（GPUI Kit 0.10/0.11 实践）为唯一参照。
>
> 范围口径沿用 2026-12-04 已确认的能力决策：PDF / Office / Markdown 三工具在 GPUI 侧
> 保持砍掉入口（CAP-02/03/04），Monaco 多光标 / 折叠 / Minimap / LSP 保持 CAP-01 已知限制；
> GPUI 交付 = 43 工具 + 4 页面 + 浮层 + 系统集成。本轮不新增 toolId、不改已发布数据契约。

---

## 1. 目标与完成定义（Oracle）

**目标**：把 GPUI 壳从「主路径可用」推进到「可日常替代 Tauri 壳」：关闭第五轮验收记录的
全部用户可见差距，浮层具备 Tauri 同款拖动 / 缩放交互，动效与 Argus 规范对齐，系统集成
（文件关联 / 单实例 / 窗口态 / 更新）闭环，release 性能有可复现实测，产物可直接交付。

| # | 判据 | 验证方式 |
| - | ---- | -------- |
| O1 | 质量门禁全绿：`cargo fmt --check`、`cargo clippy -p qraft-gpui --all-targets -- -D warnings`、`cargo test -p qraft-gpui`、根包 + `qraft-core` + `qraft-runtime` `cargo test`、`pnpm lint`、`pnpm typecheck`、`pnpm test` | 逐条命令退出码 0 |
| O2 | 生成物与台账一致：`gen-gpui-{theme,i18n,about,catalog} --check`、`check-gpui-tools` 43/43、`check-gpui-ledger --strict` | 脚本输出 |
| O3 | 在途第六轮批次（文本比较双栏装饰 / 状态栏键盘导航 / JSON 智能解析）验证并入库 | 389 GPUI 测试 + 截图 |
| O4 | 设置 / 关于浮层支持标题栏拖动、四角缩放、视口 clamp、最小尺寸、会话内位置记忆 | 无头测试 + 手工 |
| O5 | 侧栏折叠 167ms 宽度缓动 + 文字淡出；浮层开合动效遵循 Argus 时长；`reduce_motion` 跳过 | 无头测试 + 截图 |
| O6 | 文件关联注册（HKCU，设置页可开关、可撤销）、单实例转发、popout 状态写回、更新检查信息完整 | 集成测试 + 手工 |
| O7 | 工具审计清单（§4）全部关闭或在 UI 可见地登记；无 `todo!` / `unimplemented!` / 占位文案 | 清单逐项 + `rg` |
| O8 | release 性能：启动 ≤ 第五轮同脚本基线，空闲 RSS < 100MB，空闲 CPU < 0.3%；43 工具冒烟 FAIL 0 | 实测记录 |
| O9 | 全部改动提交到 `main`，`git status` 干净（用户既有改动单独提交） | `git log` / `git status` |

---

## 2. 阶段、节点与时间（自 2026-12-07 起）

> 每个阶段一次独立提交（Conventional Commits 单行中文），阶段内红即修，不把红留到下一阶段。
> 用户本轮明确要求直接进 `main`，不逐步请示。

### R0 在途批次收口（D1 上午，0.5 天）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| R0-1 | 审阅未提交第六轮批次：文本比较双栏 `EditorState` + 行/词装饰 + 滚动同步、状态栏浮层键盘导航、JSON 智能解析（XML/YAML/TOML/JSON5/Properties/URL） | 代码语义与 Tauri 一致 | 代码对照 + `git diff` |
| R0-2 | 全量门禁验证在途批次 | fmt / clippy / 389 GPUI tests / 2217 vitest 全绿 | 命令输出 |
| R0-3 | 提交在途批次；计划入库 | 两个提交：`feat(gpui): …`、`docs(plans): …` | `git log` |

### R1 浮层窗口化交互（D1 下午–D2，1.5 天）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| R1-1 | `OverlayRect` 模型：默认 880×620 / 920×640，最小 520×400 / 560×420，视口留白 16px，居中初始化，窗口 resize 时 clamp | 纯函数单测覆盖 clamp / 初始化 | 单测 |
| R1-2 | 标题栏拖动：左键按下记录起点，遮罩层统一 `on_mouse_move` 分发，位置按视口 clamp，会话内保留 | 拖动后位置正确、不越界 | 无头测试 + 手工 |
| R1-3 | 四角缩放手柄：16×16 命中区，固定对边移动、最小尺寸、视口上限，四向光标 | 四角均可缩放且内容自适应 | 无头测试 + 手工 |
| R1-4 | 关闭再打开保留位置 / 尺寸；主窗口 resize 后浮层不溢出 | 与 `useDialogWindow` 语义一致 | 无头测试 + 手工 |
| R1-5 | 提交 | `feat(gpui): 设置与关于浮层支持拖动和四角缩放` | fmt/clippy/test |

### R2 动效与交互细节（D2，1 天）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| R2-1 | 侧栏折叠：宽度 224↔56 用 167ms ease-out 插值，文字/图标随进度淡出；`reduce_motion` 时直接切换 | 折叠不闪跳，无每帧计时器 | 无头测试 + 截图 |
| R2-2 | 浮层开合：遮罩 + 面板淡入 167ms；Toast 150ms；关闭立即移除（不做退出动画堆积） | 与 Argus 规范一致 | 视觉核对 |
| R2-3 | hover / active / focus token 抽查：侧栏项、标题栏按钮、工具标题栏动作、配置行 | 无样式断裂 | 截图抽查 |
| R2-4 | 提交 | `feat(gpui): 侧栏折叠与浮层开合动效对齐 Argus 规范` | fmt/clippy/test |

### R3 工具功能收口（D3，1.5 天）

> 清单来源：第五轮验收 §4 + 本轮逐工具审计（见 §4 差距表）。只做真实用户可见缺口。

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| R3-1 | 按 §4 表格逐项实现 / 登记，优先 S/M 项 | 每项有 UI 入口与结果 | 单测 + 手工 |
| R3-2 | 输出区「发送到」覆盖剩余文本类工具；菜单键盘可达 | 发送 → 打开目标工具 → 内容到位 | 单测 |
| R3-3 | 提交（可按批次拆多个） | `feat(gpui): …` | fmt/clippy/test |

### R4 系统集成（D3–D4，1.5 天）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| R4-1 | 文件关联：按 `tauri.conf.json` 的 26 组 / 40 扩展名写 HKCU `Software\Classes`（ProgID + OpenWithProgids + Capabilities），设置页可注册 / 撤销并显示状态 | 双击文件打开 GPUI 壳并进对应工具 | 注册表检查 + 手工 |
| R4-2 | popout 状态写回：关闭 popout 时把工具状态交还主窗口（或共享同一实体），主窗口切回不丢输入 | 主窗 → popout 编辑 → 关闭 → 主窗内容保留 | 无头测试 + 手工 |
| R4-3 | 更新检查：显示最新版本、发布日期、下载大小、是否可更新；下载入口沿用 release 资产；失败态可重试 | 与 Tauri 关于页信息一致 | 单测 + 手工 |
| R4-4 | 提交 | `feat(gpui): 文件关联、popout 写回与更新检查收口` | fmt/clippy/test |

### R5 性能（D4，1 天）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| R5-1 | 启动埋点：`QRAFT_GPUI_STARTUP_TRACE=1` 输出 main 各阶段与首帧时间戳（仅环境变量开启） | 日志可定位启动热点 | 实测日志 |
| R5-2 | 按测量结果优化：同步读 config / history / prefs 的串行成本、首帧构建、字体/图标加载 | 内部首帧 ≤ 250ms（本机）或优于第五轮 | 实测 |
| R5-3 | release 3 轮启动 / RSS / 空闲 CPU；大文件与万行列表复测 | 数据写入 `evidence/performance-gpui.md` | 实测记录 |
| R5-4 | 提交 | `perf(gpui): …` / `docs(gpui): …` | fmt/clippy/test |

### R6 视觉核对与验收（D5，1 天）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| R6-1 | 全量门禁（O1/O2） | 全绿 | 命令输出 |
| R6-2 | 截图：标题栏 / 侧栏折叠 / 欢迎 / 设置（拖动后）/ 关于 / 搜索 / 命令面板 / 工具页抽 6 个 | `evidence/r6-*.png` | 目视 + 并排 |
| R6-3 | 43 工具 release 冒烟 | `TOTAL 43 FAIL 0` | 冒烟脚本 |
| R6-4 | 台账回填 + 验证记录 `11-round6-verification.md` + 便携包 | `--strict` 通过 | 脚本 + 文档 |
| R6-5 | 最终提交 | `docs(gpui): 第六轮平价验收与性能证据` | 工作区干净 |

---

## 3. 统一技术规格

- **浮层**：绝对定位在窗口视口内；拖动 / 缩放只改几何，不重建内容；尺寸变化由 flex 内容自适应；
  不做每帧轮询，拖动由指针事件驱动。
- **动效**：只动 GPU 友好属性（宽高 / 透明度 / 位移）；开 167ms、关 83ms、悬停 120ms；
  `cx.reduce_motion()` 时跳过；不引入常驻计时器。
- **列表**：`uniform_list` / `virtual_list`，行高固定，渲染内不做 IO。
- **持久化**：`config.json` 已发布字段与 `tool_prefs.<slot>` 不变；GPUI 专属偏好进 `prefs.json`；
  写入走 runtime 原子存储；hydrate 完成前不覆盖用户操作。
- **i18n**：zh-CN 源 + en-US 同步；新文案先进 `apps/desktop-tauri/src/i18n/locales/**` 再跑 `gen-gpui-i18n.mjs`。
- **测试**：纯逻辑单测放模块内；交互 / 状态用 GPUI 无头测试；视觉用截图对照。
- **提交**：每阶段一次；信息 `feat(gpui): …` / `fix(gpui): …` / `perf(gpui): …` / `docs(gpui): …`。

---

## 4. 工具差距表（R3 输入）

> 状态：`本轮做` / `已在` / `砍掉(决策)`。由第五轮验收 §4 与本轮审计合并；只列用户可见项。

| 区域 | 差距 | Tauri 基准 | GPUI 现状 | 状态 |
| ---- | ---- | ---------- | --------- | ---- |
| 文本比较 | 双栏可编辑 + 行/词装饰 + 滚动同步 | `TextDiffView.tsx` | 在途批次已实现 | 已在(在途) |
| JSON 格式化器 | XML/YAML/TOML/JSON5/Properties/URL 智能识别 | `parseSmart` | 在途批次已实现 | 已在(在途) |
| 编辑器 | 状态栏缩进 / 编码 / EOL / 语言弹层键盘导航 | 原生 select | 在途批次已实现 | 已在(在途) |
| 设置 / 关于 | 可拖动 + 四角缩放 | `useDialogWindow.tsx` | 固定居中 | 本轮做 |
| 侧栏 | 折叠动效 | CSS transition 200ms | 瞬时切换 | 本轮做 |
| popout | 关闭时状态写回主窗 | WebView 状态共享 | keepalive 实体各自独立 | 本轮做 |
| 系统 | 文件关联注册（便携版） | 安装器写注册表 | 仅 argv 解析 | 本轮做 |
| 关于 | 更新检查下载信息 | `useUpdateCheck` | 仅版本状态 + Releases 链接 | 本轮做 |
| PDF / Office / Markdown | 工具入口 | Tauri 提供 | 砍掉（CAP-02/03/04） | 砍掉(决策) |
| Monaco 多光标 / Minimap / LSP | 编辑器能力 | Tauri 提供 | 砍掉（CAP-01） | 砍掉(决策) |

> 本轮审计新增项在此表追加；审计未发现其它用户可见缺口的工具标记「已在」。

---

## 5. 风险与对策

| 风险 | 对策 |
| ---- | ---- |
| 浮层拖动引入每帧重绘抖动 | 只在指针移动时改几何，`cx.notify()` 合并；不重建工具实体 |
| 文件关联写注册表影响系统 | 只写 HKCU、写前确认、提供撤销；不改 HKLM / 默认程序关联 |
| popout 共享实体跨窗口渲染限制 | 先写探针验证 GPUI 是否允许同一实体双窗口；不允许则快照回写 |
| 启动优化误伤正确性 | 埋点先测再改；配置读取保持完整语义，延迟只针对设置页字体等非首帧数据 |
| 并行构建锁 | 编译串行；子代理只读审计，不跑 cargo |

---

## 6. 验证命令

```bash
cd apps/desktop-tauri/src-tauri
cargo fmt --check
cargo clippy -p qraft-gpui --all-targets -- -D warnings
cargo test -p qraft-gpui -p qraft-runtime -p qraft-core
cargo test
cd ..
node scripts/gen-gpui-theme.mjs --check
node scripts/gen-gpui-i18n.mjs --check
node scripts/gen-gpui-about.mjs --check
node scripts/gen-gpui-catalog.mjs --check
node scripts/check-gpui-tools.mjs
node scripts/check-gpui-ledger.mjs --strict
pnpm lint && pnpm typecheck && pnpm test
CARGO_TARGET_DIR=C:/qraft-target cargo build -p qraft-gpui --release
```

## 7. 回退

- 回退单位是提交；Tauri 壳与 `apps/desktop-tauri/src/` 前端零改动。
- 删除 `qraft-gpui.exe` / `prefs.json` / 注册表项即可回到 Tauri 版。
- 数据层只新增 GPUI 专属槽位，`config.json` 其它字段原样保留。

## 8. 执行进度（2026-12-07）

- R0 完成：在途第六轮批次（`e486535`）与计划入库。
- R1 完成：设置 / 关于拖动、四角缩放、clamp、会话内几何（`3a25775`）。
- R2 完成：侧栏 167ms 折叠、遮罩 167ms 淡入、`reduce_motion` 跳过（`2b8c36e`）。
- R3 部分完成：文件哈希、IP 归属地、Cron 时区/描述/历史时间（`553e575`）；
  JWT 状态与分节复制、进制逐项复制、二维码 SVG、CSV/TSV 下载、Base64 错误定位
  （`4155320`）；IPv4 子网划分（`f7ca603`）。
- R4 部分完成：便携版文件关联（HKCU、可撤销）与更新包信息（`d5bf8c9`）；
  popout 状态写回未实现，已登记在 `11-round6-verification.md` §4。
- R5 完成：启动埋点（`QRAFT_GPUI_STARTUP_TRACE[_FILE]`）；发现并修复高 DPI 窗口/
  浮层/分栏单位换算与截图脚本 DPI 感知问题；release 实测写入 `11` 与
  `evidence/performance-gpui.md`。
- R6：门禁、冒烟、截图与最终提交按 `11-round6-verification.md` 收口。
- 未纳入本轮且已登记的差距见 `11` §4（json_formatter 多文档 pin/重命名/关闭确认、
  text_compare 内联 diff、image_metadata EXIF、certificate_decoder 扩展/ASN.1、
  sql_formatter 真方言、xsd 完整校验、png 批量、regex flags 等）。
