# 视觉回归矩阵验收（2026-12-16）

> 对应三壳评估计划 P1-3 / 交付状态 P1-5。

## 变更

- 新增 `scripts/run-visual-matrix.ps1`：一条命令采集 GPUI/Rune 的 welcome / editor / pdf ×
  100%（1200×800）/ 80%（960×640）共 12 张 PNG；`-PromoteBaseline` 生成基线，
  传 `-Baseline` 自动调用 `check-visual-rmse.ps1`。
- Rune `app::spec` 支持 `QRAFT_RUNE_SNAP_SIZE`（headless 截图尺寸覆盖）。
- GPUI `boot::window` 支持 `QRAFT_GPUI_WINDOW_SIZE`（仅截图/矩阵覆盖，且此时不读窗口状态），
  与 `QRAFT_APP_IDENTIFIER`/`QRAFT_GPUI_PREFS` 一起隔离数据目录和偏好。
- `check-visual-rmse.ps1` 的像素比较从 PowerShell 双层循环迁到内嵌 C# `QraftRmse.Measure`，
  2400×1600 矩阵复跑从分钟级降到秒级；`-SelfTest` 仍为 same=0% / diff=6.25% / masked=0%。

## 本机实测（2026-12-16，Windows 11 x64，AMD Radeon RX 6600 XT）

```text
run-visual-matrix.ps1 -Shell all -PromoteBaseline
  → 12 张 PNG：GPUI 6 张、Rune 6 张
  → GPUI 100% 2124×1412；80% 1704×1132
  → Rune 100% 2400×1600；80% 1920×1280
run-visual-matrix.ps1 -Shell all -Baseline dist/visual/baseline
  PASS gpui-editor-100.png rmse=0%
  PASS gpui-editor-80.png rmse=0%
  PASS gpui-pdf-100.png rmse=0%
  PASS gpui-pdf-80.png rmse=0%
  PASS gpui-welcome-100.png rmse=0%
  PASS gpui-welcome-80.png rmse=0%
  PASS rune-editor-100.png rmse=1.2593%
  PASS rune-editor-80.png rmse=1.4517%
  PASS rune-pdf-100.png rmse=0%
  PASS rune-pdf-80.png rmse=0%
  PASS rune-welcome-100.png rmse=0%
  PASS rune-welcome-80.png rmse=0%
  视觉回归 RMSE：全部通过（≤2.5%）
```

Rune editor 两次差异来自编辑器光标闪烁相位；其余复跑为 0%。基线截图按隐私规范留在
`dist/visual/baseline`（不入库），`dist/visual/current/rmse.json` 为本地证据。

## 仍未关闭

- 完整对比尚未接到 CI：GitHub-hosted Windows runner 无交互式 GPU/桌面，基线亦不入库；
  需固定缩放的自托管 runner 执行 `run-visual-matrix.ps1 -Baseline ...`。
- `-IgnoreRect` 默认仅遮标题栏（`0,0,2000,120`），文本区域内动态内容仍可能引入噪声，
  正式启用 CI 门禁时需按页面固定遮罩。
