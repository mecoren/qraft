# 第二十八轮实施计划：发版链路闭环、文档一致性、功能与工艺收口

> 2026-12-13 · 基线 `main` @ `bdceb15`（desktop-rune 0.3.8）
> 口径沿用 `00-implementation-plan.md`：布局/信息架构以 Qraft GPUI/Tauri 为准，
> 工艺/动效/性能以 Argus 为基准；技术栈 rune + rune-kit，代码全部落在 `apps/desktop-rune`。
> 本轮目标：把第二十七轮验收 §4 之外的「流程与交付缺口」清零——发版链路对齐 Tauri
> 的「产物独立复验 + CI 打包上传 + 可复现元数据 + 回滚核验」，并修正随包文档/UI 文案
> 与已实现能力不一致处；功能与工艺差距按审计结果补入 P3/P4。

## 1. 完成条件（Oracle）

1. `bash scripts/check.sh` 退出码 0（fmt / clippy / 全量 test，连续两遍）。
2. `node scripts/check-rune-parity.mjs --release` 退出码 0，且新增发版接线项全部通过。
3. `node apps/desktop-rune/scripts/verify-portable.mjs` 对真实产物退出码 0：
   zip/sha256/exe VERSIONINFO/SBOM/内容清单逐项一致。
4. `node apps/desktop-rune/scripts/release.mjs --check` 静态编排自检 0（不触发全量构建）。
5. 文档一致性：`PORTABLE-README.md`、关于页更新文案、PDF 空态提示与实现一致；
   `check-rune-parity` 增加「文档能力声明」扫描，禁止已知过期措辞回归。
6. 46 工具 headless 冒烟 ×2 FAIL 0；release 构建 + 打包 + 性能不低于第二十七轮
   （79/63 ms、84.9–85.0 MB、空闲 0–0.16%）。
7. 验收文档 `13-round28-verification.md` 回填；分支合并 `main`，工作区干净。

## 2. 节点

| 节点 | 交付 | 预估值 | 验收 |
| ---- | ---- | ------ | ---- |
| P0 | 基线：`check.sh` 301 passed、parity 14/14、场景截图与现状盘点 | 0.3h | 命令输出 |
| P1 | **发版闭环**：`verify-portable.mjs` 独立复验（sha256/清单/VERSIONINFO/SBOM 元数据）、`release.mjs` 一键编排（门禁→冒烟×2→对齐→审计→`--locked` 构建→打包→复验→上传清单）、`rune-compile.yml` tag 时打包并上传 Release、parity 发版接线扩项 | 2.0h | 真实产物复验 0；编排 `--check` 0；YAML/parity 0 |
| P2 | **可复现元数据**：VERSION.txt 与 SBOM 写入 git HEAD（含 dirty 标记）、rune-dev 快照指纹（Cargo.lock SHA256）、rustc 版本；文档补 `--locked` 与快照指纹口径 | 0.8h | SBOM properties 断言；两次打包 serial 稳定 |
| P3 | **功能差距收口**：`json_minifier` 槽位恢复为「文本处理工具」（33 项转换 + 查找替换 + 提取 + 统计，纯函数取自 GPUI 同源实现）；JSON 格式化补压缩 / 实体类生成（TS/Java/Go/Rust/Python/C#）；重复检测补子串模式与保留首次/保留最后/全部删除；HMAC 算法与 base64url；密码小写/易混淆字符/数量 1000；NanoID 自定义字母表；OTP 校验码；SQL 大小写/压缩；XML 压缩；进制 2–36 / 全进制 / 位宽 | 2.0h | 每项单测；`textproc` / `duplicates` 场景 |
| P4 | **工艺差距收口**：滚动条 Qraft CSS 口径（10px 槽 / 6px 拇指 / 最短 28px / 三态颜色）；命令面板与全局搜索 Up/Down/Home/End/PageUp/PageDown + `scroll_into_view`；执行进度静态图标换 rune-kit 30fps Spinner | 1.5h | 滚动条单测；键盘处理编译/回归；场景截图 |
| P5 | **文档与 UI 文案一致性**：便携 README 的 PDF 表单/标注、Office 导出、Markdown 内联 HTML、popout 实时同步边界；关于页更新说明（下载+验签+安装）；PDF 空态提示；README 功能清单补文本处理/实体类/重复策略/哈希与进制选项；验收文档当前边界段 | 0.8h | 文案与代码/验收证据逐条对照；parity 文档扫描 |
| P6 | 终门禁、release/打包/性能、场景截图、验收文档、合并 `main` | 1.2h | 全绿 + 制品读数 |

## 3. 风险与对策

- **CI 自托管 runner 不可用**：rune 打包/上传作业与 `rune-compile` 同标签；托管 runner 不进入该作业，
  Tauri 主发布链不受影响。Release 不存在时作业内轮询等待，超时给出可读错误。
- **Release 与 Tauri 资产并发写**：rune 资产名已规范化且与 Tauri/GPUI 命名不重叠；上传走
  Release ID + `uploads.github.com` 直传，先删旧同名再建，幂等可重跑。
- **SBOM serial 不稳定**：serial 只由「版本 + Cargo.lock」派生，不掺时间戳；新增元数据不参与 serial。
- **文档扫描误报**：只对 `PORTABLE-README.md` 的「已知边界」段落做禁用短语断言，且短语与实现证据一一对应。

## 4. 提交计划

1. `feat(rune): 发版产物独立复验与一键编排`
2. `feat(rune): CI tag 打包上传与可复现元数据`
3. `feat(rune): …`（P3 功能项）
4. `feat(rune): …`（P4 工艺项）
5. `docs(rune): 第二十八轮验收与文档一致性修正`
6. `merge: rune 第二十八轮发版闭环与工艺收口`
