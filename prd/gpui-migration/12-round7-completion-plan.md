# Qraft GPUI 第七轮「完全成熟度」收口计划（v7.0）

> 日期：2026-12-07 · 基线：`main` @ `1e77dcf`（第六轮验收归档，`cargo test -p qraft-gpui` 403 passed）
>
> 口径（沿用 2026-12-04 能力决策与第五/六轮已确认解释）：
>
> - **布局 / 页面 / 功能以 Qraft Tauri 壳为准**（`apps/desktop-tauri/src/` + `apps/desktop-tauri/src-tauri`）；
> - **组件工艺、动效时长、交互质感、运行时性能范式以本地 Argus（GPUI Kit 0.11 实践）为唯一参照**；
> - PDF / Office / Markdown 三工具保持砍掉入口（CAP-02/03/04）；Monaco 多光标 / 折叠 / Minimap / LSP
>   保持 CAP-01 已知限制；不新增 toolId，不改已发布数据契约。
>
> 本轮目标：把第六轮验收 §4 登记的全部用户可见差距关闭，完成 43 工具 + 4 页面 + 浮层的
> UI 偏差审计，性能达到可日常替代 Tauri 壳的水平，产出可直接运行的 release 产物。

---

## 1. 完成定义（Oracle，可客观检查）

| # | 判据 | 验证方式 |
| - | ---- | -------- |
| O1 | 质量门禁全绿：`cargo fmt --check`、`cargo clippy -p qraft-gpui --all-targets -- -D warnings`、workspace clippy、`cargo test -p qraft-gpui`、`cargo test -p qraft-core -p qraft-runtime`、根包 `cargo test`、`pnpm lint`、`pnpm typecheck`、全量 `pnpm test` | 每条命令退出码 0；测试计数写入验收文档 |
| O2 | 生成物一致：`gen-gpui-{theme,i18n,about,catalog} --check`、`check-gpui-tools` 43/43、`check-gpui-ledger --strict` | 脚本输出 |
| O3 | 第六轮 §4 差距全部关闭或转为「已确认砍掉」：json_formatter 多文档、text_compare 内联、regex 补全、image_metadata 全量、certificate_decoder 扩展、sql_formatter 真方言、xsd 真校验、png 批量、popout 写回 | 差距表逐项 + 单测 + UI 入口 |
| O4 | UI 偏差审计：43 工具 + 4 页面 + 4 浮层按 Tauri 布局契约逐项核对，审计表无「待修」项 | `13-round7-ui-audit.md` + 截图 |
| O5 | 无占位：`rg -n "todo!|unimplemented!|TODO|FIXME|占位|placeholder"` 在 `qraft-gpui/src`（排除 i18n 生成物）无生产代码命中 | 命令输出 |
| O6 | 性能（release，本机 175% DPI）：启动内部首帧 3 轮中位数 ≤ 550ms；空闲 RSS ≤ 100MB；10s 空闲 CPU ≤ 1.0%；43 工具冒烟 `FAIL 0` | 实测记录 + 冒烟脚本 |
| O7 | 交付物：release 便携包重建（exe + README + VERSION），验收文档 `14-round7-verification.md` 落库 | 产物路径 + `--check` |
| O8 | 全部改动提交 `main`（每阶段一次提交），`git status` 干净 | `git log` / `git status` |

---

## 2. 阶段、节点与时间

> 时间节点自 2026-12-08 起估算；每阶段一次独立提交，阶段内红即修，不把红留到下一阶段。
> 用户本轮明确要求直接进 `main`，不逐步请示。

### R7-0 基线与计划（D1 上午，0.5 天）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| 0-1 | 记录基线：GPUI 403 测试、clippy、fmt、43/43、生成物 | 数据写入本文件 §6 | 命令输出 |
| 0-2 | 三路盘点（Tauri 目标行为 / GPUI 现状 / Argus 范式）落成本计划 §4 差距表 | 差距表逐项有 Tauri 参照与 GPUI 现状 | 人工核对 |
| 0-3 | 计划提交 | `docs(plans): 第七轮完全成熟度收口计划` | `git log` |

### R7-1 JSON 格式化器多文档（D1 下午–D2 上午，1 天）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| 1-1 | 文档固定（pin）：固定置顶、固定状态持久化、关闭固定文档走确认 | 与 Tauri 同语义 | 单测 + UI |
| 1-2 | 文档重命名：右键/双击标题进入行内编辑，空名回退、重名拒绝 | Enter 提交、Esc 取消 | 单测 |
| 1-3 | 关闭确认：非空且未保存文档弹三选（保存 / 不保存 / 取消）；固定文档二次确认 | 状态机覆盖批量关闭 | 单测 |
| 1-4 | 每文档独立缩进：新建继承全局，单文档覆盖，切换文档 UI 同步 | 与 Tauri `indentOverride` 同语义 | 单测 |
| 1-5 | 持久化兼容：`tool_prefs.json_formatter_docs_v1` 新旧字段缺省迁移 | 旧数据可读 | 单测 |
| 1-6 | 提交 | `feat(gpui): JSON 格式化器多文档固定/重命名/关闭确认` | fmt/clippy/test |

### R7-2 文本比较内联 + 正则补全（D2，1 天）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| 2-1 | 文本比较内联视图：并排 / 内联分段控件，内联按对齐行渲染 `-`/`+`/上下文，差异行红绿底，修改侧可编辑 | 与 Tauri `inlineMode` 观感一致 | 单测 + 截图 |
| 2-2 | 内联模式与导航/只看差异/统计联动；同步滚动开关；只看差异在编辑器中隐藏未变更行（保留 3 行上下文） | 模式切换不丢内容 | 单测 |
| 2-3 | 正则 flags 补全：`g/i/m/s/x/U/u/y/R` 九枚与 Tauri 同排布；U/R 映射 `swap_greed`/`crlf`，g/u/y 接受但忽略 | 与后端 flags 契约一致 | 单测 |
| 2-4 | 正则截断徽标（文本 1MB / 匹配 5000）+ 错误列定位（`@N` + 点击聚焦选中）+ 匹配列表 200 条先渲染可继续加载 | 与 `regex_live` 输出字段同义 | 单测 |
| 2-5 | 正则 Unit tests 模式：用例增删、Should match 断言、运行统计、pattern 无效提示 | 与 Tauri 同语义 | 单测 |
| 2-6 | 正则 Tools 模式：六语言代码生成 + 解释树（token 级） | 可复制、可读 | 单测 |
| 2-7 | 提交 | `feat(gpui): 文本比较内联视图与正则模式补全` | fmt/clippy/test |

### R7-3 图片元数据 + 证书解码（D3，1 天）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| 3-1 | `image-metadata` 纯函数库移植：PNG chunk 表（≤200）、JPEG EXIF 30 项白名单（IFD0 + ExifSubIFD）、WebP/GIF/BMP 容器头、tEXt/zTXt/iTXt、DPI/透明/帧数/背景 | 字段与 Tauri `image-metadata-utils.ts` 同义 | 单测（真实样本） |
| 3-2 | 报告视图：文件 / 结构 / EXIF / 文本 / chunk 分节 + 一键复制报告 | 与 Tauri 分节一致 | 单测 + 截图 |
| 3-3 | 证书扩展：SAN、KeyUsage、EKU、BasicConstraints 摘要；其余扩展列类型 + critical；自签名判断 | 与 Tauri `@peculiar/x509` 展示同义 | 单测（真实证书） |
| 3-4 | ASN.1 原文视图 + 整份报告复制（不含 ASN.1 与 PEM） | 与 Tauri 复制格式同义 | 单测 |
| 3-5 | 提交 | `feat(gpui): 图片元数据全量解析与证书扩展补全` | fmt/clippy/test |

### R7-4 PNG 批量 + SQL 方言 + XSD 真校验（D3 下午–D4，1.5 天）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| 4-1 | PNG 批量队列：≥2 文件入队、逐项状态、统一参数、批量压缩/下载/清空、汇总 | 与 Tauri `image-batch` 同语义 | 单测 |
| 4-2 | PNG 参数对齐：OxiPNG 1/2/4/6 等级 + 有损固定 64/128/192/255 四档 + Floyd 抖动 | 与 `media/png.rs` 参数一致 | 单测 |
| 4-3 | SQL 真方言：接入 `sqlformat`（Generic/PostgreSQL/SQL Server 映射），12 方言选项、关键字大小写、缩进/Tab、minify；改为实时格式化 | 与 npm `sql-formatter` 同档（差异登记） | 单测 |
| 4-4 | XSD 真校验：接入 `xsd-schema`（纯 Rust XSD 1.0），错误列表 + 行号，400ms 防抖，XML/XSD 分侧预检 | 合法/非法样本判定与 libxml2 一致 | 单测（合法/非法样本） |
| 4-5 | 提交 | `feat(gpui): PNG 批量、SQL 方言与 XSD 校验` | fmt/clippy/test |

### R7-5 壳层 popout 与系统集成（D4 下午，0.5 天）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| 5-1 | popout 状态共享：验证同一 `Entity<ToolView>` 双窗口渲染；可行则主窗/popout 共享实体，不可行则快照回写 | 主窗 → popout 编辑 → 关闭 → 主窗内容保留 | 无头测试 + 手工 |
| 5-2 | popout 关闭回写与主窗切回一致；不重复创建实体 | 切回不丢输入/选项 | 单测 |
| 5-3 | 单实例文件转发、文件关联、更新检查回归 | 与第六轮一致 | 冒烟 |
| 5-4 | 提交 | `feat(gpui): popout 状态共享与系统集成回归` | fmt/clippy/test |

### R7-6 UI 偏差审计与修正（D5，1 天）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| 6-1 | 43 工具逐项对照 Tauri：配置栏（caption 微标签 / h-7 / 分段控件）、主区左右分栏契约、26px 标题栏、空态双向居中、状态栏 | 审计表逐项「一致 / 已修 / 已登记差异」 | `13-round7-ui-audit.md` |
| 6-2 | 4 页面 + 4 浮层：标题栏、侧栏、欢迎、历史、扩展、设置、关于、搜索、命令面板 | 同上 | 截图 |
| 6-3 | hover / active / focus / 动效抽查：遮罩 167ms 线性；浮层 250ms 96% 缩放入场 + 83ms 淡入、167ms 退场；Toast 250ms 滑入 / 167ms 退场 / 2.5s 停留；菜单 167ms；`reduce_motion` 直落 | 与 Argus 规范一致，无样式断裂 | 截图 + 无头测试 |
| 6-4 | 修正本轮发现的所有可修偏差 | 审计表无「待修」 | fmt/clippy/test |
| 6-5 | 提交 | `fix(gpui): UI 偏差审计修正` | fmt/clippy/test |

### R7-7 性能与最终门禁（D6，1 天）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| 7-1 | 启动埋点复测，按热点优化（字体枚举 / 首帧构建 / 同步 IO） | 内部首帧中位数 ≤ 550ms | 实测 trace |
| 7-2 | release 3 轮：启动、RSS、空闲 CPU；大文件/长列表复测 | 达 O6 指标 | 性能记录 |
| 7-3 | 全量门禁（O1/O2）+ 43 工具冒烟两轮 | `TOTAL 43 FAIL 0` ×2 | 命令输出 |
| 7-4 | 验收文档 `14-round7-verification.md` + 截图 + 便携包重建 | 产物与文档落库 | 人工 + 脚本 |
| 7-5 | 最终提交 | `docs(gpui): 第七轮验收与性能证据` | `git status` 干净 |

---

## 3. 统一技术规格

- **UI 契约**：配置区 `ConfigSection + ConfigRow` caption 模式；主区 `ResizablePanelGroup` 左右分栏；
  非编辑器结果面板三层结构（外壳 / 26px 标题栏 / 滚动内容）；空态双向居中；控件 `h-7 text-xs`。
- **动效**：只动宽度 / 透明度 / 位移；开 167ms、关 83ms、悬停 120ms；`reduce_motion` 直接切换；
  不引入常驻计时器。
- **列表**：`uniform_list` / `virtual_list` 固定行高，渲染内不做 IO；长文本 `min_w_0 + truncate`。
- **持久化**：`config.json` / `tool_prefs.<slot>` 已发布结构不破坏；新字段 `serde(default)`；
  hydrate 完成前不写盘。
- **i18n**：先改 `apps/desktop-tauri/src/i18n/locales/**` 与 catalog 字面量，再跑 `gen-gpui-i18n.mjs`；zh/en 同步。
- **依赖**：新增 Rust 依赖必须 Tauri-free、可离线编译、无 C 工具链；先评估 crate 体积与许可证。
- **测试**：纯逻辑单测 + GPUI 无头测试；真实样本文本/图片/证书放 `tests/fixtures` 或内联字节。
- **提交**：每阶段一次，单行 Conventional Commits 中文描述。

---

## 4. 差距表（R7 输入）

> 来源：第六轮验收 §4 + 本轮盘点。只列用户可见项；「砍掉(决策)」不再纳入。

| 区域 | 差距 | Tauri 基准 | GPUI 现状 | 本轮 |
| ---- | ---- | ---------- | --------- | ---- |
| json_formatter | 文档固定 / 重命名 / 关闭确认（一律弹）/ 每文档缩进 / 内容派生标题 / 文档持久化 | `jsonFormatterStore.ts`、`JsonFormatter.tsx` | 已有 tabs/历史，缺上述全部文档工作流 | R7-1 |
| text_compare | 内联视图 + 行内折叠 + 同步滚动开关 + 只看差异作用于编辑器 + 行对齐 view zone | `TextDiffView.tsx` | 仅并排 + 对齐差异列表；同步滚动恒开 | R7-2 |
| regex_tester | 9 flags / 截断徽标 / 错误列定位 / Unit tests / Tools（调试器 + 六语言代码生成） | `RegexTester.tsx`、`regex_lab/mod.rs` | 4 flags、Match/Replace 两模式；耗时已有 | R7-2 |
| image_metadata | 30 项 EXIF 白名单 / PNG tEXt·zTXt·iTXt / chunk 表（≤200）/ DPI·透明·帧数·背景 / 报告复制 | `image-metadata-utils.ts` | 仅格式/尺寸/IHDR 摘要 | R7-3 |
| certificate_decoder | 扩展列表（SAN/KeyUsage/EKU/BC 摘要 + 其余类型与 critical）/ 自签名 / ASN.1 原文 / 整份报告复制 | `certificate-utils.ts`、`CertificateDecoder.tsx` | 仅 SAN | R7-3 |
| png_compressor | 批量队列（≥2 文件）/ OxiPNG 1·2·4·6 / 固定 64·128·192·255 四档 / 批量下载 | `PngCompressor.tsx`、`image-batch.ts` | 单文件、百分比质量、固定 preset 4 | R7-4 |
| sql_formatter | 12 方言真解析 / 实时格式化（无按钮）/ minify 折叠空白 | npm `sql-formatter` | 6 方言仅外观、显式按钮 | R7-4 |
| xml_xsd_tester | 真实 XSD 校验（xsd-schema 纯 Rust）/ 错误列表 + 行号 / 400ms 防抖 / XML·XSD 分侧预检 | libxml2 WASM | 子集校验 + 降级提示、单条错误 | R7-4 |
| popout | 关闭前 flush + 关闭后回写主窗（Tauri 方案，非共享实体） | `popout-sync.ts`、`App.tsx` | 独立实体、不写回 | R7-5 |
| 动效工艺 | 遮罩 167ms 线性 + 面板 250ms 96% 缩放入场 / 83ms 淡入、167ms 退场；Toast 250ms 入场 / 167ms 退场 / 2.5s 停留；菜单 167ms；Tooltip 500ms；`reduce_motion` 直落 | Argus `dialogs/presence.rs`、`toasts.rs`、`menus.rs` | 浮层整体 150/167ms 淡入，Toast 150ms 淡入 | R7-6 |
| PDF/Office/Markdown | — | — | 砍掉（CAP-02/03/04） | 不做 |
| Monaco 多光标 / 折叠 / Minimap / LSP / view zone | — | — | 砍掉（CAP-01） | 不做（view zone 用对齐差异列表等价呈现并登记） |

---

## 5. 风险与对策

| 风险 | 对策 |
| ---- | ---- |
| 同一实体双窗口渲染不受支持 | 先写最小探针；失败则按工具快照回写（仅文本与选项） |
| SQL 方言格式化与 npm 输出有细节差异 | 采用 `sqlformat` 真解析；差异逐项登记，不伪装 1:1 |
| XSD 校验 crate 体积/编译时间过大 | 先 `cargo add` 试编；超预算则维持子集 + UI 明示 |
| 图片 EXIF 样本缺失 | 用脚本生成含 EXIF 的 JPEG/PNG 作为测试夹具 |
| 性能优化误伤语义 | 先埋点后优化；每项优化有对照读数 |
| 并行构建锁 | 子代理只读审计；编译串行 |

---

## 6. 基线数据（2026-12-07）

- `cargo test -p qraft-gpui`：403 passed / 0 failed（baseline，`C:/qraft-target`）。
- `cargo clippy -p qraft-gpui --all-targets -- -D warnings`：通过（4m43s）。
- 工具注册：43/43（`tool_views!` 列表）。
- 第六轮性能：启动内部首帧 548–903ms（3 轮），RSS 62–78MB，空闲 CPU 0–4.5%。
- 生成物：theme / i18n / about / catalog 已一致（第六轮门禁）。

---

## 7. 验证命令

```bash
cd apps/desktop-tauri/src-tauri
cargo fmt --check
cargo clippy -p qraft-gpui --all-targets -- -D warnings
cargo clippy --all-targets -- -D warnings
cargo test -p qraft-gpui
cargo test -p qraft-core -p qraft-runtime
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

## 8. 回退

- 回退单位是提交；Tauri 壳与 `apps/desktop-tauri/src/` 前端零改动。
- 新增依赖只在 `qraft-gpui`；删除依赖 + 恢复提交即可。
- 数据层只新增 GPUI 专属槽位，旧数据保持可读。

## 9. 执行进度（2026-12-08）

- R7-0 完成：基线 403 → 435 GPUI 测试，计划与差距表入库。
- R7-1 完成：JSON 多文档工作流（`d31abc7`）。
- R7-2 完成：文本比较内联 / 同步开关 / 只看差异，正则四模式与截断（`7e7c24e`）。
- R7-3 完成：图片元数据全量解析、证书扩展 / ASN.1（`0facc30`）。
- R7-4 完成：SQL 真方言、XSD 真校验（`8e259ef`）。
- R7-5 完成：popout 共享实体与关闭回写，真实进程验证通过（`ec3c290`）。
- R7-6 进行中：43 工具截图 `TOTAL 43 FAIL 0`；空态溢出、SQL 标签、XSD 预填与行号、
  popout 占位已修；Argus 动效常量与 Toast / 浮层出入场正在收口。
- R7-7 待办：release 性能、43 工具 release 冒烟、验收文档与最终提交。

