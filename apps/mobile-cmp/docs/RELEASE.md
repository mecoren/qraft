# 发布流程（Qraft Mobile）

## 1. 版本号

唯一来源：`version.properties`

```properties
versionName=1.10.0
versionCode=12
```

改版本：

```bash
bash scripts/bump-version.sh 1.10.0
```

脚本会校验新版本高于当前版本、递增 `versionCode`，并同步 `AppInfo.kt`（关于页展示与构建内常量）。
任何手改这两处的行为都视为流程违规。发布前把变更写入 `CHANGELOG.md`，并在 `docs/PARITY.md`
中更新能力矩阵。

## 2. 签名

首次生成（密钥与口令必须进公司密码库，禁止入库）：

```bash
keytool -genkeypair -v \
  -keystore keystore/qraft-release.jks \
  -alias qraft -keyalg RSA -keysize 4096 -validity 10000 \
  -dname "CN=Qraft Mobile, O=Qraft, C=CN"
```

`keystore.properties`（已在 `.gitignore`）：

```properties
storeFile=keystore/qraft-release.jks
storePassword=…
keyAlias=qraft
keyPassword=…
```

CI 用仓库 Secret 注入：`KEYSTORE_BASE64`、`KEYSTORE_STORE_PASSWORD`、`KEYSTORE_KEY_PASSWORD`；
workflow 先 `base64 -d` 到临时文件再生成 `keystore.properties`，发布结束后由 `if: always()` 步骤删除签名材料（成功或失败均清理）。

## 3. 构建与门禁

```bash
bash scripts/check.sh     # JDK 自动解析 + 单测 + Debug APK + Android Lint + TODO/FIXME 扫描 + 目录对标 + 对标报告 + 脚本语法门禁
bash scripts/changelog-section.sh 1.10.0 # 提取版本更新日志（缺失即失败）
bash scripts/release.sh   # Android Lint + 单测 + Debug + Release 通用/分 ABI APK/AAB + SHA256SUMS + RELEASE_NOTES + release-manifest + verify-release
bash scripts/verify-release.sh release/v1.10.0   # 可单独复验版本/多 ABI/签名/体积/权限/网络白名单/清单
bash scripts/check-parity.sh                    # 移动端/桌面端目录 id、UI 入口与能力矩阵一致性
bash scripts/parity-report.sh                   # 生成常态化对标报告 docs/PARITY_REPORT.md（--check 校验是否过期）
bash scripts/promote-release.sh --version 1.10.0 --stage internal   # 灰度/正式发布推进记录（rollout.json）
bash scripts/perf-sample.sh --serial <adb-serial> --rounds 3   # 冷启动 / 温启动 / PSS 性能采样
```

`scripts/gradle-env.sh` 会先验证 `JAVA_HOME` 是否 JDK 17+，不满足时自动回退到 PATH 上的 java；
开发机 `JAVA_HOME` 指向 JDK 8 也不会阻断构建。

多 ABI 分包（`-Pqraft.abiSplits=true`）与 AAB 互斥：`release.sh` 先以分包配置构建通用 + 4 个分 ABI APK，
清理 R8 中间产物后再以默认配置执行 `bundleRelease` 生成 AAB。

产物落在 `release/v<version>/`：

- `Qraft-<version>-universal.apk`：签名通用 APK（含全 ABI），用于内测/侧载/灰度验证。
- `Qraft-<version>-<abi>.apk`：按 ABI 拆分的精简 APK（`armeabi-v7a` / `arm64-v8a` / `x86` / `x86_64`）。
- `Qraft-<version>.aab`：上架 Google Play 的 App Bundle。
- `SHA256SUMS`：全部 APK/AAB 的归档与分发校验。
- `RELEASE_NOTES.md`：从 `CHANGELOG.md` 提取的当前版本发布说明（缺失版本条目时 `release.sh` 直接失败）。
- `release-manifest.json`：版本号/versionCode/commit/UTC 构建时间/产物大小与 SHA-256 的机器可读清单（含 `abiApks`）。
- `rollout.json`：灰度推进/回滚记录（由 `scripts/promote-release.sh` 维护）。

`verify-release.sh` 强制校验：

0. 当前版本发布前必须通过 `lintDebug`（`check.sh` 与 `release.sh` 均已纳入）；源码门禁禁止 Material/SaltUI/原生 Compose 控件与 `AndroidView`/`android.widget`，Gradle UI 依赖声明仅允许 Miuix。
1. `version.properties` ↔ `AppInfo.kt` ↔ 通用/分 ABI APK badging 版本号/versionCode 一致。
2. `CHANGELOG.md` 包含当前版本条目；当前版本发布目录必须含非空 `RELEASE_NOTES.md` 与 `release-manifest.json`。
3. `SHA256SUMS` 校验通过（覆盖通用 APK、4 个分 ABI APK 与 AAB），发布清单为合法 JSON 且 versionName/versionCode/
   产物名/ABI/字节数/SHA-256 全部对齐；源码 `network_security_config.xml` 明文白名单必须且只能是 `ip-api.com`，
   `base-config` 必须禁止明文流量。
4. APK 不可调试、无未登记权限（仅允许 AndroidX 自动添加的
   `DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION`、IP 归属地显式查询所需 `android.permission.INTERNET`
   与自定义触感强度所需 `android.permission.VIBRATE`；
   APK 必须打包 `network_security_config`，明文白名单仅 `ip-api.com`），且分 ABI APK 只包含对应原生库、通用 APK 包含全部 ABI。
5. 全部 APK v2 签名校验通过。
6. 体积预算：通用 APK ≤ 10 MiB，分 ABI APK ≤ 8 MiB，AAB ≤ 12 MiB。

验收清单：

1. `testDebugUnitTest` 全绿（当前 235 项）。
2. APK 安装后冷启动成功，首页、工具页、设置、深色模式、返回栈正常。
3. 46 个工具按 `docs/PARITY.md` 抽检，关键路径可完成。
4. `adb shell dumpsys package cn.wait.qraft.mobile | grep version` 与 `version.properties` 一致。
5. 性能采样记录在 `docs/PERF.md`（可用 `scripts/perf-sample.sh` 复跑）。
6. CI release job 仅在 `v*` tag 触发，且必须先通过 tag 与 `version.properties` 一致性检查。
7. 正式发布：tag 构建通过后 workflow 用 `gh release create/upload` 创建/更新 GitHub Release，
   上传 APK、AAB、`SHA256SUMS`、`release-manifest.json`，并以 `RELEASE_NOTES.md` 作为发布说明。

## 4. 灰度发布

| 阶段 | 渠道 | 比例 | 观察窗口 | 晋级条件 |
| --- | --- | --- | --- | --- |
| 内测 | Internal testing | 团队 | 24–48h | 崩溃率 < 0.5%，无 P0/P1 |
| 灰度 1 | Closed testing | 5% | 24h | 崩溃率 < 0.3%，ANR < 0.2% |
| 灰度 2 | Production staged | 20% | 24h | 崩溃率 < 0.2%，启动 P90 < 1.5s |
| 全量 | Production | 100% | 持续 | 无新增 P0/P1 |

每阶段用 `release/v<version>/SHA256SUMS` 核对渠道产物；灰度期间保持上一版本 AAB 可回退。
每次推进/回滚都落盘到 `release/v<version>/rollout.json`：

```bash
bash scripts/promote-release.sh --version 1.10.0 --stage internal     # 内测
bash scripts/promote-release.sh --version 1.10.0 --stage closed       # 灰度 1（5%）
bash scripts/promote-release.sh --version 1.10.0 --stage staged       # 灰度 2（20%）
bash scripts/promote-release.sh --version 1.10.0 --stage production   # 全量（100%）
bash scripts/promote-release.sh --version 1.10.0 --status             # 查看已记录阶段
```

脚本在推进前自动跑 `verify-release.sh`，强制 `internal → closed → staged → production` 顺序，
记录 UTC 时间、commit、APK SHA-256、操作者与渠道比例；Play Console 侧仍需按上表人工操作分阶段发布。

## 5. 回滚预案

1. **暂停发布**：Play Console → Release → Halt rollout（保留现有安装）。
2. **回滚版本**：Release → “Roll back to previous release”，把线上版本回退到上一个 `versionCode`。
3. **热修**：如已全量，新增 `versionCode+1` 的修复版；禁止重发同 versionCode。
4. **证据留存**：保留 `release/v<bad>/SHA256SUMS`、`release-manifest.json`（含 commit 与构建时间）、
   崩溃堆栈与复现步骤，24h 内完成事故记录；并在 `rollout.json` 追加回滚记录：
   `bash scripts/promote-release.sh --version <bad> --rollback --reason "…"`。
5. **数据兼容**：`config` 与草稿都在 SharedPreferences，升级只做追加键；回滚不得删除旧键；
   1.1.0 起读取收藏/最近使用时会清洗未知或特殊 id 不清空合法旧数据。

## 6. 常态化对标

- 每次发版前跑 `scripts/check.sh`（含 `check-parity.sh` 与 `parity-report.sh --check`）与 `scripts/release.sh`。
- 对照 `docs/PARITY.md` 更新能力矩阵；新增工具必须同时更新桌面端 catalog id。
- 常态化对标报告 `docs/PARITY_REPORT.md` 由 `scripts/parity-report.sh` 生成，包含目录一致性、能力矩阵 ✅/◐ 统计与保留差异、
  单测规模、UI 依赖约束与发布产物清单；其中源码扫描对 `Material` / `SaltUI` / 原生 `BasicText(Field)` / `AndroidView` / `android.widget` 零容忍，`check.sh` 会校验它未过期。
- 每季度复跑 `docs/PERF.md` 的采样命令，与上一次中位数对比；有设备时用 `scripts/perf-sample.sh` 输出标准表。
- 依赖升级前查询 Maven Central `maven-metadata.xml` / Google Maven / Gradle 官方版本接口（当前核对日期 2026-12-27：Miuix 0.9.5-rc06、
  Compose MP 1.13.0、Kotlin 2.5.0、AGP 9.5.3、Gradle 9.9.4、BouncyCastle 1.87、kotlinx-datetime 0.9.1、Okio 3.19.0 均为最新稳定/候选版本）。
