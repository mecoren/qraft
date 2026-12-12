# 第二十四轮验收记录：工具功能 1:1 与终态交付

> 2026-12-13 · 基线 `main` @ `f5ae24d`（desktop-rune 0.3.8）
> 口径：布局 / 信息架构 / 工具能力以 Qraft GPUI/Tauri 版为准；工艺 / 动效 / 性能 / 资源占用以 Argus 为基准。

## 1. 本轮关闭的差距

### 1.1 工具功能（对 GPUI/Tauri 1:1）

| 工具       | 对齐内容                                                                                                                                                                                                                                               |
| ---------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Base64     | 编码 10 模式（Text/URL/CSS/HTML/Hex/文件/图片/音频/视频/PDF）、解码 9 模式（Text/ASCII/Hex/Basic Auth/文件/图片/音频/视频/PDF）；模式行与开关同排；Data URL 前缀、十六进制大写、严格模式按方向/模式显隐；文件类编码读文件、解码嗅探 MIME + 预览/另存为 |
| 二维码     | 生成/读取双模式；读取用 `rqrr` 识别图片，失败给出可读错误；生成模式恢复输入区（此前单栏布局无输入入口，属不可用缺陷）                                                                                                                                  |
| GZip       | 文件通道：按方向压缩为 `.gz` / 解压为原始字节，结果可另存为                                                                                                                                                                                            |
| OTP        | 配置栏新增 Base32 密钥输入；TOTP/HOTP 按模式显隐周期/计数器（此前无密钥入口，工具不可用）                                                                                                                                                              |
| Basic Auth | 用户名/密码/Authorization 三段配置（密码遮罩），不再把凭据放在主输入区                                                                                                                                                                                 |
| UUID       | 版本改 Select（符合仓库控件口径），新增大写/连字符开关                                                                                                                                                                                                 |

字段框架新增三项通用能力：条件可见（`visible_when`）、按依赖值动态选项（`SelectDynamic`）、
同行复合控件（`Group`）；Base64/OTP/二维码/UUID 等均复用，不在视图里写工具分支。

### 1.2 编辑器与文档安全

- 保存前 mtime 冲突校验（文本编辑器 + Markdown）：磁盘内容被外部改写时拒绝覆盖并提示重新加载/忽略；
  仅时间戳变化（touch）不打扰用户。
- 窗口关闭新增 Markdown 草稿确认模态（保存并关闭 / 不保存 / 取消），此前未保存草稿会直接丢失。
- 外部修改轮询覆盖全部已打开标签，文件删除同样提示；重新加载/忽略按路径定位到对应标签。
- Office 网格按内容计算列宽（96–320px）并补 A/B/C… 列字母表头，不再固定 96px 截断。

### 1.3 壳层可达性

- 设置/关于：主题卡可聚焦并 Enter 激活；导航、关闭、收藏、快捷键重置、色板等自绘按钮补 Enter 激活。
- `Ctrl+,` / `Ctrl+Shift+A` 打开浮层时焦点落到面板关闭按钮，Tab 不再先穿底层页面。
- 侧栏折叠按钮、折叠轨图标、标题栏 popout 补 12px 悬停提示。
- 剪贴板建议保留最多 3 条：命令面板逐条展示，建议条取首条。
- Toast 右侧间距 40px → 20px（与 GPUI 规格一致）；扩展页内置卡补卡片阴影。

### 1.4 发版与供应链

- rc/灰度 tag：`release.yml` 自动置 `prerelease: true`，normalize 步骤沿用现有值，
  灰度版不再顶掉 `/releases/latest` 的稳定 `latest.json`。
- 更新包验签：下载后与启动前各校验一次 minisign 签名（与 Tauri 同一公钥），签名携带
  `version:` 时与清单版本比对（旧签名无该字段时按 Tauri 默认放行）；失败删除临时文件、拒绝启动。仅接受 `.exe`。
- exe 写入 Windows VERSIONINFO（版本/产品名/描述/图标），`package.mjs` 打包前读取
  `FileVersion`，版本与 `package.json` 不一致直接拒绝。
- 新增 `scripts/rune-sbom.mjs`：读 rune `Cargo.lock` 生成 CycloneDX 1.5 依赖清单
  （734 个组件），随 zip 与 Release 分发。
- 对齐校验扩到 13 项：发布清单锚点、双更新日志版本、脚本语法、exe 版本校验、SBOM 接线、
  theme/i18n 生成物一致性。

## 2. 质量门禁

```text
cargo fmt --check                       通过
cargo clippy --all-targets -D warnings  通过
cargo test                              248 passed / 0 failed / 1 ignored
node scripts/check-rune-parity.mjs --release
  tools 46/46 · versions 0.3.8 · shortcuts 30/30 · todo 0 · release 13/13 — 通过
```

新增回归：Base64 模式矩阵/文件 Data URL/二进制解码、GZip 文件往返、二维码生成→识别、
保存冲突判定、Markdown 脏标记、更新签名解析与非法签名拒绝。

## 3. 冒烟与制品

| 项                       | 结果                                                                                                             |
| ------------------------ | ---------------------------------------------------------------------------------------------------------------- |
| 46 工具 headless 冒烟 ×2 | **FAIL 0 ×2**（`1 passed / 248 filtered`）                                                                       |
| release 构建             | 退出码 0；`qraft-rune.exe` 72,697,856 B（69.3 MiB），`FileVersion 0.3.8`                                         |
| 便携包 + SHA256 + SBOM   | zip 29,147,879 B（27.8 MB）+ SHA256 `78960fba…d30cc`；含 exe/README/VERSION/SBOM；解压 exe 可启动；SBOM 734 组件 |
| 热启动 / RSS / 空闲 CPU  | 157 / 79 ms；85.6 / 88.2 / 84.7 MB；21.41%（首轮 Defender 扫描）/ 0.16% / 0%；应用内 first view 339.0 ms         |

口径：`scripts/gpui-argus-perf.ps1` 三轮（新二进制首轮含 Defender 扫描）；应用内阶段由
`QRAFT_RUNE_TIMING=1` 写入文件。第三轮 79 ms / 84.7 MB / 0% 与第二十三轮基线（64–81 ms /
84.7–84.9 MB / 0%）同档；first view 339 ms 优于上轮 331–379 ms 区间上沿。

## 4. 仍保留的边界与后续项

书面边界（与 GPUI/Tauri 同口径，不变）：

- PDF 表单/标注编辑、Office 版式写回、Markdown 内联 HTML 渲染；视频转 GIF 依赖 Windows Media Foundation。
- GitHub CI 不能编译本壳（依赖仓库外 rune-dev 快照），只跑静态对齐；编译门禁在本地/发版机器执行。
- 便携包只发 Windows x64，不接自更新；关于页更新检查只读官方 `latest.json`。

本轮审计发现、尚未关闭的后续项（按优先级）：

1. 标题栏 File/View 菜单；快捷键设置 14 项 vs GPUI 27 项（`Ctrl+O` 打开文件已接线）。
2. 全局搜索仍只索引活动缓冲，普通查找不高亮全部命中。
3. 文本比较仍为统一 diff 文本（缺双栏高亮/块导航/补丁导出）；正则缺匹配表/用例/调试/代码生成。
4. JSON 格式化缺树形/JSONPath/文档历史；图片转换缺缩放/背景/批量；PNG 压缩缺有损引擎；
   文件夹分析缺 search/file 模式与真实取消进度。
5. popout 仍是独立 `QraftApp`，跨窗口状态不共享、窗口几何未分别持久化。
6. PDF 仅当前页固定 1.5× 位图，无缩放/连续页/页面图片导出。
7. 标签生命周期缺固定/全部保存/关闭其他/重开已关闭；编辑内容草稿未随标签恢复。
8. 性能：首帧 331–379ms（Argus 299ms 档），全树每帧重建、Markdown 预览每帧解析，
   prefs 同步写盘；舞台已具备 `QRAFT_RUNE_TIMING`，下一步接 first-present 与帧分解。
