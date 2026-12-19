# 第六轮完整平价验收记录（2026-12-07）

> 计划：`10-round6-completion-plan.md`。基线：`main` @ `78f48ae`。
> 本轮提交：`e486535`（在途批次）、`3a25775`（浮层拖动缩放）、`2b8c36e`（动效）、
> `553e575`（哈希 / IP 归属地 / Cron）、`4155320`（JWT / 进制 / 二维码 / 导出 / 错误定位）、
> `f7ca603`（IPv4 子网划分）、`d5bf8c9`（文件关联 / 更新信息）、后续 R5 / R6 提交。
> 范围口径不变：布局与功能以 Qraft Tauri 为准，组件工艺 / 动效 / 性能范式参照 Argus；
> 43 个工具 + 4 页面 + 浮层；PDF / Office / Markdown 按 CAP-02/03/04 保持砍掉。

## 1. 本轮落地

### 在途批次（`e486535`）

- 文本比较改为双 `EditorState` 可编辑栏：行级 + 词级 Fill 装饰、双栏垂直滚动同步、
  未保存内容/装饰随 Tab 生命周期释放。
- 状态栏缩进 / 编码 / EOL / 语言浮层支持 ↑↓ / Enter / Esc 键盘导航。
- JSON 智能解析：XML / YAML / TOML / JSON5 / Properties / URL 嗅探（`parseSmart` 同语义），
  含属性、重复子节点、锚点拒绝等边界测试。

### 浮层窗口化与动效（`3a25775`、`2b8c36e`）

- 设置 / 关于：标题栏拖动、四角 16×16 热区缩放、视口 16px 留白、最小尺寸
  （520×400 / 560×420）、关闭再开保留几何、窗口缩放自动 clamp；纯函数 + 无头测试。
- 侧栏折叠：224↔56 宽 167ms 线性插值（`reduce_motion` 直接切换）；新增过渡状态测试。
- 浮层遮罩淡入 167ms（Argus scrim 同档），`reduce_motion` 直接呈现。

### 工具收口（`553e575`、`4155320`、`f7ca603`）

- 哈希计算器：文本 / 文件分段控件；文件选择 / 拖放即流式哈希，进度百分比、已处理/总量、
  取消（64KB 检查点）；复用 `qraft-core` 流式工具，内存恒定。
- IP 解析：归属地查询接入 `qraft-runtime::net::ip_lookup`（ip-api.com 白名单），
  查询按钮 / 加载态 / 错误态 / 8 张结果卡（国家码、地区、城市、Org&ISP、网络类型、ASN、
  时区、邮编）逐项复制；空输入查本机公网 IP。
- Cron：18 个时区（含本地）、8 个常用预设、字段徽标、自然语言描述（常见模式 + 自定义回退）、
  接下来 / 之前各 N 次执行时间（`upcoming_in` / `previous_in`），输入 300ms 防抖。
- JWT：输入 200ms 防抖自动解析；valid / expired / not-yet-valid 徽章、签发/过期时间、
  header / payload / signature 分节复制。
- 进制转换：四行结果（BIN/OCT/DEC/HEX）+ 逐项复制，保留「复制全部」。
- 二维码：SVG 矢量导出（矩阵 → path，含静区）、扫描图缩略预览。
- JSON→CSV/CSV→JSON：结果直接下载 `.csv` / `.json`。
- 重复检测：导出 UTF-8 BOM TSV（表头「值/数量」，Excel 双击不乱码）。
- Base64：解码错误解析后端 `[offset=N]` → 行列 chip，点击把光标定位到出错字符。
- IPv4 子网：新增「拆分子网」前缀选择，输出子网数 / 每子网可用主机 / 前 8 个子网列表，
  逐行复制。

### 系统集成（`d5bf8c9`）

- 便携版文件关联：HKCU `Software\Classes` 写 `Qraft.Toolbox` ProgID、
  `Applications\qraft-gpui.exe`（含 40 个 SupportedTypes）与各扩展名 `OpenWithProgids`；
  关于页显示状态并可一键注册 / 撤销；只写用户级、不抢默认打开方式、不写 HKLM。
  扩展名列表与 `tauri.conf.json` 的 26 组 / 40 项一致（单测锁定）。
- 更新检查：解析 `latest.json` 的 `pub_date` 与 `platforms.windows-x86_64.size`，
  关于页显示版本 + 发布日期 + 安装包大小。

### 启动埋点（R5）

- `QRAFT_GPUI_STARTUP_TRACE=1` 输出 `logging / args / data-dir / single-instance /
  app-init / first-frame / window-open` 各阶段累计毫秒；
  `QRAFT_GPUI_STARTUP_TRACE_FILE` 额外写文件（release 无控制台时采集）。

## 2. 验证（本轮实测）

| 项 | 结果 |
| --- | --- |
| `cargo test -p qraft-gpui` | 403 passed / 0 failed |
| `cargo test -p qraft-core` | 261 passed / 0 failed |
| 根包 `cargo test`（Tauri + core + runtime） | 全绿 |
| `cargo test -p qraft-runtime` | 82 passed（含 5 项 ip_lookup） |
| `cargo clippy -p qraft-gpui --all-targets -- -D warnings` | 通过 |
| `cargo fmt --check -p qraft-gpui` | 通过 |
| `gen-gpui-i18n --check` | 一致（2185 keys，zh 缺 5 / en 缺 0） |
| `pnpm vitest run apps/desktop-tauri/src/en-locale-sweep.test.tsx` | 8 passed |
| `pnpm test`（全量） | 190 文件 / 2217 用例通过（连续两次全量；首次与 release 构建并行时 1 例超时） |
| 43 工具 release 冒烟 | `TOTAL 43 FAIL 0`（连续两轮；首轮与全量 vitest 并行时出现 14 例启动超时，串行重跑两次均通过） |
| release 性能 | 见 §3（内部首帧 548–903ms，RSS 62–78MB，空闲 CPU 0–4.5%） |

## 3. 性能实测（release，2026-12-07）

环境：Windows 11 x64，175% DPI（168 DPI），release（thin LTO + strip，50.7MB exe）。
脚本：PowerShell `ProcessStartInfo` 注入 `QRAFT_GPUI_STARTUP_TRACE=1` +
`QRAFT_GPUI_STARTUP_TRACE_FILE`，`MainWindowHandle` 20ms 轮询；每轮间隔 1s。

| 轮次 | 外部窗口可见 | app-init | first-frame | window-open | 稳定 RSS |
| ---- | ------------ | -------- | ----------- | ----------- | -------- |
| 1 | 843 ms | 656 ms | 903 ms | 938 ms | 75.5 MB |
| 2 | 780 ms | 622 ms | 824 ms | 875 ms | 62.3 MB |
| 3 | 529 ms | 404 ms | 548 ms | 592 ms | 62.3 MB |

- 启动热点在 `gpui::init`（字体/文本系统/DirectWrite，约 400–650ms）与首帧构建
  （约 150–250ms）；配置解析与数据目录（`args`/`data-dir`/`single-instance`）均 ≤1ms。
- 空闲 CPU（10s 窗口）：设置浮层 0%；欢迎页约 2.0%；关于页 2.5%；文本比较 4.5%。
  差异来自焦点输入的光标闪烁与对应页面重绘；无轮询空转以外的持续动画。
  与第五轮同脚本读数（0.14%）口径不同：本轮显式聚焦输入并等待更久，读数含闪烁开销。
- 本轮统一了视口单位：GPUI `viewport_size()` 为逻辑像素，浮层 / 分栏全部走
  `config::viewport_size`；`.window-state.json` 与 Tauri 插件一致存物理像素，
  GPUI 读写时用系统 DPI 换算（`system_scale`）。修复了 175% DPI 下窗口被放大、
  浮层偏出屏幕与分栏宽度异常。截图脚本增加 `SetProcessDPIAware()`，避免
  `PrintWindow` 只截到虚拟化后的局部区域。

## 4. 已知差异 / 未收口

以下为审计后确认仍存在、但本轮未实现或按能力决策砍掉的项：

- **popout 状态写回**：popout 与主窗口各自持有工具实体；关闭 popout 不会把编辑内容交还
  主窗口。Tauri 版通过 localStorage/共享 store 天然同步。本轮未改（跨窗口实体共享需先验证
  GPUI 双窗口渲染约束）。
- **json_formatter 多文档工作流**：文档 pin / 重命名 / 关闭确认 / 单文档缩进覆盖仍未接入
  （已有历史快照兜底，关闭非空 Tab 会记录历史）。
- **TextCompare 内联 diff**：只提供并排双栏 + 对齐差异列表；单栏内联与折叠未实现。
- **image_metadata**：EXIF / PNG tEXt/iTXt/zTXt / chunk 表 / 完整报告复制未实现，当前为
  基本信息 + 结构摘要。
- **certificate_decoder**：仅 SAN 扩展；非 SAN 扩展、critical 标记、ASN.1 原文未实现。
- **sql_formatter**：方言选项仍是外观选择，未接入真实方言解析器（与 Tauri 行为不一致）。
- **xsd_tester**：维持子集校验（不支持 key/keyref/substitutionGroup 等）；UI 有降级提示。
- **png_compressor**：批量压缩与精确颜色数未接入（保留单文件 + 有损档位）。
- **regex_tester**：U/u/y/R flags、耗时/截断徽标、错误位置跳转未接入。
- **file mode 关闭确认**：hash 取消只回空闲，不弹确认（与 Tauri 一致）。
- **PDF / Office / Markdown**：CAP-02/03/04 砍掉入口（2026-12-04 决策）。
- **Monaco 多光标 / 折叠 / Minimap / LSP**：CAP-01 已知限制。

## 5. 证据与回退

- 截图（DPI 感知重拍，按仓库新规**仅本地留存、不入库**）：`evidence/r6-settings-general.png`、
  `r6-about.png`、`r6-json-formatter.png`、`r6-cron-parser.png`、`r6-ip-parser.png`、
  `r6-text-editor.png`。
- 冒烟：`TOTAL 43 FAIL 0`（43 个 toolId 逐个启动并等待主窗口句柄）。
- 性能：`evidence/performance-gpui.md` 第六轮小节。
- 回退：Tauri 壳与 `apps/desktop-tauri/src/` 前端未改；删除 `qraft-gpui` 构建产物、`prefs.json` 与
  （若注册）文件关联项即可回到 Tauri 版。
