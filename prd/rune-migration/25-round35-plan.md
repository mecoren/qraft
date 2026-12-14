# Rune 第三十五轮计划：大文件只读视图与更新链对齐

> 2026-12-15 · 基线 `main` @ `5e5d106`（`desktop-rune` 0.3.8）
> 口径沿用 `00-implementation-plan.md`：布局与工具目录以 Qraft Tauri 为真相源；
> 组件工艺与运行时性能以 Argus 为质量基准。

## 0. 差距判定

第三十四轮关闭了编辑器文件语义（编码 / 行尾 / 缩进 / 语言 / 自动换行）。
本轮补上编辑器最后一项**文件规模语义**，并把关于页更新链与 Tauri 的清单语义对齐。

| 能力                 | Tauri / GPUI                                                            | Rune（本轮前）                                                     |
| -------------------- | ----------------------------------------------------------------------- | ------------------------------------------------------------------ |
| >20MB 文件打开       | 路由到只读大文件视图；后台行索引 + 锚点式行窗口，不整读进内存            | 一律 `std::fs::read` 整读；20MB+ 卡顿、内存翻倍，GB 级不可用       |
| 大文件滚动           | 虚拟列表 + 行窗口缓存（2000 行 / 4MB 窗口）                              | 无                                                                 |
| 大文件搜索           | `search_large_file` 后台扫描、命中列表跳转、关闭取消                     | 无                                                                 |
| 大文件跳转 / 复制    | 转到行 + 复制当前行；状态栏显示行数 / 大小 / 编码 / 行尾                  | 无                                                                 |
| 更新清单目标选择     | Tauri 优先 `{os}-{arch}-{installer}` 再 `{os}-{arch}`；GPUI 只认 Windows | 先取 `windows-x86_64`，缺失时**回退到任意平台条目**，可能拿到 macOS 包 |
| 签名前置             | Tauri 清单解码即要求 `signature`；GPUI 下载前检查                        | 先下载完整安装包，再因缺签名删除                                     |
| 更新包 URL 守卫      | 官方 Releases 前缀 + 安装包类型                                          | 已限制官方前缀与 `.exe`，但无安装器类型/平台判据                      |
| 更新说明             | Tauri 剥离 "See the assets…" 样板文案                                     | 原样展示                                                            |
| 版本比较             | Tauri 走 semver，签名版本可解析时按 semver 比对                           | 数字前缀点分比较，预发布/构建元数据语义不一致                         |
| 更新失败回退         | Tauri / GPUI 提供「打开 Releases 页」                                      | 仅「重试」                                                          |
| 安装器启动           | Tauri NSIS `/UPDATE`（passive）；GPUI `/S` + `CREATE_NO_WINDOW`            | `/S`，无隐藏窗口参数，无 `/UPDATE`                                   |

## 1. 阶段拆解与验收

| 阶段 | 交付物                                                                                                                     | 验收条件                                                                                                         | 预估 |
| ---- | -------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- | ---- |
| S0   | 本计划 + 基线读数 + 快照指纹                                                                                               | `fetch-rune-snapshot.sh --check` 0；`cargo test` 419 passed；计划提交                                            | 15m  |
| S1   | `tools/editor.rs` 大文件模型：`MAX_EDIT_BYTES`、`LargeFileState`、行窗口缓存、打开路由、扫描进度、关闭取消、保存/草稿/轮询排除 | 超过上限走只读 Tab；行窗口按锚点加载且不整读；关闭取消后台任务；保存/草稿跳过；单元测试覆盖                      | 90m  |
| S2   | 大文件视图：扫描进度/错误、虚拟行（>16M px 分组）、搜索 + 命中列表、转到行、复制当前行、状态栏                                | `--scene editor-large` 渲染虚拟行；搜索命中可跳转；跳转后选中行可见；复制走剪贴板；无头断言通过                   | 120m |
| S3   | 更新链对齐：平台选择、签名前置、说明清洗、semver、安装参数、失败回退「打开 Releases」                                        | 契约单测：目标选择不回退其他平台、缺签名拒绝下载、说明剥离样板、semver 预发布比较、安装参数含 `/UPDATE` / 隐藏窗口 | 90m  |
| S4   | 文档、README 锚点、parity 第 23 项、验收记录、阶段提交                                                                      | `check.sh` ×2、parity `--release` ×2、release 构建 / 打包 / 冒烟                                                  | 60m  |

## 2. 设计约束

- 大文件继续复用 `qraft_runtime::media::large_file`：行索引扫描、锚点式窗口读取与
  全文搜索只此一份实现，Rune 壳不复制算法。Tauri / GPUI / Rune 三壳同一窗口语义
  （2000 行 / 4MB、命中上限 1000）。
- 20MB 阈值与 Tauri `EDITOR_FILE_MAX_BYTES`、GPUI `MAX_EDIT_BYTES` 一致；
  Rune 以 `qraft_runtime` 的常量/本地同名常量表达，打开路由集中在 `editor.rs`，
  对话框、拖放、文件夹树、外部重新加载走同一入口。
- 大文件 Tab 只读：不进入脏标记 / 保存 / 保存并关闭 / 草稿 / 外部修改轮询 /
  位置历史；关闭时取消扫描与搜索。标签仍可固定、重排、切换。
- 行窗口只缓存一个窗口（顺序滚动窗口重叠），不在内存中保留全文；单行超过
  4MB 由 runtime 截断并标记。
- 虚拟行按 GPUI 同口径分组：总像素超过 16M px 时每行代表 `ceil(px/16M)` 行
  （上限 32 行），行号显示为 `line+N`。
- 搜索输入复用 `TextInput`（UI 字体，不用 mono），`Ctrl+F` 聚焦；结果列表
  最多 160px 高，点击命中跳转并选中该行。
- 更新链只消费既有 `latest.json`：目标键优先 `windows-x86_64-nsis` /
  `windows-x86_64`，缺失即报错，不回退其他平台；签名缺失在下载前拒绝。
- 安装命令对齐 Tauri NSIS 更新语义：`/UPDATE` + passive（`/P`），Windows 下
  使用 `CREATE_NO_WINDOW`；启动失败保留安装包供重试并显示可读错误。
- 版本比较引入 `semver`（工作区已锁定 1.0.28），解析失败回退现有数字比较；
  签名内 `version:` 字段可解析时按 semver 比较，否则按字面比较。

## 3. 非目标

- 大文件编辑 / 编码转换 / 行尾写回：只读视图与 Tauri 一致。
- 大文件命中高亮整行之外的语法着色：只读视图按纯文本渲染。
- Office 版式还原、编辑器 LSP、Minimap / 吸顶 / 缩进参考线（rune-kit 无绘制钩子）、
  macOS/Linux 发布、Authenticode 签名、NVDA 真机验收：维持既有决策。

> 执行调整：审计追加了 Argus 交互可达性缺口（图标/模态 Enter、工具提示、
> 焦点环 50%/3px、侧栏缓动），作为独立阶段在 S3 与文档之间落地，
> 验收记录见 `26-round35-verification.md` §4。

## 4. 验证命令

```bash
cd apps/desktop-rune
bash scripts/check.sh
cargo test
cargo run -- --scene editor-large
cargo run -- --scene editor
cd ../..
node scripts/check-rune-parity.mjs --release
node apps/desktop-rune/scripts/release.mjs --check
```

发版复验：

```bash
cd apps/desktop-rune
node scripts/release.mjs --skip-audit
node scripts/verify-portable.mjs dist/qraft-rune-0.3.8-windows-x64.zip
powershell -File scripts/package-installer.ps1
```
