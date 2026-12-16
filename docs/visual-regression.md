# 视觉回归门禁（GPUI / Rune）

> 目标：把 P1-5 的「非文本区域 RMSE ≤2.5%」落成可复跑命令。脚本为
> `scripts/check-visual-rmse.ps1`，基线图按仓库隐私约定**不入库**
> （`.gitignore` 已排除 `prd/gpui-migration/baseline/*.png` 与 `evidence/*.png`）。

## 1. 为什么基线不进仓库

- 截图可能含账号、本机路径、IP、令牌等会话信息，AGENTS 明确禁止提交；
- 同一页面在 125% / 175% 缩放、不同 GPU 驱动下像素不同，跨机器基线会产生假失败；
- 因此 CI 只跑算法自检，真实对比在本地或自托管 runner（固定机器 + 固定缩放）执行。

## 2. 采集

一条命令采集固定矩阵（默认 `dist/visual/current`）：

```powershell
powershell -NoProfile -File scripts/run-visual-matrix.ps1 -Shell all -PromoteBaseline
```

- 页面：`welcome` / `editor` / `pdf`；宽度：`100`（1200×800）/ `80`（960×640）；
- Rune：headless `--snap`（`QRAFT_RUNE_SNAP_SIZE` 覆盖尺寸，debug 构建带 tooling）；
- GPUI：release 窗口（`QRAFT_GPUI_WINDOW_SIZE` 覆盖尺寸、`QRAFT_APP_IDENTIFIER` 隔离数据目录、
  `QRAFT_GPUI_PREFS` 隔离偏好）经 `gpui-capture.ps1` PrintWindow 捕获；
- `-PromoteBaseline` 把当前 12 张 PNG 复制到 `dist/visual/baseline`（截图不入库）。

单页手工采集仍可用原有命令：

```powershell
powershell -File scripts/gpui-capture.ps1 -Out dist/visual/current/gpui-text-editor-100.png
cargo run --manifest-path apps/desktop-rune/Cargo.toml -- --snap dist/visual/current/rune-welcome.png --scene welcome
```

## 3. 对比

```powershell
powershell -File scripts/check-visual-rmse.ps1 `
  -Baseline dist/visual/baseline `
  -Current dist/visual/current `
  -IgnoreRect "0,0,1280,120","0,640,1280,80" `
  -MaxRmsePct 2.5 `
  -JsonOut dist/visual/rmse.json
```

- `-IgnoreRect` 排除文本密集区域（标题栏/正文），只对非文本区域计算 RMSE；
- 两图尺寸必须一致；当前目录缺图、RMSE 超阈值、全部像素被排除都会以非零退出；
- 首次建立基线时，把当前目录人工复核后整体复制为基线，并在 PR 说明里记录采集机器/缩放。

## 4. CI 接线

- `.github/workflows/ci.yml` 执行 `-SelfTest`（合成图验证 0 / 非零 / 掩码三条路径），不依赖截图资产。
- `.github/workflows/visual-regression.yml` 在自托管 Windows GPU runner（`[self-hosted, rune-dev]`）上：
  构建 GPUI release 与 Rune headless debug → 从 Actions cache 恢复基线（key `qraft-visual-baseline-v1`）→
  运行 `run-visual-matrix.ps1 -Shell all -Baseline dist/visual/baseline`；cache miss 时先 Promote 基线再复跑一次并保存 cache。
  只上传 `dist/visual/current/rmse.json` artifact，截图留在 runner/本地，不入库。
- GitHub-hosted Windows runner 无交互式 GPU/桌面，不用于完整对比；首次运行需在已注册的自托管 runner 上触发。

## 5. 当前状态（2026-12-16）

| 项              | 状态                                                       |
| --------------- | ---------------------------------------------------------- |
| 采集脚本        | `scripts/run-visual-matrix.ps1` 一条命令生成 3 页面 × 2 宽度 × 2 壳（12 张）；GPUI/Rune 尺寸覆盖已接入 |
| RMSE 算法与门禁 | 已实现并改为 C# 像素循环加速；自检通过（same=0% / diff=6.25% / masked=0%） |
| 基线矩阵        | **已生成（本地固定机器）**：2026-12-16 采集并复跑；GPUI 6 张 RMSE 0%；Rune welcome/pdf 0%，editor 1.2593% / 1.4517%（光标闪烁时序），全部 ≤2.5% |
| CI 完整对比     | **已接线**：`.github/workflows/visual-regression.yml`（自托管 `rune-dev` Windows GPU runner + cache 基线；push main 相关路径 / workflow_dispatch）；本次本地未触发远端 runner |

证据：`dist/visual/rmse.json`（本地/runner 产物，不入库）、`prd/gpui-migration/64-visual-matrix.md`。
