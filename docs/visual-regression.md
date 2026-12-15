# 视觉回归门禁（GPUI / Rune）

> 目标：把 P1-5 的「非文本区域 RMSE ≤2.5%」落成可复跑命令。脚本为
> `scripts/check-visual-rmse.ps1`，基线图按仓库隐私约定**不入库**
> （`.gitignore` 已排除 `prd/gpui-migration/baseline/*.png` 与 `evidence/*.png`）。

## 1. 为什么基线不进仓库

- 截图可能含账号、本机路径、IP、令牌等会话信息，AGENTS 明确禁止提交；
- 同一页面在 125% / 175% 缩放、不同 GPU 驱动下像素不同，跨机器基线会产生假失败；
- 因此 CI 只跑算法自检，真实对比在本地或自托管 runner（固定机器 + 固定缩放）执行。

## 2. 采集

```powershell
# GPUI：先启动 release 壳，再抓当前主窗（PrintWindow）
powershell -File scripts/gpui-capture.ps1 -Out dist/visual/current/gpui-text-editor-100.png

# Rune：headless 快照，不依赖真实窗口
cargo run --manifest-path apps/desktop-rune/Cargo.toml -- --snap dist/visual/current/rune-welcome.png --scene welcome
```

建议矩阵（P1-5）：GPUI/Rune 各 3 个页面（欢迎/文本编辑器/PDF）× 2 个宽度（100% / 80%），
文件名保持 `<shell>-<page>-<width>.png`，基线目录与当前目录结构一致。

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

`.github/workflows/ci.yml` 只执行 `-SelfTest`（合成图验证 0 / 非零 / 掩码三条路径），
不依赖截图资产。发布前在固定 runner 上跑完整对比，`dist/visual/rmse.json` 作为证据保留。

## 5. 当前状态（2026-12-15）

| 项              | 状态                                                       |
| --------------- | ---------------------------------------------------------- |
| 采集脚本        | GPUI `scripts/gpui-capture.ps1`；Rune `--snap` 已有        |
| RMSE 算法与门禁 | 已实现，自检通过（same=0% / diff=6.25% / masked=0%）       |
| 基线矩阵        | **未生成**：需固定机器/缩放，按第 2 节采集后再启用完整对比 |
| CI 完整对比     | 未接线（基线不入库；在自托管 runner 上执行）               |
