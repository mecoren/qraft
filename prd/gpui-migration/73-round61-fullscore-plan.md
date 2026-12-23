# GPUI 第 61 轮：三核心维度继续冲满分计划（2026-12-23）

> 基线：2026-12-23 第 60 轮评分 **GPUI 90.80**（Tauri 89.00 / Rune 93.50 / NSH 78.60）。
> 目标：继续补齐可本地闭环的 UI 表现力、功能覆盖、运行时性能缺口；外部 gate（NVDA/IME 真机、
> 签名/公证、多平台真机资产）如实登记，不以文档替代实测。
> 范围：`apps/desktop-gpui`、`vendor/gpui_platform_windows`、GPUI 独立门禁脚本与对应文档/评分。

## 0. 差距映射

| 分项 | 基线 | 本轮动作 | 预期 |
| --- | ---: | --- | ---: |
| U3 富内容 | 8.5 | Office 幻灯片嵌入图片解析/渲染（对齐参考壳）、工作表跨行合并整块绘制、Markdown 预览表格网格内联编辑回写 | 9.0 |
| U4 编辑器 | 9.5 | 保持内建语言服务 + Minimap/吸顶/折叠/多光标/大文件；外部 LSP 仍为书面边界 | 9.5 |
| U5 可访问性 | 7.0 | 侧栏 `role=navigation` + 可读名称、标题栏控件名称回归、真实 Windows UIA 树走查脚本（非 NVDA） | 8.0 |
| F2 工具能力 | 9.5 | 降级项 8→5（CAP-03/07/08 转已实现，105 行 / 降级 4.8%） | 9.5（剩 5 项书面降级保留 0.5） |
| F3 文档工作流 | 9.5 | Word 版式 + xlsx 行/列合并 + PPT 图片 + PDF 全工作流，边界与参考壳对齐 | 9.5→10 |
| F6 双语 | 9.5 | i18n 扫描器升级：生成表 missing-from-source、key 字面量、生成式双语数据、生产源码中文硬编码 + 透明允许清单；CI/parity 接 search/regex 生成物 | 10.0 |
| P1 启动 | 6.0 | 移除 DirectWrite 缺失字体触发的全量系统字体更新扫描；新增 `platform-new`/`run-callback`/`gpui-init` 细分埋点 | 按实测 |
| P2 内存 / P3 CPU | 9.0 / 9.5 | 低负载复测；启动字体扫描回归消除后的稳定读数 | 按实测 |
| P4 包体 / F7 发行 | 8.0 / 8.5 | 重建 release；便携 zip + SBOM + SHA256SUMS 资产校验；Setup 外部工具缺失如实登记 | 按实测 |
| P6 长会话 | 9.5 | 新增 `gpui-long-session.ps1`（同进程 12 工具循环切换采样 RSS） | 10.0 |

## 1. 节点

| 节点 | 状态 | 内容 | 验收 |
| --- | --- | --- | --- |
| N1 | 完成 | 启动路径：vendor DirectWrite 缺失字体不再触发 `check_for_updates=true`；启动细分埋点 | release trace / perf 对比 |
| N2 | 完成 | Office：CAP-07 跨行合并、CAP-03 幻灯片图片；Markdown CAP-08 表格网格编辑 | 单测 + GPU UI 回归通过 |
| N3 | 完成 | 双语门禁：`check-gpui-i18n.mjs` 透明允许清单 + 生成数据/key 字面量扫描；修复 Base64 过滤器/模型/tree/工具服务错误/任务 aria/图片占位文案 | `check-gpui-i18n` 0 违规；parity 通过 |
| N4 | 完成 | 可访问性：侧栏 navigation 语义 + UIA 自动走查脚本 + 无头树断言 | `gpui-a11y.ps1` 通过；GPUI 测试通过 |
| N5 | 完成 | 性能/发行：release 重建（19m24s，exe 71,057,920 B）、perf 3 轮（265/271ms / 77.1MB / CPU 0%）、长会话 36 切换稳态 +3.3%、便携 zip 24.09MiB + SBOM 1052 组件 + SHA256SUMS 校验 | 预算与资产门禁通过 |
| N6 | 完成 | 全量门禁 ×2（683 passed ×2）+ 评分卡与文档刷新（GPUI 90.80→94.55） | fmt/clippy/test ×2；scorecard validate 通过 |
