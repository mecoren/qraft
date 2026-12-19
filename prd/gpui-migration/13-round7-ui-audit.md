# 第七轮 UI 偏差审计（2026-12-08）

> 输入：43 个工具 + 4 页面 + 4 浮层；布局契约以 Qraft Tauri（`apps/desktop-tauri/src/`）为准，
> 工艺与动效参照 Argus。截图本地留存于 `evidence/r7-audit/`（按仓库规则不入库）。

## 1. 审计方法

1. **静态契约**：逐工具核对配置区（`ConfigSection` + caption 微标签、`h-7` 控件）、
   主区左右分栏（`ResizablePanelGroup` / 同构编辑框）、26px 面板标题栏、空态双向居中、
   底部状态栏与复制动作。
2. **真实进程截图**：43 个 toolId 逐个以 `QRAFT_GPUI_TOOL=<id>` 启动，PrintWindow 抓取
   `evidence/r7-audit/<id>.png`，拼图目检布局、溢出、错位与空态。
3. **浮层/页面**：标题栏、侧栏（展开/折叠）、欢迎、历史、扩展、设置（5 分区）、关于（4 分区）、
   搜索、命令面板、JSON 关闭确认/重命名、popout 窗口与主窗占位。
4. **动效**：遮罩 167ms 线性；Toast 250ms ease-out + 上移 16px 入场；侧栏 167ms 折叠；
   `reduce_motion` 直落。逐项目检或代码核对。

## 2. 本轮修正

| # | 工具/区域 | 偏差 | 修正 | 验证 |
| - | --------- | ---- | ---- | ---- |
| 1 | 全局空态 | `empty_hint` 长文案不换行，溢出面板左右边界 | 内容层 `w_full + max_w(520) + px(24) + text_center` 换行 | 正则「工具/单元测试」截图 |
| 2 | SQL 格式化器 | 关键字大小写/缩进下拉显示英文 `upper` / `2` | 改用 `case_*` / `indent_*` i18n 标签，选中项按索引映射 | `r7-sql-typed.png` |
| 3 | XML/XSD 测试器 | 预填样本不触发校验；实例校验错误无行号 | 构造后补一次 400ms 防抖校验；PSVI 实例路径回查 XML 行号 | `r7-xsd-invalid.png` |
| 4 | popout | 主窗与 popout 同时渲染同一实体导致卡死；主窗占位文案错误 | 主窗让出实体渲染权，显示「已在独立窗口打开」；关闭后自动恢复 | 真实进程打字 → 关闭 → 主窗保留内容 |
| 5 | 文本比较 |「只看差异」只过滤下方列表，编辑区仍显示全文 | 并排模式收起编辑区、全高展示对齐差异；行内模式按可见窗口折叠 | `r7-text-compare-inline.png` |

## 3. 43 工具审计表

> 说明：本表是第七轮中段快照，用于截图批次与首批修正；随后第八轮独立三组审计又发现并修复
> 14 项 P1 与 8 项 P2，**逐工具最终结论以 `15-round8-ui-audit.md` 为准**。
>
> 结果：`一致` = 与 Tauri 布局契约一致；`已修` = 本轮修正后一致；
> `差异(登记)` = 受 GPUI 渲染能力限制且有等价呈现，已登记到验收文档 §4。

| 工具 | 配置区 | 主区分栏 | 标题栏/动作 | 空态/状态栏 | 结论 |
| ---- | ------ | -------- | ----------- | ----------- | ---- |
| aes_crypto | 一致 | 一致 | 一致 | 一致 | 一致 |
| base64_codec | 一致 | 一致 | 一致 | 一致 | 一致 |
| basic_auth_generator | 一致 | 一致 | 一致 | 一致 | 一致 |
| certificate_decoder | 一致 | 一致 | 一致（复制报告） | 一致 | 已修 |
| color_blindness_simulator | 一致 | 一致 | 一致 | 一致 | 一致 |
| color_converter | 一致 | 一致 | 一致 | 一致 | 一致 |
| cron_parser | 一致 | 一致 | 一致 | 一致 | 一致 |
| duplicate_detector | 一致 | 一致 | 一致 | 一致 | 一致 |
| folder_analyzer | 一致 | 一致 | 一致 | 一致 | 一致 |
| gzip_codec | 一致 | 一致 | 一致 | 一致 | 一致 |
| hash_calculator | 一致 | 一致 | 一致 | 一致 | 一致 |
| hmac_generator | 一致 | 一致 | 一致 | 一致 | 一致 |
| html_codec | 一致 | 一致 | 一致 | 一致 | 一致 |
| image_converter | 一致 | 一致 | 一致 | 一致 | 一致 |
| image_metadata | 一致 | 一致 | 一致（复制报告） | 一致 | 已修 |
| ip_parser | 一致 | 一致 | 一致 | 一致 | 一致 |
| ipv4_subnet_calculator | 一致 | 一致 | 一致 | 一致 | 一致 |
| json_array_table | 一致 | 一致 | 一致 | 一致 | 一致 |
| json_csv_converter | 一致 | 一致 | 一致 | 一致 | 一致 |
| json_formatter | 一致 | 一致 | 一致（多文档/重命名/固定） | 一致 | 已修 |
| json_minifier | 一致 | 一致 | 一致 | 一致 | 一致 |
| jwt_parser | 一致 | 一致 | 一致 | 一致 | 一致 |
| list_comparer | 一致 | 一致 | 一致 | 一致 | 一致 |
| lorem_ipsum | 一致 | 一致 | 一致 | 一致 | 一致 |
| nanoid_generator | 一致 | 一致 | 一致 | 一致 | 一致 |
| number_base_converter | 一致 | 一致 | 一致 | 一致 | 一致 |
| otp_generator | 一致 | 一致 | 一致 | 一致 | 一致 |
| password_generator | 一致 | 一致 | 一致 | 一致 | 一致 |
| png_compressor | 一致 | 一致 | 一致 | 一致 | 一致 |
| public_key_decoder | 一致 | 一致 | 一致 | 一致 | 一致 |
| qrcode_tool | 一致 | 一致 | 一致 | 一致 | 一致 |
| regex_tester | 一致 | 一致 | 一致（四模式） | 一致 | 已修 |
| sql_formatter | 已修 | 一致 | 一致（实时） | 一致 | 已修 |
| text_compare | 一致 | 一致（内联/并排） | 一致 | 一致 | 已修 |
| text_editor | 一致 | 一致 | 一致 | 一致 | 一致 |
| timestamp_converter | 一致 | 一致 | 一致 | 一致 | 一致 |
| toml_formatter | 一致 | 一致 | 一致 | 一致 | 一致 |
| ulid_generator | 一致 | 一致 | 一致 | 一致 | 一致 |
| uuid_generator | 一致 | 一致 | 一致 | 一致 | 一致 |
| video_to_gif | 一致 | 一致 | 一致 | 一致 | 一致 |
| xml_formatter | 一致 | 一致 | 一致 | 一致 | 一致 |
| xml_xsd_tester | 一致 | 一致 | 一致（真校验） | 一致 | 已修 |
| yaml_formatter | 一致 | 一致 | 一致 | 一致 | 一致 |

## 4. 页面与浮层

| 区域 | 检查点 | 结论 |
| ---- | ------ | ---- |
| 标题栏 | 32px、品牌、工具名 + popout、窗控 46×32、拖拽区 | 一致 |
| 侧栏（展开） | 搜索框、收藏、分类、右键菜单、active 指示条 | 一致 |
| 侧栏（折叠） | rail 图标、active 顶条、167ms 宽度过渡 | 一致 |
| 欢迎页 | Hero、4 KPI、最近使用、分类工具卡 | 一致 |
| 历史页 | 列表、清空确认、空态 | 一致 |
| 扩展页 | 分组、空态 | 一致 |
| 设置 | 5 分区、拖动/缩放、主题预览、快捷键录制 | 一致 |
| 关于 | 4 分区、changelog、许可、组件 | 一致 |
| 搜索 / 命令面板 | 尺寸、分组、键盘、关闭按钮 | 一致 |
| popout | 无侧栏、共享实体、关闭回写、主窗占位 | 已修 |
| Toast | 250ms ease-out 上移 16px 入场、2.5s 停留、悬停暂停 | 一致 |
| 遮罩/浮层 | 167ms 线性淡入、`reduce_motion` 直落 | 一致 |

## 5. 结论

- 43 工具逐张截图采集：`TOTAL 43 FAIL 0`；拼图目检未发现新的溢出、错位或空态塌缩。
- 中段修正 5 类共 6 处；第八轮独立审计继续修复 14 项 P1 + 8 项 P2（见 `15-round8-ui-audit.md`），
  剩余 15 项 P2 已逐条登记。
- 无法用 GPUI 原生 view zone 复刻的行为（内联可编辑、并排折叠编辑区）以等价呈现替代，
  登记于 `14-round7-verification.md` §4。
