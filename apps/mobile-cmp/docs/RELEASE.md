# 发布流程（Qraft Mobile）

## 1. 版本号

唯一来源：`version.properties`

```properties
versionName=1.0.0
versionCode=1
```

改版本：

```bash
bash scripts/bump-version.sh 1.0.1
```

脚本会同步 `AppInfo.kt`（关于页展示）并递增 `versionCode`。任何手改这两处的行为都视为流程违规。
发布前把变更写入 `CHANGELOG.md`，并在 `docs/PARITY.md` 中更新能力矩阵。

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
bash scripts/check.sh     # 单测 + Debug APK + 占位符扫描
bash scripts/release.sh   # 单测 + Debug + Release APK/AAB + SHA256SUMS
```

产物落在 `release/v<version>/`：

- `Qraft-<version>-universal.apk`：签名通用 APK，用于内测/侧载/灰度验证。
- `Qraft-<version>.aab`：上架 Google Play 的 App Bundle。
- `SHA256SUMS`：归档与分发校验。

验收清单：

1. `testDebugUnitTest` 全绿（当前 21 项）。
2. APK 安装后冷启动成功，首页、工具页、设置、深色模式、返回栈正常。
3. 46 个工具按 `docs/PARITY.md` 抽检，关键路径可完成。
4. `adb shell dumpsys package cn.wait.qraft.mobile | grep version` 与 `version.properties` 一致。
5. 性能采样记录在 `docs/PERF.md`。

## 4. 灰度发布

| 阶段 | 渠道 | 比例 | 观察窗口 | 晋级条件 |
| --- | --- | --- | --- | --- |
| 内测 | Internal testing | 团队 | 24–48h | 崩溃率 < 0.5%，无 P0/P1 |
| 灰度 1 | Closed testing | 5% | 24h | 崩溃率 < 0.3%，ANR < 0.2% |
| 灰度 2 | Production staged | 20% | 24h | 崩溃率 < 0.2%，启动 P90 < 1.5s |
| 全量 | Production | 100% | 持续 | 无新增 P0/P1 |

## 5. 回滚预案

1. **暂停发布**：Play Console → Release → Halt rollout（保留现有安装）。
2. **回滚版本**：Release → “Roll back to previous release”，把线上版本回退到上一个 `versionCode`。
3. **热修**：如已全量，新增 `versionCode+1` 的修复版；禁止重发同 versionCode。
4. **证据留存**：保留 `release/v<bad>/SHA256SUMS`、崩溃堆栈与复现步骤，24h 内完成事故记录。
5. **数据兼容**：`config` 与草稿都在 SharedPreferences，升级只做追加键；回滚不得删除旧键。

## 6. 常态化对标

- 每次发版前跑 `scripts/check.sh` 与 `scripts/release.sh`。
- 对照 `docs/PARITY.md` 更新「已验证」列；新增工具必须同时更新桌面端 catalog id。
- 每季度复跑 `docs/PERF.md` 的采样命令，与上一次中位数对比。
