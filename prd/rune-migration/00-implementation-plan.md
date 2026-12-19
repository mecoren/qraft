# desktop-rune 实施计划（rune + rune-kit 复刻 Qraft）

> 2026-12-10 · 目标：在 `apps/desktop-rune` 用 rune / rune-kit 交付可运行的 Qraft 桌面版。
> 基准：**布局与功能以本仓库 GPUI/Tauri 版为准**；**工艺、动效、性能、响应与资源占用以 Argus 为质量基准**（与 `prd/gpui-migration` 各轮同口径）。
> 唯一 UI 真相源：`apps/desktop-gpui`（布局/交互）+ `prd/gpui-migration/baseline/*.png`（Tauri 像素基准）。
> 完成条件（Oracle）：`cargo build` 可执行、`cargo fmt --check` / `cargo clippy -D warnings` / `cargo test` 全绿、46 工具目录与 GPUI 版一致且全部可进入执行、壳层/页面/浮层 1:1 验收脚本退出码 0、无 TODO/占位符。

## 0. 基准解释（消除歧义）

需求 #3 与 #4 的「基准」并不冲突，按仓库既有口径执行（见 `.goal-loop-ledger.md` 前几轮目标行）：

- **布局 / 信息架构 / 工具集**：以 Qraft 的 GPUI/Tauri 版为准（1200×800、224px 侧栏、32px 标题栏、8 大分类、46 工具）。
- **工程工艺 / 动效节奏 / 性能 / 资源占用**：以 Argus 为唯一质量基准（首帧、RSS、空闲 CPU、交互弹性、Toast/浮层出入场）。
- **实现技术**：rune + rune-kit（2026-12 本地源码 `D:\DevTools\project\rune-dev`），不引入 GPUI/Tauri/WebView。

## 1. 架构

```
apps/desktop-rune/                 # 独立 Cargo 包（自己的 workspace 根）
  Cargo.toml                       # rune/rune-kit 路径依赖 + crates.io patch（与 rune-dev 同 rev）
  apps/desktop-tauri/src/
    main.rs                        # AppSpec + 自定义 Titlebar + 窗口参数
    app/                           # AppState、路由、浮层、快捷键、后台任务
      mod.rs state.rs action.rs keys.rs persistence.rs
    theme.rs                       # 7 套 qraft 调色板 → rune-kit Kit（含自定义强调色）
    i18n.rs                        # zh-CN 源 / en-US 补全（编译期静态表）
    catalog/                       # 46 工具元数据（从 gpui 生成物同步，单一来源）
      mod.rs generated.rs icons.rs
    ui/
      titlebar.rs sidebar.rs welcome.rs history.rs extensions.rs
      tool_panel.rs tool_card.rs toast.rs
      settings.rs about.rs palette.rs search.rs clipboard_bar.rs
    tools/
      mod.rs                       # ToolState + ToolSpec + 执行调度
      fields.rs                    # ConfigSection/ConfigRow/字段控件（对齐 qraft 配置栏标准）
      layout.rs                    # 双栏编辑器卡片 / 结果卡片 / 空态
      run.rs                       # id → 纯函数执行（后台线程 + AppHandle 回写）
      batch_a.rs … batch_c.rs      # 按工具族的执行逻辑
    logic/                         # 从 qraft-gpui 移植的纯逻辑（保留出处注释）
  tests/                           # headless runtime 单测（view/tree/输入）
  scripts/check.sh                 # fmt + clippy + test + 目录一致性
```

### 依赖边界

- `rune` + `rune-kit`：全部 UI/交互/动效/文本/图片。
- `qraft-core`（路径依赖）：8 个有 `backend_id` 的工具走同一 Rust 工具引擎（Base64/JSON/JWT/Hash/Regex/Timestamp/TOML/UUID/Color/Folder）。
- 其余工具：移植 `qraft-gpui/src/logic/` 的纯逻辑（aes/hmac/html/cron/ipv4/json_csv/json_formats/list/password/number_base/xml/yaml/sql/lorem/ulid/nanoid/xsd/image_meta 等），UI 不在视图里写规则。
- 不依赖 GPUI、Tauri、WebView、JS。

### 数据契约

- `%APPDATA%\cn.wait.qraft.rune\prefs.json`：语言、调色板、收藏、最近、侧栏、字体、快捷键、窗口态；与 Tauri/GPUI 的已发布文件隔离，绝不改写。
- `%APPDATA%\cn.wait.qraft.rune\history.jsonl`：与 Tauri `history.jsonl` 同字段（tool_id/input_summary/output_summary/timestamp/duration_ms）。
- 配置解析失败一律回退默认值，不阻塞启动。

## 2. 阶段与节点

时间节点为「工作日/工时段」的相对估算；每个节点以其验证命令退出码为准，不以「代码写完」为准。

### P0 基础设施（0.5 天）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P0-1 | `apps/desktop-rune` 包 + rune/rune-kit 路径依赖 + crates.io patch | `cargo check` 退出码 0，窗口可开 |
| P0-2 | 自定义标题栏 + 1200×800/最小 800×600 + 系统暗色跟随 | 真机截图；`--snap` 可出 PNG |
| P0-3 | 质量脚本 `scripts/check.sh` | `fmt --check`/`clippy -D warnings`/`test` 全 0 |

### P1 壳层（2 天）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P1-1 | 主题引擎：7 套调色板 + 自定义强调色 + 明暗解析 | 7 套 headless 截图与 Tauri 基准同色值；token 单测 |
| P1-2 | i18n：zh-CN/en-US 全量键 | 切换语言后壳层无中文残留（en 模式）；键缺失单测 |
| P1-3 | prefs + history 持久化 | 重启保留收藏/最近/主题；损坏 JSON 回退默认 |
| P1-4 | 侧栏：所有工具/分类展开/收藏/最近/折叠 rail/底部设置/关于 | 224↔56 动画 167ms；点击路由正确 |
| P1-5 | 标题栏：折叠按钮、搜索框、工具标题、弹出按钮、窗口按钮留白 | 截图对齐 `tauri-welcome.png` |
| P1-6 | 欢迎页：Hero/KPI 4 卡/最近/全部分类工具卡 | 截图对齐；卡片 hover 上移+光晕 |
| P1-7 | Toast 总线（4s、双行、上限 4） | 单测 + 截图 |

### P2 工具框架（2 天）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P2-1 | ToolSpec/ConfigField/ToolState 数据驱动框架 | 46 条目全部可渲染配置栏 |
| P2-2 | 双栏编辑器卡片（标题 26px/状态栏/复制/清空/执行） | 与 `tauri-tool-base64.png` 对齐 |
| P2-3 | 执行链路：后台线程 + AppHandle 回写 + 超时/错误展示 | 大输入不卡 UI；错误可读 |
| P2-4 | 快捷键：Ctrl+Enter 执行、Ctrl+Shift+C 复制、F7 差异导航 | headless 输入测试 |
| P2-5 | 空态/拖放/文件选择/剪贴板粘贴 | 双向居中空态；拖入文本文件路由正确 |

### P3 工具批次（5 天，43 项；R19 已补至 46 项）

| 批次 | 工具 | 验收 |
| --- | --- | --- |
| A 编码/解析（12） | Base64、证书解码、公钥解析、GZip、HTML、JWT、Basic Auth、Regex、XSD、JSON 格式化/压缩、JSON 修复 | 每工具 ≥1 个语义单测 + 截图 |
| B 格式化/生成（18） | SQL/XML/YAML/TOML、Hash、Lorem、密码、QR、UUID/ULID/NanoID、HMAC、OTP、AES、进制、时间戳、Cron、色彩转换 | 同上；生成类有参数校验 |
| C 图像/文本/系统（13） | 色盲模拟、图片转换、PNG 压缩、图片元数据、视频转 GIF、文本比较、列表比较、重复检测、文件夹分析、文本编辑器、JSON-CSV、IP 解析、IPv4 子网、JSON 数组表格 | 文件通道；大文件后台执行；进度/取消 |
| 边界 | PDF/Office/Markdown 在 R19 恢复为 CAP-B 只读实现 | 目录 46/46 一致性脚本 |

### P4 页面与浮层（1.5 天）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P4-1 | 设置浮层 5 分区（主题/字体/通用/工具/快捷键）+ 拖拽/四角缩放/遮罩 | 截图对齐 `tauri-settings-*.png` |
| P4-2 | 关于浮层 4 分区（信息/更新日志/许可/开源组件） | 截图 + 版本号来源 |
| P4-3 | 历史页（按时间倒序、清空确认、点击重开） | 数据文件回读 |
| P4-4 | 扩展页（内置模块清单、搜索、开关） | 截图 |
| P4-5 | 命令面板（Ctrl+P，分组/键帽/初始无选中） | 键盘全路径 |
| P4-6 | 全局搜索（Ctrl+Shift+F，工具/设置/页面，命中高亮） | 文本/功能两种模式 |
| P4-7 | 剪贴板智能检测条（opt-in，窗口激活触发） | 真实剪贴板验证 |

### P5 系统与性能（1 天）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P5-1 | 文件对话框、拖放、打开/定位文件、单实例 | 真机操作 |
| P5-2 | 窗口状态（尺寸/位置/最大化）持久化 | 重启还原 |
| P5-3 | 性能：首帧 ≤550ms（debug 不计，release 计）、RSS ≤120MB、空闲 CPU ≤1% | `scripts/perf.ps1` 三轮取中位 |
| P5-4 | 46 工具 headless 冒烟 ×2 | `TOTAL 46 FAIL 0` |

### P6 验收与交付（0.5 天）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P6-1 | 全量门禁 | 见 §3 |
| P6-2 | 验收文档 `01-acceptance.md`（差异登记、性能读数、截图清单） | 两遍冒烟通过 |
| P6-3 | 提交：每个大阶段一笔 Conventional Commit（中文），合并主分支 | `git status` 干净 |

## 3. 质量门禁（提交即绿）

```bash
cd apps/desktop-rune
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
node ../../scripts/check-rune-tools.mjs        # 46/46 目录一致性
cargo run --release -- --snap ... --scene ...  # headless 截图
```

- clippy 级别沿用 qraft：`all=deny`，`pedantic/nursery/unwrap_used/expect_used/panic/todo=warn`，`dbg_macro/print_stdout=deny`。
- 测试策略：视图用 `rune::Runtime` headless（tree 断言 + 指针/键盘脚本），逻辑函数普通单测；不引入 GPUI。
- 截图证据留在本地（`.gitignore`），`evidence/` 只提交 `.md`。

## 4. 工具实现矩阵（首批范围）

- 文本类统一「配置卡 + 左输入/右输出」；生成类「配置卡 + 单栏结果」；文件类增加选择/拖放/另存。
- 优先保证：输入 → 执行 → 输出 → 复制/清空 全链路；错误信息带行列（JSON/XML/YAML）。
- 复杂交互后置但不留假按钮：JSON 树、图片预览、Diff 装饰在对应批次实现；未实现的能力不渲染入口。
- 从 GPUI 移植的逻辑保留「与 Tauri 同语义」的出处注释；UI 文案全部双语。

## 5. 风险与对策

| 风险 | 对策 |
| --- | --- |
| rune 为预发布 API，路径依赖与 patch 版本漂移 | 固定 `rune-dev` 快照；Cargo.lock 入库；`scripts/check-rune-pins` 校验 |
| 46 工具 UI 体量（GPUI 4.7 万行） | 数据驱动框架 + 逻辑移植；按批次交付，复杂视图后置并登记 |
| rune-kit 组件尺寸与 qraft 设计稿差 1–2px | 用 `Kit::metrics` 覆盖（行高/控件高度/圆角），截图逐像素对照 |
| 中文/等宽字体 | `AppSpec.families = ("Segoe UI", "Cascadia Code")`，缺字走系统 CJK 回退 |
| 首帧性能 | release + `font_smoothing` 默认、主题静态表、工具懒加载（按需构造视图状态） |
| 与 Tauri 数据互相污染 | 独立 `cn.wait.qraft.rune` 目录，只读不写旧文件 |

## 6. 任务看板（执行顺序）

1. P0-1 → P0-2 → P0-3（提交 `feat(rune): 脚手架与窗口基线`）
2. P1-1 → P1-3 → P1-4 → P1-5 → P1-6 → P1-7（提交 `feat(rune): 壳层与主题`）
3. P2-1 → P2-3 → P2-2 → P2-4（提交 `feat(rune): 工具框架`）
4. P3-A → P3-B → P3-C（每批一笔提交）
5. P4-1…P4-7（提交 `feat(rune): 页面与浮层`）
6. P5-1…P5-4（提交 `feat(rune): 系统集成与性能`）
7. P6（提交 `docs(rune): 验收记录`）

每个节点完成后在本文件勾选，并在 `.goal-loop-ledger.md` 追加一行「改动 / 验证 / 结果 / 下一步」。

## 7. 执行状态（2026-12-11）

| 阶段 | 状态 | 证据 |
| --- | --- | --- |
| P0 基础设施 | ✅ | `cargo check`/窗口快照；`scripts/check.sh` |
| P1 壳层 | ✅ | 欢迎/侧栏/标题栏/主题/双语截图；prefs/history 持久化 |
| P2 工具框架 | ✅ | 46 工具 headless 渲染；后台执行 + AppHandle 回写；文件通道 |
| P3 工具批次 | ✅（视频待真机样本） | `tools::tests` 覆盖全部工具；图片/二维码/证书/公钥/XSD/视频编码链路 |
| P4 页面与浮层 | ✅ | 设置/关于/历史/扩展/命令面板（分组）/搜索（分组+行内高亮）/剪贴板条截图 |
| P5 系统与性能 | ✅ | 单实例；Mica；窗口位置/尺寸/最大化还原；release 读数见验收文档 |
| P6 验收与交付 | ✅ | `01-acceptance.md`；`git status` 干净 |

## 8. 第十八轮补充（审计驱动的 1:1 收口）

对 GPUI 参考实现逐项审计后新增：

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| R18-1 | Windows 11 Mica（结构层透明度）、窗口位置/尺寸/最大化还原、QR SVG 导出 | `176` tests；真机截图与 `prefs.json#window` |
| R18-2 | 命令面板分组（剪贴板/工具/操作，48px 行 + 描述 + 分类徽标）、搜索功能分组 + 文本逐行命中高亮 + 替换 | `178` tests；`r18-palette/search/search-text` 截图 |
| R18-3 | 文本编辑器多标签（打开列表/标签条/面包屑）、rune-kit 语法高亮、查找替换、标签持久化 | `180` tests；`r18-editor3/editor-find` |
| R18-4 | 关于页手动更新检查（`latest.json` 版本/说明/前往下载；不自动安装） | 联网测试；`r18-about` |
| R18-5 | 侧栏 167ms 折叠动画、工具卡悬停上移/光晕/图标缩放 | `r18-sidebar-strip/hover`；`183` tests |

仍保留的框架边界见 `01-acceptance.md` §5（popout、行号/多光标、自动安装）。

## 9. 第十九轮（目录 46 项：恢复 PDF / Office / Markdown）

GPUI 在第十八轮把目录从 43 恢复到 46；rune 壳按同一清单补齐最后三个入口，逻辑继续
用 `#[path]` 复用 `apps/desktop-gpui/src/logic/{pdf,office,markdown}.rs`，不复制规则。

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| R19-1 | `catalog` 移除三工具过滤；目录/侧栏/欢迎/搜索/46 工具渲染测试同步 | `catalog_has_exactly_46_tools`；`every_tool_opens_and_renders` 46/46 |
| R19-2 | PDF 阅读器：打开/上一页/下一页/复制本页/导出全文、元数据条、页面列表 + 页文本、拖放/文件关联 | `r19-pdf.png`；PDF 最小样例解析测试 |
| R19-3 | Office 查看器：xlsx 工作表标签 + 网格、docx 块、pptx 大纲、旧格式指引、CSV/文本导出 | `r19-office.png`；共享逻辑 6 项 Office 测试 |
| R19-4 | Markdown 编辑器：源码高亮、受限预览（标题/列表/表格/代码/引用）、12 个格式化动作、打开/保存/另存为、Ctrl+S/B/Alt+1/2 | `r19-markdown2.png`；共享逻辑 9 项 Markdown 测试 |
| R19-5 | 滚动容器调用顺序修正（`.child` 在 `.scroll_bar` 之前），预览/表格/页面列表顶端对齐 | 截图；`210 passed` |
| R19-6 | 壳层/工具页 1:1：关于左导航 920×640、设置 880×620 + 选中勾、命令面板 768×560 底栏键帽/结果数、搜索模式左置 + 关闭按钮 + 底栏、欢迎 Hero 图标盒、通用工具页单卡（配置区 + 无边框分栏） | `r19-about-nav/palette/search/welcome/base64-card` 截图；`210 passed` |
| R19-7 | release 性能复测：应用内首帧 291–477ms、外部可见 0.85–1.25s、RSS 133–138MB、稳定空闲 CPU 0–0.16%；46 冒烟 ×2 | `scripts/gpui-argus-perf.ps1` 5 轮 + `QRAFT_RUNE_TIMING=1` 3 次；`TOTAL 46 FAIL 0` ×2 |

框架边界：PDF 不渲染页面位图、Office 不还原版式、Markdown 不执行 Mermaid/KaTeX/内联 HTML；
Office 网格视图最多渲染 200 行，导出包含全部已解析行。

## 10. 第二十轮（壳层/浮层工艺收口：Argus 档动效与布局）

以 GPUI 版为布局/交互真相源、Argus 为工艺基准，逐项审计后的收口。

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| R20-1 | 侧栏 52px 头部（32px 折叠按钮 + 实时搜索/清空/空态）、收藏平铺、分类去数量与重复编辑器、28px 缩进、3×20 渐变选中条、sidebar-accent 主题 token、折叠态 36px 图标轨（展开/首页/编辑器/分类/设置/关于）、右键收藏/上移/下移 | `r20-welcome` 截图；`212 passed` |
| R20-2 | 标题栏回归 GPUI 形态（品牌 + 居中工具名，搜索移入侧栏）；工具页分栏可拖动、双击复位、最小 180px；执行/复制/清空统一 26px ghost 动作；输出 header 显示状态 | `r20-base64` 截图；拖动与双击手测 |
| R20-3 | Toast 类型化（success/info/error 色条 + 图标）、356px、16px 内边距、12px 圆角、250ms 滑入/167ms 滑出、悬停暂停停留计时；失败/信息调用点接入类型 | `r20-toast` 截图；`212 passed` |
| R20-4 | 欢迎页 KPI 上移 24px、图标盒 40、数值 24/700 primary、21 字重层级、收藏区、反馈栏、工具卡 72px/44px 图标/圆角 12/光晕常驻淡入 | `r20-welcome` 截图 |
| R20-5 | 历史页 40px 表头 + ghost 清空、56px 行、单条摘要等宽、相对时间、↑/↓/Enter 键盘选择与滚动到选中、进入页面读盘一次（渲染不再读盘） | `r20-history` 截图；`212 passed` |
| R20-6 | 扩展页居中 768 内容列、40px 图标头、内置扩展卡（分类行 + 数量）、第三方扩展说明卡 | `r20-extensions` 截图 |
| R20-7 | 关于数据驱动：复用 `desktop-gpui/src/about/generated.rs` 的 30+ 版本可折叠日志、许可表、前端/Rust 组件页签；关于/设置 chrome 对齐（左导航 176/208、48px 表头、muted 表头带、24px 内容边距、设置分区卡） | `r20-about*`、`r20-settings` 截图 |
| R20-8 | 浮层 0.96→1 缩放 + 淡入（250ms/167ms）、遮罩 167ms、页面切换 250ms/24px、窗口尺寸下限 clamp；全局焦点环跟随主题；滚动条 4→6px/min 17 | 截图；`212 passed` |
| R20-9 | 性能：release `strip = "symbols"`、Windows GUI 子系统（不再闪控制台）、主题/Kit 每帧缓存、启动计时写 `%TEMP%\qraft-rune-start.log`、历史页不再逐帧读盘 | 二进制体积/启动读数见验收文档 |
| R20-10 | 回归：fmt/clippy/test、46 工具渲染 ×2、关键场景截图、验收与看板回填 | 全绿 |


## 11. 第二十二轮（编辑器工作区 1:1 与 Office 虚拟化）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| R22-0 | 恢复缺失的 rune-dev 快照（`3510090`）并适配新 API；补齐测试证书夹具；1.99.1 工具链修复 | `cargo check --all-targets`、`cargo test` 绿 |
| R22-1 | 编辑器命令层：`Ctrl+Shift+L/K/D`、`Alt+↑/↓`、`Ctrl+/`、`Alt+点击` 加光标 | 纯函数单测 + `TextEdit` 断言 |
| R22-2 | 文件夹树：打开/关闭根、展开、开文件、右键新建/重命名/删除、持久化与标签路径迁移 | 模型单测 + `editor-tree3.png` |
| R22-3 | 脏标签关闭确认（按标签与窗口两个入口） | 状态机单测 + `editor-dirty.png` |
| R22-4 | 外部修改探测（2s 节流、重新加载/忽略） | `editor-external.png` |
| R22-5 | Office 表格 `virtual_rows` 虚拟化（解析上限 2000 行） | 300 行 xlsx 截图 `office-virtual2.png` |
| R22-6 | 全量门禁、46 工具冒烟 ×2、release 性能复测 | 见 `01-acceptance.md` §10 |
