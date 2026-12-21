# N11 本地产物刷新与打包收口（2026-12-21）

> 目的：把 `dist/nsh` 从 N7 旧包刷新为 N11 + 本轮长尾源码产物，并补齐更新清单签名与 dxcompiler 打包口径。
> 工具：nsh 0.10.1（GitHub Release `v0.10.1`，`nsh 0.10.1 (b799cb0)`，zip sha256 `85f8fd4b…b896`）。

## 1. 构建与测试

| 检查 | 结果 |
| --- | --- |
| `nsh check` | 通过（无类型错误；ext `qraft-native` debug 检查 5m44s + 构建 6m34s） |
| `nsh test`（隔离目录，首次冷构建） | **300 passed / 0 failed**（30m11s；Rust 测试 + TSX 300） |
| `nsh test`（隔离目录重置后复跑） | **300 passed / 0 failed**（38.2s；新增 JSON 精度告警/比较块复制断言包含在内） |
| `node scripts/check-nsh-parity.mjs` | **13/13 PASS**（nsh CLI 0.10.1 可用后唯一缺 CLI 项通过） |
| `nsh package --target windows --out .nsh/out` | 通过：TSX bundle 640.3 KB js / 718.3 KB bytecode；release runner 34m51s；更新归档 44,076,880 B |
| `package-windows.mjs --skip-build` | 通过：便携 zip 32,868,005 B（31.35 MiB）；SBOM 465 组件；`latest.json`/`latest-nsh.json`/`SHA256SUMS.txt` |
| `check-nsh-release-assets.mjs --dir dist/nsh` | **PASS**（7 资产哈希、便携 zip/latest-nsh、更新归档/latest.json、SBOM 字段一致） |
| `nsh-perf.ps1 -Rounds 3 -IdleSeconds 3 -Enforce` | **BUDGET_OK**：启动中位 405.2ms（预算 550）/ RSS 83.71MB（预算 100）/ 空闲 CPU 0%（预算 1%），采样负载 46% |

## 2. 产物

- `dist/nsh/Qraft/Qraft.exe` **81,513,984 B**（77.74 MiB）。
- `dist/nsh/Qraft-NSH-0.3.8-Windows-x64.zip` **32,868,005 B**（31.35 MiB），sha256 `81f0e87f…f753e`。
- `dist/nsh/Qraft-0.3.8-windows-x86_64.zip`（nsh 更新归档）44,076,880 B。
- `dist/nsh/qraft-nsh-sbom.cdx.json` 465 组件；`dist/nsh/latest.json`、`latest-nsh.json`、`SHA256SUMS.txt`。

## 3. 打包脚本收口

- **dxcompiler 口径**：nsh 0.10.1 预构建 CLI 的 runtime 自带 `dxcompiler.dll`（22 MB），但 Qraft
  `nsh.json` features 仅 `editor/highlight/math`、不含 `shader`；`package-windows.mjs` 现按 features
  剔除 `dxcompiler.dll` 及 licences（与 `nsh-cli` 对无 shader 视图 app 的口径一致），便携 zip 由
  42.65 MB 降回 32.87 MB；无 dll 时应用回退 FXC，启动/欢迎页走查正常。
- **更新清单签名**：`package-windows.mjs` 识别 `NSH_UPDATER_SECRET_KEY` 时向
  `nsh update-manifest` 传 `--key`，要求生成 `latest.json.sig` 并纳入 `SHA256SUMS.txt`；无该环境变量时
  保持 unsigned。`check-nsh-release-assets.mjs` 在签名文件存在时校验已登记且非空；
  `release-nsh.yml` 从 `secrets.NSH_UPDATER_SECRET_KEY` 注入临时 `.secret` 文件。
  `nsh keygen` + `update-manifest --key` 已用临时密钥实测生成/校验 `latest.json.sig`（未配置
  `updater.publicKey` 的 unsigned 路径保持可用；配置 publicKey 后无 `--key` 会拒绝）。
- 外部 gate 仍保留：`nsh.json` 未配置生产 `updater.publicKey`，真实 Release 下载→验签→安装未端到端执行；
  安装器仍由 release workflow 的 Inno Setup 生成。
