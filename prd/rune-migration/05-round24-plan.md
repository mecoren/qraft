# 第二十四轮实施计划：工具功能 1:1 与终态交付

> 2026-12-13 · 基线 `main` @ `f5ae24d`（desktop-rune 0.3.8）
> 口径沿用 `00-implementation-plan.md`：布局 / 信息架构 / 工具能力以 Qraft GPUI/Tauri 版为准，
> 工艺 / 动效 / 性能 / 资源占用以 `C:\Develop\project\00_AI\Argus` 为质量基准。
> 技术栈：rune + rune-kit（本机快照 `C:\Develop\project\00_AI\rune-dev`），不引入其它 UI 框架。

## 0. 开工审计（T+0 实测）

| 项 | 结论 |
| --- | --- |
| 基线门禁 | `bash scripts/check.sh` 退出码 0：fmt / clippy `-D warnings` / **242 passed / 0 failed / 1 ignored** |
| 对齐校验 | `node scripts/check-rune-parity.mjs --release` 退出码 0（tools 46/46 · versions 0.3.8 · shortcuts 29/29 · todo 0 · release 6/6） |
| 构建产物 | `target/release/qraft-rune.exe` 68.4 MiB 可启动；headless 场景可出图 |
| 已确认 P0 功能缺口 | ① Base64 仅 text/hex/ascii 三模式，GPUI/Tauri 为编码 10 / 解码 9 模式且含文件类与 Data URL；② 二维码只有生成，缺「读取」模式（Tauri 默认入口）；③ GZip 只有文本通道，缺文件压缩/解压与另存为 |
| 既有边界（不在本轮范围） | PDF 表单/标注、Office 版式写回、Markdown 内联 HTML、视频转 GIF 的 MF 依赖、GitHub CI 不能编译（rune-dev 快照）、便携包不接自更新、Windows-only 发布 |

## 1. 完成条件（Oracle，全部可客观检查）

1. `cd apps/desktop-rune && bash scripts/check.sh` 退出码 0（fmt / clippy / test）。
2. 新增/修改工具的单测与 headless 渲染测试通过：Base64 模式矩阵、二维码读取、GZip 文件通道。
3. 46 工具 headless 冒烟连续两遍 FAIL 0。
4. `node scripts/check-rune-parity.mjs --release` 退出码 0，报告刷新。
5. release 构建通过；性能不低于第二十三轮基线（热启动 ≤ 100 ms、RSS ≤ 100 MB、空闲 CPU ≤ 1%）。
6. `node apps/desktop-rune/scripts/package.mjs` 产出 zip + SHA256，解压可启动。
7. 关键场景 headless 截图非空：Base64 文件模式、二维码读取、GZip 文件模式、壳层回归。
8. 验收 / 计划 / README / 账本回填；每阶段一笔 Conventional Commit（中文），最终合并 `main`，工作区干净。

## 2. 阶段与节点（时间为相对工时段，T+0 起）

### P0 基线与计划（T+0 – T+0.3h）— 完成

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P0-1 | 分支 `rune/round24-parity`；基线门禁 / parity / 产物读数 | 全部退出码 0 |
| P0-2 | 本计划落盘；五路只读审计（壳层 / 工具页 / 编辑器文档 / 功能发版 / 性能交互） | 差距清单带 file:line 证据 |

### P1 Base64 全模式（T+0.3 – T+2.0h）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P1-1 | 编码 10 模式（Text/URL/CSS/HTML/Hex/文件/图片/音频/视频/PDF）+ 解码 9 模式（Text/ASCII/Hex/Basic Auth/文件/图片/音频/视频/PDF），方向切换时模式列表随之切换 | 字段规格单测覆盖两套模式 id |
| P1-2 | Data URL 前缀开关；文件类编码读文件（标准/Data URL）；文件类解码经后端 `mode=binary` 嗅探 MIME，图片预览 + 另存为 | 单测：PNG → Data URL、base64 → 文件字节 + MIME |
| P1-3 | 文件类模式的拖放/选择按钮沿用现有文件通道；非文件模式保留文本输入 | headless 截图 `r24-base64-file.png`；46 冒烟不回归 |

### P2 二维码读取与 GZip 文件通道（T+2.0 – T+3.8h）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P2-1 | 二维码生成/读取分段；读取用 `rqrr`：选择图片/拖放 → 解码文本，失败给出可读错误 | 单测：生成矩阵 → PNG → 解码回原文 |
| P2-2 | 生成模式保留纠错级别/尺寸/边距与 PNG/SVG 导出；读取模式显示识别结果与来源图状态 | headless 截图 `r24-qr-scan.png` |
| P2-3 | GZip 增加文件通道：按方向压缩为 `.gz` / 解压为文本，结果可另存为；拖入文件即处理 | 单测：文本 → .gz → 文本往返；headless 截图 `r24-gzip-file.png` |

### P3 审计驱动修复（T+3.8 – T+5.6h）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P3-1 | 五路审计的 P0 项逐条关闭（工具模式/字段缺失、壳层可见偏差） | 每条有测试或截图证据 |
| P3-2 | P1 项按成本收益择要关闭（键盘可达 / 空态 / 分栏 / 焦点） | 渲染断言或截图 |
| P3-3 | P2 项登记为书面边界或后续项，不保留假按钮 | 验收文档差异表更新 |

### P4 终门禁与交付（T+5.6 – T+7.6h）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P4-1 | 46 工具冒烟 ×2 | FAIL 0 ×2 |
| P4-2 | release 构建 + 性能三轮 + 便携包 | Oracle 5/6 达标 |
| P4-3 | 全量门禁 + parity `--release --write` | Oracle 1/4 达标 |
| P4-4 | 验收 §12、README、账本回填；合并 `main` | Oracle 8 达标 |

## 3. 风险与对策

| 风险 | 对策 |
| --- | --- |
| 字段规格是静态表，Base64 方向切换后模式列表需要动态变化 | 复用现有 `FieldKind::Select` + 运行期按方向取模式；文件类模式复用文件通道，不改字段框架 |
| 二维码读取引入新依赖 `rqrr`（GPUI 同款） | 只加一个纯 Rust 依赖；构建时间/体积在终门禁复测 |
| GZip 文件结果需要另存为 | 复用 `Outcome::Preview::File` + 现有「另存为」动作，不新造保存对话框 |
| 46 工具冒烟受新增依赖影响 | 终门禁连跑两遍；失败即修 |
| 审计结论与既有书面边界冲突 | 以 GPUI/Tauri 可运行能力为准；CAP-B 边界保持并写入验收 |

## 4. 执行结果

（待回填）
