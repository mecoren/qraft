# 第十七轮验收（上一轮边界清零：壳层 / 输入 / 工具 / 图片后台）

> 输入：`30-round17-completion-plan.md`；四路只读审计（更新/图片/缓存/字体、IME/列表/拖放/取色器、工具细节、Argus 范式）。
> 口径：布局/交互以 Qraft Tauri+React 为基准；组件工艺与性能以 Argus 为基准。
> 证据：`r17-*` 截图仅本地留存；本文只记录文字结论与命令结果。

## 1. 本轮关闭项

### 1.1 壳层 / 更新 / 输入 / 动效

| 项 | 交付 |
| -- | ---- |
| 更新模态 | About 之上叠全窗遮罩 + 居中卡（448px），标题/当前版本/说明/进度/三动作；检查到新版本自动打开，「稍后再说」清空状态关闭；下载中禁用全部按钮并拦截 Esc/遮罩关闭 |
| 下载进度 | `ureq` 按 64KB 块流式写盘，读 `Content-Length` 回调百分比；后台原子量 + 80ms UI 轮询，避免逐块唤醒；总长未知时显示 0% 文案；失败回填错误并允许重试 |
| IME 守卫 | `platform::is_ime_composing` 通过 `ImmGetCompositionStringW` 判断合成态；`main` 注册 `intercept_keystrokes`，合成期间阻止 action 分发（上屏按键不受影响） |
| 页面动效 | 新增 `PAGE_TRANSITION` 250ms；切欢迎/工具/历史/扩展时 Content 区 24px 水平位移（布局终态、仅绘制偏移），`reduce_motion` 直接落终态 |
| 工具视图 LRU | `tool_views` 上限 8，按最近使用淘汰；当前工具、popout 工具与 `text_editor` 固定不淘汰；换语言时清空顺序表 |
| 字体枚举 | 移除设置打开时的 UI 线程 `all_font_names`；改 DirectWrite 后台枚举（`installed_font_families`），完成后回到 UI 建候选；等宽列表按 Tauri 关键词评分排序，已保存但未安装的字体仍可见 |
| 偏好异步写 | `PrefsStore::save_async` 后台线程 + 唯一临时文件；全局代次保证只有最新快照能 rename；`Drop` 同步 flush。UI 10 处写盘全部改为异步 |
| 命令面板/搜索滚动 | 方向键选中后按「逻辑行 → 直接子元素」映射调用 `ScrollHandle::scroll_to_item`，跨分组标题/空态索引正确；文本搜索按文件分组标题映射 |
| 拖放高亮 | 根视图 `drag_over::<ExternalPaths>` 整窗浅色提示；Base64/GZip/Hash/QR/图片转换/PNG/视频/GIF/文件夹/JSON/文本比较 11 个落点加 primary 5% 底色 |
| 自定义 accent | 启动与切换 Custom 调色板时真正应用已保存 accent；支持 `#RGB` 缩写；按 WCAG 3:1 选近白/近黑前景；派生 15%/20% hover 底色与 button/tokens |
| 图片背景取色器 | 转换器背景色改为 `ColorPicker` + hex 输入 + 预设三向同步；JPEG/关闭背景时保持禁用语义 |

### 1.2 工具

| 项 | 交付 |
| -- | ---- |
| 字节格式统一 | 新增 `logic::units::human_bytes`，严格对齐 Tauri `formatBytes`（1024 进制、<1024 整数 B、≥100 取整）；about / hash / folder / gzip / image converter / metadata / png / text editor / video / base64 共 10 处替换 |
| TOML 错误定位 | 解析后端 `L{line}:C{col}`，结果标题栏出现可点击 chip；点击把输入编辑器光标移到错误行列并聚焦；未命中定位时保持纯文本错误条；补齐对齐/排序行 hint |
| JSON 错误定位 | 解析错误位置芯片改为可点击，跳转输入编辑器对应行列；树行按类型着色（字符串/数字/布尔/null）；每个容器最多 1000 个可见子节点并显示「已省略其余 N 个」提示 |
| 正则确认 | 删除单条用例/清空全部改为两段式确认条（标题 + 说明 + 取消/确认），与 Tauri Popover 语义一致；测试模式编译失败显示「请先修正正则: 标题: 详情」 |
| 时间戳 meta | 结果标题栏展示输入字节 + 耗时；本地时区标签解析 IANA 名称（如 `Local timezone (Asia/Shanghai)`）；星期按所选时区计算（修复 UTC 跨日偏差） |
| cron 步长描述 | 日字段 `*/n`、月字段 `*/n` 不再回退原文：分别输出「每 n 天 …」「每 n 个月的每天 …」；新增 zh/en 文案并重建 i18n（2279 keys） |
| 图片单图后台化 | 转换器：读文件/解码/预览、缩放/合成/编码/预览、保存写盘全部移出 UI 线程，载入与转换各有代次守卫；PNG：读/解码/预览、压缩输出解码/预览、保存写盘后台化；元数据：读文件/解析/预览与剪贴板路径后台化 |
| 取消与竞态 | 所有单图任务存 `Task`，新请求替换即取消；`load_seq`/`convert_seq` 丢弃过期结果；连续拖入多张不会串图 |

### 1.3 Argus 工程范式对照

| 项 | 交付 |
| -- | ---- |
| 更新状态机 | 单飞检查/安装、下载进度节流（80ms UI 轮询）、失败可重试、安装中禁止关闭（对应 Argus `UpdatePhase`/`PROGRESS_EVERY` 的简化模型） |
| 后台任务 | 统一 `cx.spawn_in + background_executor().spawn`；后台返回 owned 数据，UI 只创建 `RenderImage` 纹理；generation 丢弃过期结果 |
| 模态浮层 | 更新卡沿用遮罩 + 96%→100% 缩放 250ms / 83ms 淡入、167ms 缩放 + 100ms 淡出；减少动效直接落终态 |
| 列表滚动 | 混合高度列表用 `ScrollHandle::scroll_to_item` + 标题感知索引（Argus chooser/菜单同套路） |
| 字体/偏好 | DirectWrite 后台枚举、单飞；偏好后台写盘 + 退出 flush（对应 Argus `system_fonts.rs` / `prefs.rs`） |

## 2. 门禁结果

| 项 | 结果 |
| ---- | ---- |
| `cargo fmt --all -- --check` | 通过 |
| `cargo clippy -p qraft-gpui --all-targets -- -D warnings` | 通过 |
| `cargo test -p qraft-gpui` | **497 passed / 0 failed**（新增 13：更新弹窗、accent、字体排序、滚动映射、LRU、页面代次、字节边界、TOML 定位、JSON 1000 子节点、时区星期） |
| workspace `cargo test -p qraft -p qraft-core -p qraft-runtime --locked` | 通过（core 261 / runtime 83） |
| `pnpm test` | 190 文件 / **2217 用例** 通过 |
| `pnpm typecheck` / `pnpm lint` | 通过；lint 0 error / 159 既有 warning |
| CI prettier `pnpm prettier --check "apps/desktop-tauri/src/**/*.{ts,tsx,css}"` | 通过 |
| 生成物 `--check`（theme/i18n/catalog/about/search/regex） | 全部一致 |
| `check-gpui-tools` / `check-gpui-ledger --strict` | 43/43；台账通过 |
| release 43 工具冒烟 | `TOTAL 43 FAIL 0` ×2 |
| 性能（release，系统空闲） | first-frame 306 / 276 / 286 ms；external 450 / 326 / 330 ms；RSS 68.7 / 68.7 / 68.9 MB；空闲 CPU 0 / 0 / 0% |
| 便携包 | `dist/gpui-portable-v0.3.8.zip` 19.8 MB |

## 3. 仍存边界（书面登记）

| 项 | 说明 | 原因 |
| -- | ---- | ---- |
| 更新安装方式 | GPUI 只支持 NSIS/便携自动更新；MSI/DMG/DEB 手动分流仍由 Tauri 壳提供 | GPUI 壳只交付 Windows 便携/安装版，不新增安装器形态 |
| cron 自然语言 | 已补日/月 `*/n` 步长；`#`/`L`/`W` 等扩展、月步长叠加具体日/周仍回退表达式原文 | 完整 cronstrue 移植成本高；Tauri 侧英文界面也硬编码中文，GPUI 已按界面语言本地化 |
| TOML 错误输出 | 错误 chip 可跳转；错误条仍叠在结果上方并保留上一次成功输出，未把错误文本写进输出编辑器 | 与既有 GPUI 工具错误条模式一致，避免清空用户上次结果 |
| 模板搜索 | 正则右侧页签共用搜索框（占位沿用快捷参考文案），未单独加「模板」占位与空态文案 | 两页签数据量与交互相同，属文案级差异 |
| JSON 右键菜单 | 未新增树行右键菜单 | 审计确认 Tauri `JsonTreeView.tsx` 没有右键菜单；本轮只补真实差距（类型着色/1000 子节点/错误跳转） |
| JSON 视图切换 a11y | 视图切换按钮未补 `role=group`/`aria-pressed` | 属可访问性增强，未纳入本轮边界清单 |

## 4. 提交

- `4eaae9b` docs(gpui): 第十七轮实施计划
- `623bfb1` feat(gpui): 更新模态与进度、IME 守卫、页面动效、视图缓存与字体偏好收口
- `975512e` feat(gpui): 工具交互与图片后台化（字节统一/错误跳转/取色器/单图异步）
- `601f233` fix(gpui): 时间戳按所选时区计算星期、正则测试编译错误提示
- `10125c5` fix(gpui): 更新弹窗 Esc 仅关闭弹窗、未知长度不显示进度条
- `64debc6` feat(gpui): cron 日/月步长自然语言描述
