# 双壳对齐度报告（2026-12-15 · 第三十二轮）

> 生成方式：`node scripts/check-gpui-parity.mjs`（CI `gpui-windows` job、release `audit` job 与每周 `gpui-parity.yml` 同步执行）
> 基线：`main` @ `b4ca00d`（gpui-kit 1.0.0 / 官方 gpui 0.3.0）+ 第三十二轮改动
> 环境：Windows 11 x64 · Rust 1.100 · Node 24 · pnpm 9

## 1. 自动校验结果

| # | 校验项 | 结果 |
| - | ------ | ---- |
| 1 | 版本单一来源（package.json / tauri.conf.json / 4 个 Cargo.toml） | ✓ 0.3.8，6 处一致 |
| 2 | 工具注册表（Tauri 目录 ↔ GPUI `tool_views!`） | ✓ 46 registered / 46 expected，0 cut |
| 3 | 生成物 theme / i18n / catalog / about | ✓ 与源一致（7 palettes / 2342 keys / 48 entries） |
| 4 | 能力台账 `01-ui-parity-inventory.md` | ✓ 46/46 覆盖，1267 行 ID 唯一 |
| 5 | CI 三平台 GPUI job | ✓ Windows / Linux / macOS 均跑 fmt + clippy + test |
| 6 | 便携版文档口径 | ✓ 46 个工具 + 发布资产命名（含安装器） |
| 7 | 发版标签契约 | ✓ v0.3.8：6 处版本 + 双更新日志 + About 日期 + tag 在 main |
| 8 | 发版流水线 | ✓ GPUI 六平台矩阵 + 便携打包 + publish-extras + SHA256SUMS |
| 9 | 交互动效契约 | ✓ 工具卡 200ms 过渡 + 阴影端点插值 + Content 按需刷新 |
| 10 | 图标动效契约 | ✓ 工具卡图标播放 + 绝对时间姿态 + 减少动效静止 |
| 11 | 定期对标报告 | ✓ 每周一 09:00 workflow + 同源报告脚本 + artifact 30 天 |
| 12 | Windows 安装器契约 | ✓ 40 个扩展名三处一致 + 安装/卸载对称 + 流水线与预算接线 |
| 13 | 发布物料与灰度契约 | ✓ GPUI SBOM + 校验和重算 + About 生成物门禁 + 灰度/回滚文档 |
| 14 | 侧栏键盘与菜单提示契约 | ✓ 方向键导航 + 搜索框 Down + 菜单快捷键提示 + 菜单期间 Tooltip 抑制 |
| 15 | PDF 编辑契约 | ✓ 标注写入/放置 + 表单读写/面板 + 页面转图片 |
| 16 | PDF 缩放与 xlsx 编辑契约 | ✓ 50–300% 步进/滚轮 + xlsx 内联编辑/导出 |
| 17 | GPUI Kit 1.0 锁版契约 | ✓ `=1.0.0` / 官方 gpui 0.3.0 / ratex-gpui 本地补丁 / rem 字号档位 / `CAP-UPSTREAM-01` 登记 |
| 18 | PDF / Office 多文档契约 | ✓ 标签栏 + 关闭确认 + 提取/合并新标签 + 每文档编辑态 |

结论：**18/18 通过**（第三十二轮新增「GPUI Kit 1.0 锁版契约」「PDF / Office 多文档契约」）。

### 功能覆盖快照

| 维度 | 数值 | 来源 |
| ---- | ---- | ---- |
| 工具注册（Tauri 目录 ↔ GPUI） | 46 / 46，0 cut | `check-gpui-tools.mjs` |
| 能力台账行数 | 1267 | `check-gpui-ledger.mjs` |
| 已实现 / 降级 / 砍掉 | 700 / 405 / 162 | 同上（第 33 轮台账复核；降级与砍掉均有 CAP/DIFF 登记） |

> 机器生成的完整报告由 `node scripts/gpui-parity-report.mjs` 产出（版本、commit、
> 校验输出、台账分布、发版链路、已知边界），每周一随 workflow 写入 job summary 并保留
> artifact 30 天；本文件保留人工核对后的结论与差异说明。

## 2. 第二十七轮 Windows 安装器与发布链路（已交付）

| 能力 | Tauri 基准 | GPUI 本轮结果 |
| ---- | ---------- | ------------- |
| Windows 安装器 | NSIS 每用户安装、开始菜单、卸载项、文件关联 | `gpui-installer.nsi` 产出 `Qraft-GPUI-<ver>-Windows-<Arch>-Setup.exe`；图标、开始菜单/卸载快捷方式、DisplayIcon/InstallLocation、NoModify/NoRepair |
| 文件关联 | tauri.conf 26 组 / 40 扩展名，HKCU | ProgID `Qraft.Toolbox` + `Applications\qraft-gpui.exe` + 40 个 `OpenWithProgids`；不写默认关联/HKLM，卸载只删自有值 |
| 安装器入口 | tauri-action 自动打包 | release.yml Windows job 安装 NSIS 并构建；便携归档仍是默认形态，安装器未签名 |
| 校验和 / 预算 | bundler 产出 | `*-Setup.exe` 纳入 `Qraft-GPUI-<ver>-SHA256SUMS.txt`；`installerMb` 体积门禁 |
| 漂移守护 | — | `check-gpui-installer.mjs` 由 parity 第 12 项执行：tauri.conf ↔ file_assoc.rs ↔ NSI 宏集合一致，卸载对称，流水线接线 |
| 文档口径 | — | PORTABLE-README 增补安装器资产/卸载/文件关联差异，并修正 PDF/Office/Markdown 能力描述 |

## 2.2 第三十轮 PDF 编辑闭环（已交付）

| 能力 | Tauri 基准 | GPUI 本轮结果 |
| ---- | ---------- | ------------- |
| 叠加标注 | `pdfOverlay.ts`：文本/便签/高亮/删除线按归一化坐标追加页内容流，Helvetica/WinAnsi，逐项错误不阻断保存 | `logic/pdf_overlay.rs`：追加内容流 + Font/ExtGState 资源，透明度 0.35/0.85，CJK 逐项跳过；预览点击放置、chip 覆盖、列表选中/编辑/删除 |
| 表单填写 | `pdfForm.ts`：枚举 AcroForm 文本/复选/单选/下拉/选项列表并写回 | `logic/pdf_form.rs`：递归继承 `/FT` `/Ff`、radio AP 导出值、`/Opt`；写 `/V` + `NeedAppearances`；侧栏表单面板（Input/Checkbox/Select） |
| 页面转图片 | `pdfPages.ts::extractPagesAsImages`：范围 + 倍率 + PNG/JPEG | `pdf_render.rs::render_pages`：单次解析批量栅格化，PNG/JPEG（质量 90），1×/2×/3×；工具条格式/倍率选择与目录导出 |
| 合并保存 | 表单 → 标注 → 覆盖/另存 | `save_edits` 同序叠加，逐域/逐条错误计数，保存后重载并重置面板 |
| 回归 | — | 8 个标注逻辑用例 + 5 个表单逻辑用例 + 3 个渲染用例 + 3 个无头 UI 用例；parity 第 15 项 |

## 2.3 第三十一轮 PDF 缩放与 xlsx 单元格编辑（已交付）

| 能力 | Tauri 基准 | GPUI 本轮结果 |
| ---- | ---------- | ------------- |
| PDF 缩放 | `PdfEditor.tsx`：50%–300%、25% 步进；工具条 −/%/+ 与 Ctrl/Cmd+滚轮共用比例契约 | `pdf_editor.rs`：同一常量与步进函数；26px 图标按钮 + 百分比；`on_scroll` 判修饰键；放大后预览可滚动，标注仍用归一化坐标 |
| 渲染质量 | 缩放后按新 slot 宽重算 dpr | 按 `zoom × 1.5`（夹 0.75–3.0）重新栅格化，渲染序号丢弃旧任务；放大保留旧图直到新图就绪 |
| xlsx 单元格编辑 | `OfficeEditor.tsx`：单元格 input、首格落格克隆编辑矩阵、2000 行/100 列上限 | `office_editor.rs`：点击单元格复用单个 `Input` 原位编辑；`edit_sheets` 按表惰性克隆；截断表只读；切换工作表保留编辑 |
| xlsx 导出 | 编辑矩阵导出新 xlsx | `merge_edits` 覆盖工作簿副本后导出全部工作表；原文件不动；CSV 导出同样采用编辑值；calamine 回读断言 |
| 回归 | — | 2 个缩放纯函数用例 + 1 个缩放无头用例（按钮/滚轮/上下界/预览变宽）+ 2 个 xlsx 无头用例 + 2 个合并单测；parity 第 16 项 |

## 2.4 第三十二轮 GPUI Kit 1.0 收口与 PDF / Office 多文档（已交付）

| 能力 | Tauri / Argus 基准 | GPUI 本轮结果 |
| ---- | ------------------ | ------------- |
| 框架版本 | Argus 钉 `gpui-kit 0.12.0` + `gpui-pre 0.3.15` 本地补丁 | 保持 `gpui-kit = =1.0.0`（官方 `gpui 0.3.0`）；`ratex-gpui 0.4.2` 改接官方 gpui 的本地补丁；`vendor/gpui_platform_windows` 补丁实现按需帧唤醒（`frame_waker`/`schedule_frame`，替代每 vsync 无条件重绘；Argus 空闲帧时钟的等价实现）；`CAP-UPSTREAM-01` 登记未迁移的其余 Argus 私有补丁（悬停原地填充、`LiveTransform` 绘制期变换、content zoom） |
| 字号档位 | Tauri rem 14–22px / Argus content zoom | 根插件 rem 基准改读 `font_scale_factor`（`16 × scale`），`set_fonts` 后帧准备阶段不再重置为 16；theme.font_size 同步；无头用例锁定 |
| PDF 多文档 | `pdfDocsStore` + `PdfEditor.tsx`：Tab 栏、同路径复用刷新、关闭确认三选、合并全部、提取新标签 | `pdf_editor.rs`：`PdfTab`/`PdfWorkspaceState` 会话快照；`pdf-doc-tabs` 28px 标签栏（文件图标/标题/dirty 圆点/关闭/合并全部/打开）；`pdf-doc-close-dialog` 三选确认；提取/合并进入无路径新标签；写路径全改内存字节；保存并关闭成功后才移除 |
| Office 多文档 | `officeDocsStore` + `OfficeEditor.tsx`：Tab 栏、同路径复用刷新、关闭跳相邻、每文档编辑 | `office_editor.rs`：`OfficeTab`/`OfficeSnapshot`；`office-doc-tabs` 标签栏（kind 图标/标题/关闭/打开）；同路径（分隔符/大小写不敏感）复用刷新；切标签保留 xlsx 编辑矩阵与 Word 编辑实体；关闭激活相邻 |
| About / 能力口径 | Tauri About 能力边界 | `GPUI (gpui-kit 1.0)`；中英能力文案补充多文档；PORTABLE-README/00/04/three-shell 口径同步 |
| 回归 | — | 字号档位无头 1 例；PDF 多标签 UI 3 例（含关闭确认/保存并关闭/提取/合并/键盘切换/中键关闭）；Office 多标签 UI 2 例（含 Enter/Space 切换）；标签焦点环/关闭按钮键盘激活；PDF canvas bounds 修复断言；parity 第 17/18 项 |

## 2.1 第二十八轮写路径与 Argus 工艺（已交付）

| 能力 | Tauri / Argus 基准 | GPUI 本轮结果 |
| ---- | ------------------ | ------------- |
| PDF 页面重组 | `pdfPages.ts` 按范围提取、合并多文档 | `logic/pdf_edit.rs`（lopdf 页面对象图复制）+ 工具栏页码范围输入、提取、合并多文件；加密/越界返回可读错误 |
| Office 导出 | `xlsxModel.ts` 编辑后导出 xlsx | `logic/office_export.rs` 生成最小 OOXML；工作表工具栏「导出为 xlsx」，calamine 回读往返测试 |
| 窗口显示动效 | Argus 180ms 三次缓出整窗淡入 | 已实现并验证 alpha 曲线，但 A/B 显示 layered 路径首帧 +1.34s（462→1805ms），按性能预算移除；证据 `evidence/r28-fade-probe.md` |
| 滚动条 | Argus 常显、10px 槽、4px/6px 圆角滑块、最短 17px | `ScrollbarTheme` 接入 `Always` + 零 enter/exit/expand；track/thumb 尺寸与 Argus 同参 |
| 行与菜单态 | Argus hover / press / 菜单锚点三态可区分 | 侧栏工具行/分类/底部行补 press 底色；右键菜单补图标；工具栏动作补 press 态 |
| Tooltip | Argus 无投影、行高 4/3 | 统一 12px、行高 4/3、`shadow_none`，长文本 420px 换行 |
| 台账 | — | 13 行按实际代码复核：11 行降级/砍掉→已实现，2 行调整为降级；状态分布 647/403/217 |

## 3. 第二十四–二十五轮交互动效对齐（已交付）

| 能力 | Tauri / Argus 基准 | GPUI 本轮结果 |
| ---- | ------------------ | ------------- |
| 工具卡 hover 过渡 | Tauri `transition-all 200ms cubic-bezier(0.4,0,0.2,1)` | 壳层按绝对时间插值，上浮 2px、描边、阴影、光晕、图标 1.05 缩放同步渐变；中途反向从当前值继续 |
| 阴影过渡 | `--shadow-card` → `--shadow-card-hover` | `card_shadow_at` 逐层插值；`t=0/1` 与两套 token 逐字段相等，单测锁死 |
| 减少动效 | `reduce_motion` 直接终态 | `set_hovered_card` 在 `reduce_motion` 时直接落终态，不启动帧刷新 |
| 区域刷新范围 | Argus 悬停不重绘整窗 | 只刷新缓存的 Content 区域；标题栏 / 侧栏 / 浮层不随悬停重绘 |
| 工具卡图标动效 | Argus `icon_motion`：旋转 / 摆动 / 轻推 / 胀缩 / 眨眼 / 换图入场，播完回静止，减少动效不启动 | `ui/icon_motion.rs` 同构移植：绝对时间取姿态、每次 hover 递增播放序号、`reduce_motion` 直接返回静止图标；工具卡图标接入 |
| 图标动效回归守护 | — | parity 第 10 项静态校验 + 8 个纯函数测试 + 鼠标悬停无头断言（播放序号 / 离开后继续走完） |
| 回归守护 | — | parity 第 9 项静态校验 + 3 个纯函数测试 + 1 个鼠标悬停无头测试 |
| 定期复核 | — | parity 第 11 项 + 每周一 `gpui-parity.yml`；报告含功能覆盖、发版链路与边界 |

## 4. 第二十二轮功能对齐（已交付）

| 能力 | Tauri 现状 | GPUI 本轮结果 |
| ---- | ---------- | ------------- |
| 收藏 / 最近使用 / 主题 / 字体偏好 | `localStorage` | Tauri 启动导出 `config.json.tool_prefs.shell_ui`；GPUI 首次无 `prefs.json` 时导入，之后以 `prefs.json` 为准 |
| 工具内代码编辑器字号 | 设置页 `editor.display.fontSize` 实时生效 | `config::editor` 统一读取全局字号，22 处工具编辑框全部接入（含 PDF 阅读器） |
| 缩进参考线 | 设置开关实时生效 | `EditorState::set_indent_guides` 运行时切换，设置项由「暂未生效」转为可用 |
| 关闭窗口保留编辑 | 卸载前冲刷 | `close_flush_hook` 在关闭前同步落盘编辑器工作区 |
| Markdown 文件菜单 | 新建 / 打开 / 保存 / 另存为 / 导出 HTML / 关闭 | 标题栏「文件」菜单同构；未保存关闭给出提示；HTML 导出纯 Rust（转义 + 内联样式） |
| 全局搜索命中设置字段 | 打开分区并滚动到字段 | 按生成索引估算偏移滚动 + 1.2s 卡片高亮 + 标题栏字段徽标 |
| 设置数值校验 | 非法值内联报错 | 最大历史数 / JSON 缩进非法值显示内联错误，不再静默丢弃 |
| 命令面板特殊页 | 键盘确认打开设置/扩展 | 修复为 `open_entry`，不再误建 Empty 工具视图 |
| 更新包类型 | NSIS 自动安装 | 识别 NSIS / MSI / dmg / deb / AppImage；仅 Windows + NSIS 自动安装，其余回退下载页 |

## 5. 发版流程对齐（第二十三轮 + 第二十七轮）

| 环节 | Tauri 现状 | GPUI 本轮结果 |
| ---- | ---------- | ------------- |
| tag 前置校验 | 原流水线无版本/日志一致性门禁 | `audit` job 新增 `verify-release-tag.mjs`：tag 格式、6 处版本、双更新日志、`origin/main` 祖先；两壳共用 |
| 多平台构建 | 6 平台矩阵（Win/macOS/Linux × x64/arm64） | `gpui` job 同矩阵；Windows arm64 与 Linux arm64 走原生 runner，Linux 依赖与 CI 同清单 |
| 打包 | NSIS / dmg / AppImage + Windows Portable | 便携归档 `Qraft-GPUI-<ver>-<Platform>-<Arch>.zip|.tar.gz`（含二进制 + README + VERSION）；Windows 追加未签名 `Qraft-GPUI-<ver>-Windows-<Arch>-Setup.exe` |
| 发布资产 | `publish-extras` 追加 Portable / SBOM | pattern 扩为 `qraft-{portable,sbom,gpui}-*`，GPUI 归档、Windows 安装器、CycloneDX SBOM 与 `SHA256SUMS` 追加到同一 Release |
| 更新清单 | `latest.json` 含 Tauri 安装包 | GPUI 归档与安装器不进入 `latest.json`；自动更新继续复用 Tauri + NSIS 验签链路 |
| 校验和 | Linux 用户自行校验 | `Qraft-GPUI-<ver>-SHA256SUMS.txt` 覆盖归档、`*-Setup.exe` 与 SBOM；`check-gpui-release-assets.mjs` 在发布步骤重算全部哈希并校验覆盖 |
| 灰度 / 回滚 | canary + stable manifest；旧 manifest 覆盖回滚 | `prd/gpui-migration/05-release-process.md` 固化 rc → soak → stable、近两稳定版保留、撤包与数据安全回滚，parity 第 13 项守护；第 14 项固定侧栏方向键/搜索框 Down/菜单快捷键提示/菜单期间 Tooltip 抑制 |
| 定期复核 | 无 | 每周一 01:00 UTC 生成功能 / 发版对标报告，写入 job summary 并保留 artifact 30 天 |

## 6. 运行验收

| 项 | 结果 |
| -- | ---- |
| `cargo test`（GPUI） | **586 passed / 0 failed** ×2（第二十七轮终门禁） |
| `cargo clippy` / `fmt`（GPUI） | 全部通过 |
| 46 工具真实进程冒烟 ×2 | `TOTAL 46 FAIL 0` ×2（第二十七轮最终二进制） |
| 首帧 / 外部可见 | 五轮中位 **376 ms** / **310 ms**（范围 363–470 / 282–388；首帧阈值 ≤550ms） |
| RSS / 空闲 CPU | 中位 **77.8 MB** / **0.16%**（阈值 ≤100MB / ≤1%） |
| Windows 安装器 | `Qraft-GPUI-0.3.8-Windows-Amd64-Setup.exe` **20.74MB**；`7z` 含 `qraft-gpui.exe` + `uninstall.exe` |
| 安装器体积门禁 | `installerMb` 24MB 预算通过；exe 82.05MB ≤90MB；zip 28.93MB ≤32MB |
| 悬停逐帧刷新 | 指针移入工具卡后 Frame trace 记录 Content 区域 26 次重绘，其余区域不重绘（第二十五轮） |
| 工具卡图标动效 | 悬停进入播放一次 `Motion::of(icon)`，播完回 `Pose::REST`；离开后按自己的时钟走完；减少动效直接静止（第二十五轮） |
| 真实进程悬停对照 | `r25-welcome-rest.png` / `r25-welcome-hover-early.png` / `r25-welcome-hover.png`（图标 Pop + 上浮、描边、阴影、图标缩放，第二十五轮） |
| `pnpm test`（Tauri 前端全量） | **191/191 文件、2222/2222 用例通过**（默认并发空闲复跑，退出码 0） |
| 便携包 | `Qraft-GPUI-0.3.8` zip **28.93MB**（SHA256 `19189fea…54ac97`） |

## 7. 未覆盖 / 已知边界

- macOS / Linux 仅由 CI 真编与 `cargo test` 验证，本机无真机运行证据；发布归档已标注该边界。
- GPUI 侧偏好修改不回写 Tauri `localStorage`（单向导出，已写入 PORTABLE-README）。
- GPUI 便携归档与未签名 Windows 安装器已进入 release 流水线；代码签名与公证仍未进入，Windows 自动更新复用 Tauri 的 `latest.json` 与 NSIS 验签链路。
- 发版工作流首次真实执行需下一次 tag 验证（六平台矩阵、Windows NSIS 安装器、`publish-extras`、校验和）；`windows-11-arm` runner 不可用时回退 windows-2022 交叉编译。
- 框架口径：第 67 轮起 `gpui-kit = =1.1.0` 启用 GPUI Fast 后端（`gpui-fast 0.1.24`；`Cargo.lock` 同时锁定官方 `gpui 0.3.0`，无 `gpui-pre`）。Argus 钉 0.12.0 + vendor `gpui-pre 0.3.15` 补丁；两套补丁能力不等价，登记为 `CAP-UPSTREAM-01`：悬停原地填充（改为在缓存 region 内重绘）、绘制期 `LiveTransform`（浮层改淡入淡出、页面/卡片改相对偏移）、content zoom（字号档位改 rem 基准）。原 `vendor/gpui_platform_windows` 按需帧补丁仅作用于官方 `gpui 0.3.0` Windows 后端，GPUI Fast 后端起用后不再进入依赖图；`vendor/ratex-gpui` 已改接 `gpui-fast =0.1.24`。`gpui-kit 0.13.0` 未采用。
- PDF 支持多文档标签（同路径复用、关闭确认、合并全部、提取/合并生成无路径新标签、每标签编辑态、Tab 键盘切换、中键关闭、ARIA tab 语义与激活自动滚入）、当前页位图、逐页文本、50%–300% 缩放、按范围提取页、合并多文件、AcroForm 表单填写、叠加标注与页面转图片；仍不重排版式、不支持签名域写回与批注外观流重建、连续多页虚拟化。Office 支持多文档标签（同路径复用刷新、每文档编辑态）、docx 段落编辑另存、xlsx 单元格编辑与导出，仍不还原版式；Markdown WYSIWYG、完整 HTML 块与编辑器 LSP 按 CAP 决策保留为不做 / 降级。
- 悬停过渡与图标动效覆盖工具卡；工具卡位置/图标缩放因 `LiveTransform` 未迁移改用相对偏移与图标尺寸缩放（布局会随动，登记 `CAP-UPSTREAM-01`）。侧栏 / 历史 / 命令面板行沿用缓存 region 内 hover 重绘，不再原地改 quad。
- 定期对标报告只跑 Node 侧静态/生成物校验，不替代 push/PR 的 Rust 编译、clippy 与测试门禁。
