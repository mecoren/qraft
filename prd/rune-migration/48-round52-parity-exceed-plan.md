# Rune 第 52 轮：UI 与功能对齐 Tauri 并局部超出计划

> 2026-12-20 · 基线 `main @ 03009f00`（已合并移动端 1.7.0，`main == origin/main`）
> 分支：`feat/rune-round52-parity-exceed`
> 范围：`apps/desktop-rune` 及对应文档；逐节点提交、`--no-ff` 合并 `main` 并推送，主分支始终保持可运行。

## 目标

以第 51 轮四壳对比的差距清单为准，主做 `desktop-rune`：先把 UI 表现力中最明显的 U1（主题/字体定制）
从 5.5 提到对齐 Tauri 的 10 分并做出 Rune 自身的字体缩放/系统字体枚举体验；再按工具长尾逐项补齐
JSON 表格/历史、全局搜索锚点、证书/公钥输入等可落地功能；最后刷新门禁、截图矩阵、release 与文档。
上游 `CodeEditor` 绘制钩子缺失（Minimap/吸顶/参考线/补全）、LSP、Markdown WYSIWYG、Office 版式还原、
PDF 表单外观流/CMap 与外部签名/真机项目继续按真实边界登记，不伪装完成。

## Oracle

1. `check.sh` 连续两次全绿，测试数不低于 545 passed / 2 ignored；新增回归测试全部通过。
2. `check-rune-parity.mjs --release` 通过（工具 46/46、版本 0.3.8、快捷键 42/42、TODO 0）。
3. 设置页可验证：7 档主题（System + 5 预设 + Custom）、Custom 强调色 hex + 预设色块、
   系统字体枚举、5 档字号与 5 档字重；自定义设置即时生效并持久化。
4. 功能长尾节点均有纯函数单测 + UI 关键元素/行为断言，README 能力清单与边界同步。
5. 截图矩阵非空、release 构建/打包/便携校验通过；`main == origin/main`；每个节点已提交并推送。

## 节点

| 节点 | 范围与改动 | 交付物 / 验收 |
| --- | --- | --- |
| N0 | 拉取并快进基线，建分支 `feat/rune-round52-parity-exceed`；落盘本计划与账本 | 基线 `main == origin/main`；计划/账本落盘；N0 提交合并推送 |
| N1 | **主题与字体对齐 + 超出**：恢复 7 档主题（System / Obsidian / Deep Sea / Twilight / Emerald Night / Daylight / Custom），按 Tauri 色相/明度生成 Linear 视觉语言的深色预设，Custom 支持 hex 输入 + 预设色块并驱动 primary/ring/sidebar/info；设置主题网格（旧版保留 Linear 三态入口）；字号 5 档经 `cx.zoom` 生效；字重 5 档经全局排版偏移生效；UI/代码字体改为本机字体枚举（Windows 注册表 + 固定回退）并可选择；新增主题/字体纯函数与设置页回归测试；README 同步 | `check.sh` 全绿；设置页元素 `palette-*`、`font-scale-*`、`font-weight-*`、系统字体列表断言；`theme` 单测覆盖 5 预设互异与 custom accent；N1 提交合并推送 |
| N2 | **JSON 工具长尾**：JSON 数组表格支持排序列/排序方向/输出格式（Markdown/CSV/TSV），输出可另存；JSON 历史支持固定置顶、删除单条、清空（持久化 `prefs.json`）；JSON 多文档标签支持重命名/固定/关闭确认；补纯函数与 UI 状态回归 | 单测/UI 回归通过；`check.sh` 全绿；README 同步；N2 提交合并推送 |
| N3 | **工具长尾第二组**：证书/公钥支持 HEX/Base64 DER 输入与 PKCS#8/PKCS#1 私钥解析（能安全解析则输出结构化字段，不支持算法如实报错）；全局搜索功能模式补工具区块锚点/设置字段定位；文本比较补相似度与隐藏未变更行（等价折叠）；补回归与文档 | 单测/UI 断言通过；`check.sh` 全绿；README 同步；N3 提交合并推送 |
| N4 | **交付验证**：`check.sh` ×2、parity `--release --write`、installer / release `--check`、截图矩阵（新增 settings 主题/字体场景）、release 构建与便携校验、真窗性能 3 轮；回填验收记录与账本；最后同步对比报告/评分脚本旧数 | 全部门禁退出 0；验收记录落盘；`main == origin/main`；工作区干净 |

## 边界（不做）

- 不改冻结的 Tauri 参考壳；不越界改 GPUI / NSH / mobile-cmp。
- 不修改上游 rune / rune-kit 快照源码；依赖 `CodeEditor` 内部绘制钩子的 Minimap/吸顶/缩进参考线/补全不实现。
- LSP、Markdown WYSIWYG、Office 版式还原、PDF 表单外观流/CMap、真正 PDF 缩略图渲染与外部签名/公证、
  NVDA/IME 真机保持已登记边界，不以占位代码冒充完成。
- 不新增依赖；字体枚举优先复用已启用的 `windows` crate + 标准库回退。
