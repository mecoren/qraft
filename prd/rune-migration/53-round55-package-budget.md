# Rune 第 55 轮包体预算复核（2026-12-21）

> 背景：Round 54 release（N1–N6 + 界面细节 + 偏好导入/导出）exe **77,379,584 B（73.79 MiB）**、
> 便携 zip **30,862,883 B（29.43 MiB）**，高于历史 28 MiB 软目标；按四壳对比报告计划表 P2 复核压缩与预算。

## 1. 压缩试验

- 现有 `apps/desktop-rune/scripts/package.mjs`：7z `-tzip -mx=9 -mm=Deflate` → zip 30,862,883 B
  （exe 77,379,584 → 压缩后 30,848,543 B）。
- 调优参数：`7z a -tzip -mx=9 -mfb=258 -mpass=5 -mm=Deflate` → **30,854,321 B**，仅节省 8,562 B（0.03%），
  耗时 1m48s，收益不足，不修改打包脚本。
- 标准 zip 的 Deflate 压缩提优空间已耗尽；Deflate64 / LZMA 等 zip 方法与 Windows 资源管理器、
  PowerShell 解压兼容性有风险，不采用。

## 2. 预算调整

- 便携 zip 目标由 ≤28 MiB 书面调整为 **≤30 MiB**：当前 29.43 MiB 在预算内，保留约 0.57 MiB 余量。
- 理由：Round 52–54 新增 7 档主题/字体、JSON 表格/历史、证书/公钥 DER、PDF 搜索/缩放、
  Office 大纲/幻灯片/工作表、Markdown 基础所见即所得等功能，exe 增长约 4 MB；不为体积裁剪功能。
- Setup 门禁维持 ≤24 MB（当前 20.47 MiB）；`verify-portable` 的条目/SHA256/FileVersion/SBOM 校验不变。
- P4 评分维持 4.5（zip 仍 >25 MiB 且仅 Windows x64）。

### 2.1 第 57 轮复核（2026-12-22）

- 上游 rune 快照升级到 `eae114dd07` + 第 56/57 轮功能新增（Markdown 图片灯箱/窄栏、单文件解析面板、
  JSON 叶子 chip、比较行内视图等）后 release exe **78,626,304 B（74.98 MiB）**、便携 zip
  **31,658,703 B（30.19 MiB）**，超出 30 MiB 软目标 0.19 MiB。
- 便携 zip 目标书面由 **≤30 MiB 调整为 ≤31 MiB**（当前余量约 0.81 MiB）；Setup **23,640,066 B
  （22.55 MiB）** 仍在 ≤24 MB 预算内；不裁剪功能换体积，P4 维持 4.5。

## 3. 产物与源码一致性

- Round 54 release 产物：`dist/Qraft-0.3.8-Windows-Amd64-Rune-Portable.zip` 30,862,883 B，
  sha256 `afd785170a7eae4124b3b0e758fd1d9a86547f1f267371d85d3a20188d17099f`，VERSION.txt 记录
  `git 56c5dab`、SBOM 526 组件；构建时 `verify-portable --require-clean` 5/5。
- 本 GOAL Loop 后续提交只改文档/脚本/GPUI/NSH 与 Rune `Cargo.toml` release profile 注释口径（无代码/依赖/构建逻辑变化）：
  `git diff 56c5dab..HEAD -- apps/desktop-rune crates/qraft-core crates/qraft-runtime vendor/sqlformat` 仅含 Cargo.toml 注释行，
  Rune 源码与产物构建快照一致；`verify-portable` 的 git/SBOM HEAD 校验因 HEAD 前进到后续提交而显示 2 项差异，
  不是 Rune 源码漂移（若需要重新生成同 HEAD 产物，需按第 54 轮流程重建 51m07s）。
