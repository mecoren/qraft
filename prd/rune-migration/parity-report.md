# desktop-rune 对齐度报告

> 由 `node scripts/check-rune-parity.mjs --write` 生成，勿手改。
> 版本 0.3.8 · 校验结果：**通过** · 生成于 2026-12-13T15:42:29.906Z

## 1. 工具覆盖

目录 46 个工具（46 口径），rune 实现 46 个。

| 类别       | 数量 | 明细                                         |
| ---------- | ---- | -------------------------------------------- |
| 目录工具   | 46   | `apps/desktop/src/lib/tool-catalog.ts`       |
| rune 分发  | 44   | run.rs `match id` 臂                         |
| 文档工具   | 3    | pdf_editor / office_editor / markdown_editor |
| 缺失       | 0    | 无                                           |
| 目录外分发 | 1    | json_repair                                  |

## 2. 版本同步

| 文件                                   | 版本  |
| -------------------------------------- | ----- |
| apps/desktop/package.json              | 0.3.8 |
| Cargo.toml [workspace.package]         | 0.3.8 |
| apps/desktop-rune/Cargo.toml           | 0.3.8 |
| apps/desktop-gpui/Cargo.toml           | 0.3.8 |
| apps/desktop/src-tauri/tauri.conf.json | 0.3.8 |

## 3. 快捷键文档

| README 键位      | 源码键         | 结果 |
| ---------------- | -------------- | ---- |
| `Ctrl+P`         | `p`            | 有   |
| `Ctrl+K`         | `k`            | 有   |
| `Ctrl+H`         | `h`            | 有   |
| `Ctrl+Shift+A`   | `a`            | 有   |
| `Ctrl+L`         | `l`            | 有   |
| `Ctrl+Shift+C`   | `c`            | 有   |
| `Ctrl+Shift+F`   | `f`            | 有   |
| `Ctrl+B`         | `b`            | 有   |
| `Ctrl+Shift+B`   | `b`            | 有   |
| `Ctrl+Enter`     | `enter`        | 有   |
| `Ctrl+O`         | `o`            | 有   |
| `Ctrl+,`         | `,`            | 有   |
| `Ctrl+S`         | `s`            | 有   |
| `Ctrl+Shift+S`   | `s`            | 有   |
| `Ctrl+W`         | `w`            | 有   |
| `Ctrl+Shift+W`   | `w`            | 有   |
| `Ctrl+N`         | `n`            | 有   |
| `Ctrl+O`         | `o`            | 有   |
| `Ctrl+Shift+T`   | `t`            | 有   |
| `Ctrl+Tab`       | `tab`          | 有   |
| `Ctrl+Shift+Tab` | `tab`          | 有   |
| `Alt+Left`       | `left`         | 有   |
| `Alt+Right`      | `right`        | 有   |
| `Shift+F7`       | `f7`           | 有   |
| `Ctrl+Shift+U`   | `u`            | 有   |
| `Ctrl+F`         | `f`            | 有   |
| `Ctrl+D`         | `d`            | 有   |
| `Ctrl+Shift+L`   | `l`            | 有   |
| `Alt+点击`       | on_input_press | 有   |
| `Ctrl+Alt+↑↓`    | `up`           | 有   |
| `Ctrl+Alt+↑↓`    | `down`         | 有   |
| `Ctrl+Shift+K`   | `k`            | 有   |
| `Ctrl+Shift+D`   | `d`            | 有   |
| `Alt+↑↓`         | `up`           | 有   |
| `Alt+↑↓`         | `down`         | 有   |
| `Ctrl+/`         | `/`            | 有   |
| `Ctrl+S`         | `s`            | 有   |
| `Ctrl+B`         | `b`            | 有   |
| `Ctrl+Alt+1`     | `1`            | 有   |
| `Ctrl+Alt+2`     | `2`            | 有   |

## 4. 占位扫描

TODO / FIXME：0 处。

## 5. 发版接线

| 检查项                                      | 结果 |
| ------------------------------------------- | ---- |
| apps/desktop-rune/scripts/package.mjs       | 有   |
| prd/rune-migration/04-release-process.md    | 有   |
| .github/workflows/ci.yml rune-static        | 有   |
| .github/workflows/rune-compile.yml 编译作业 | 有   |
| docs/release-checklist.md rune 章节         | 有   |
| package.mjs 版本化命名                      | 有   |
| package.mjs 校验 exe 版本                   | 有   |
| package.mjs 生成 SBOM                       | 有   |
| verify-portable.mjs 独立复验                | 有   |
| release.mjs 一键编排                        | 有   |
| upload-release.mjs 上传链路                 | 有   |
| rune-compile.yml tag 打包上传               | 有   |
| 可复现元数据接线                            | 有   |
| PORTABLE-README 与实现一致                  | 有   |
| apps/desktop-rune/README.md 打包接线        | 有   |
| CHANGELOG.md 含 0.3.8                       | 有   |
| changelog.ts 含 0.3.8                       | 有   |
| rune 脚本语法                               | 有   |
| 主题生成物一致                              | 有   |
| i18n 生成物一致                             | 有   |

## 6. 复现

```bash
node scripts/check-rune-parity.mjs --release --write
cd apps/desktop-rune && bash scripts/check.sh
```

编译门禁依赖本机 rune-dev 快照（`apps/desktop-rune/Cargo.toml` 的兄弟目录 path 依赖），
GitHub CI 只跑本静态校验；完整构建在本地/发版机器执行。
