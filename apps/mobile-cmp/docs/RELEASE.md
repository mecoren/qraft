# 发布流程（Qraft Mobile）

## 1. 版本号

唯一来源：`version.properties`

```properties
versionName=1.4.0
versionCode=5
```

改版本：

```bash
bash scripts/bump-version.sh 1.4.0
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
workflow 先 `base64 -d` 到临时文件再生成 `keystore.properties`，结束后删除。

## 3. 构建与门禁

```bash
bash scripts/check.sh     # JDK 自动解析 + 单测 + Debug APK + TODO/FIXME 扫描 + 目录对标 + 脚本语法门禁
bash scripts/changelog-section.sh 1.4.0 # 提取版本更新日志（缺失即失败）
bash scripts/release.sh   # 单测 + Debug + Release APK/AAB + SHA256SUMS + RELEASE_NOTES + release-manifest + verify-release
bash scripts/verify-release.sh release/v1.4.0   # 可单独复验版本/签名/体积/权限/清单
bash scripts/check-parity.sh                    # 移动端/桌面端目录 id 与实现入口一致性
bash scripts/perf-sample.sh --serial <adb-serial> --rounds 3   # 冷启动 / PSS 性能采样
```

`scripts/gradle-env.sh` 会先验证 `JAVA_HOME` 是否 JDK 17+，不满足时自动回退到 PATH 上的 java；
开发机 `JAVA_HOME` 指向 JDK 8 也不会阻断构建。

产物落在 `release/v<version>/`：

- `Qraft-<version>-universal.apk`：签名通用 APK，用于内测/侧载/灰度验证。
- `Qraft-<version>.aab`：上架 Google Play 的 App Bundle。
- `SHA256SUMS`：归档与分发校验。
- `RELEASE_NOTES.md`：从 `CHANGELOG.md` 提取的当前版本发布说明（缺失版本条目时 `release.sh` 直接失败）。
- `release-manifest.json`：版本号/versionCode/commit/UTC 构建时间/产物大小与 SHA-256 的机器可读清单。

`verify-release.sh` 强制校验：

1. `version.properties` ↔ `AppInfo.kt` ↔ APK badging 三者版本号/versionCode 一致。
2. `CHANGELOG.md` 包含当前版本条目；当前版本发布目录必须含非空 `RELEASE_NOTES.md` 与 `release-manifest.json`。
3. `SHA256SUMS` 校验通过，发布清单为合法 JSON 且 versionName/versionCode/产物名/字节数/SHA-256 全部对齐。
4. Release APK 不可调试、无未登记权限（仅允许 AndroidX 自动添加的
   `DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION`，无网络权限）。
5. APK v2 签名校验通过。
6. 体积预算：APK ≤ 10 MiB，AAB ≤ 12 MiB。

验收清单：

1. `testDebugUnitTest` 全绿（当前 111 项）。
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

## 5. 回滚预案

1. **暂停发布**：Play Console → Release → Halt rollout（保留现有安装）。
2. **回滚版本**：Release → “Roll back to previous release”，把线上版本回退到上一个 `versionCode`。
3. **热修**：如已全量，新增 `versionCode+1` 的修复版；禁止重发同 versionCode。
4. **证据留存**：保留 `release/v<bad>/SHA256SUMS`、`release-manifest.json`（含 commit 与构建时间）、
   崩溃堆栈与复现步骤，24h 内完成事故记录。
5. **数据兼容**：`config` 与草稿都在 SharedPreferences，升级只做追加键；回滚不得删除旧键；
   1.1.0 起读取收藏/最近使用时会清洗未知或特殊 id，不清空合法旧数据。

## 6. 常态化对标

- 每次发版前跑 `scripts/check.sh` 与 `scripts/release.sh`。
- 对照 `docs/PARITY.md` 更新「已验证」列；新增工具必须同时更新桌面端 catalog id。
- 每季度复跑 `docs/PERF.md` 的采样命令，与上一次中位数对比；有设备时用 `scripts/perf-sample.sh` 输出标准表。
- 依赖升级前查询 Maven Central `maven-metadata.xml`（当前核对日期 2026-12-20：Miuix 0.9.5-rc06、
  SaltUI 3.1.0、Compose MP 1.13.0、Kotlin 2.5.0、AGP 9.3.1、BouncyCastle 1.87 均为最新稳定/候选版本）。
