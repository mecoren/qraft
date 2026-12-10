# 第十六轮验收（三路审计驱动的 1:1 收口，2026-12-10）

> 输入：`28-round16-completion-plan.md`；三路只读审计（Tauri 壳层 25 项 / 43 工具 27 项 / Argus 工程范式 20 项）。
> 口径：布局/交互以 Qraft Tauri+React 为基准；组件工艺与性能以 Argus 为基准。
> 证据：`r16-*` 截图（仅本地留存）；本文只记录文字结论。

## 1. 本轮关闭项

### 1.1 壳层 / 页面

| 项 | 交付 |
| -- | ---- |
| 欢迎页工具网格 | `flex_wrap` 改为 `grid`，亚像素取整不再把第 4 列挤到下一行；新增无头几何用例 |
| 侧栏激活指示条 | 折叠栏与展开行改用 `sidebar-primary` 渐变、20px 高、inset ring 与 medium 字重 |
| 折叠栏可访问性 | 工具提示 + `aria-label` + `aria-selected`；侧栏搜索结果对设置/扩展页不再提供收藏/弹窗菜单 |
| 标题栏 | 工具名 320px 截断 + 描述 tooltip；popout 入口 32px 命中区；popout 窗口左对齐；File/View 菜单快捷键右对齐 |
| 设置页 | 快捷键录制行 36px/mono/按需清空；字号/字重五按钮；开关行 `items-start`、14/12 字号；下拉恢复常规高度；重开回到默认分区 |
| 搜索面板 | 命中高亮遵循大小写/整词/正则；替换全部给出成功/无匹配 Toast 并禁用空结果按钮；44px 输入、替换栏图标 + primary 按钮、分组标题/计数徽标/加载更多/已加载计数对齐 Tauri |
| 命令面板 | 行高/字号/图标签名与检测行图标 + 分类徽标 |
| 关于/扩展页 | 信息表 14px + medium 值 + 卡片阴影；导航 accent 选中态；扩展页分组分隔线、字号与末行无边框 |
| 共享配置栏 | 空 `headerHint` 不再渲染「配置」标题行 |

### 1.2 工具

| 项 | 交付 |
| -- | ---- |
| 图片转换器 | WebP 有损质量滑杆生效 |
| JSON 格式化器 | 树默认展开前两层 + 展开/收起全部 + 容器计数；树行复制路径/值；无效树输出专用文案；输入格式识别徽标；10 MB 预检；Repair 对合法 JSON 给出专用提示；统计悬浮显示顶层键 |
| 子网计算器 | 每行只复制值；拆分前缀显示 `/N` |
| 进制转换器 | 位宽「不限制 / 8 bit…」本地化 |
| HTML / Lorem / TOML | 转义级别、粒度、缩进标签本地化 |
| AES / 二维码 / Base64 | 口令不匹配专用错误；非图片拖入给类型提示；执行中按钮禁用并显示「执行中」 |

### 1.3 Argus 工程范式

| 项 | 交付 |
| -- | ---- |
| 滚动条 | 设置/侧栏/欢迎/扩展/命令面板/搜索/历史全部挂主题滚动条；历史列表用绝对定位 `gpui-base Scrollbar` |
| 文本搜索 | 一次渲染只扫描一遍编辑器缓冲（结果缓存按查询/选项/批次失效）；替换后主动失效 |
| 侧栏区域 | 新增 `RegionKind::Navigation`；搜索/展开分类只刷新侧栏；折叠动画期间逐帧重绘该区域 |
| 减少动效 | 依赖 `gpui-base::init` 的系统读取，并在窗口激活时重读 |
| 窗口还原 | 按保存坐标所在显示器的有效 DPI 换算，夹回工作区；测试环境跳过显示器探测 |
| 单实例 | 仅最小化时 `SW_RESTORE`，先 `AllowSetForegroundWindow` 再置前 |
| 模态门控 | 浮层打开时 15 个全局动作全部不穿透；关闭后焦点归还打开者 |
| 历史页 | Ctrl+H 聚焦列表、选中项随方向键滚动到可见 |
| Mica | 按解析后的调色板同步 `DWMWA_USE_IMMERSIVE_DARK_MODE`（主窗/主题切换/系统外观变化） |
| 后台开销 | 文件转发队列与剪贴板轮询在窗口不活跃时降频/跳过；Toast 上限 4 条 |

## 2. 门禁结果

| 项 | 结果 |
| -- | ---- |
| `cargo fmt --all -- --check` | 通过 |
| `cargo clippy -p qraft-gpui --all-targets -- -D warnings` | 通过 |
| `cargo test -p qraft-gpui` | **484 passed / 0 failed**（新增 3：欢迎网格、设置下拉行、窗口夹取） |
| workspace `cargo test -p qraft -p qraft-core -p qraft-runtime --locked` | 通过（core 261 / runtime 83） |
| `pnpm test` | 190 文件 / **2217 用例** 通过 |
| `pnpm typecheck` / `pnpm exec prettier --check` / `pnpm lint` | 通过；lint 0 error / 159 既有 warning |
| 生成物 `--check`（theme/i18n/catalog/about/search/regex） | 全部一致 |
| `check-gpui-tools` / `check-gpui-ledger --strict` | 43/43；1267 行通过 |
| release 43 工具冒烟 | `TOTAL 43 FAIL 0` ×2 |
| 性能（release，系统空闲） | first-frame 309 / 322 / 305 ms；RSS 77.6 MB；空闲 CPU 0 / 0.16 / 0% |
| 便携包 | `dist/gpui-portable-v0.3.8.zip` 19.6 MB |

## 3. 仍存边界（书面登记）

| 项 | 说明 | 原因 |
| -- | ---- | ---- |
| 更新流程 | 仍是关于页内联卡片，未改模态 + 进度条 | 需要新增 Overlay 类型与下载进度状态机，本轮未纳入 |
| 图片工具单图路径 | 读/解码/缩放/编码仍在 UI 线程（批量路径已后台） | 涉及各工具任务取消与预览纹理生命周期，需单独一轮 |
| 工具箱缓存上限 | `tool_views` 仍无 LRU 上限 | 与图片缓冲释放一起做，避免只砍视图不释放内存 |
| IME 合成守卫 | 全局动作未检查合成态 | 需遍历 InputState 的 marked range，缺少统一 API |
| 命令面板/搜索选中滚动 | 已挂滚动条，但 `scroll_to_item` 对非列表子项没有可靠几何 | 需把结果列表改为 uniform_list |
| 字体枚举/偏好写盘 | 首次打开设置仍同步枚举字体；prefs 仍同步写 | 需要后台线程 + 退出 flush，改动面较大 |
| 页面切换动效 | 仍为状态直切 | 与侧栏动画不同，需要独立的 250ms 位移层 |
| 字节格式化 | 仍有 6 处独立实现 | 统一会触及全部工具的状态栏文案，需单独回归 |
| TOML 错误定位 / JSON 右键菜单 / 拖放高亮 / 取色器 / 正则删除确认 / cron 自然语言 / 时间戳 meta | 未在本轮关闭 | 审计 P2 项，逐项工作量大于本轮剩余时间 |

> 审计中两条误报已核实并撤回：JMESPath 实际已接通（`json_ops::jmespath_available()` 为 true）；展开侧栏未选中项颜色本就用 `sidebar_foreground`。
