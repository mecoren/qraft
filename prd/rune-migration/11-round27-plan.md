# 第二十七轮实施计划：清零第二十六轮 §4 遗留边界

> 2026-12-13 · 基线 `main` @ `d56738a`（desktop-rune 0.3.8）
> 口径沿用 `00-implementation-plan.md`；技术栈 rune + rune-kit，代码全部落在 `apps/desktop-rune`。
> 本轮目标：逐条关闭 `10-round26-verification.md` §4 的 4 组边界（能实现即实现，纯分发限制给出可执行的 CI 替代）。

## 1. 完成条件（Oracle）

1. `bash scripts/check.sh` 退出码 0（fmt / clippy / 全量 test，连续两遍）。
2. `node scripts/check-rune-parity.mjs --release` 退出码 0。
3. 本轮每个边界都有可执行验证：单测 / headless 渲染 / 场景截图。
4. 46 工具 headless 冒烟 ×2 FAIL 0；release 构建 + 打包 + 性能不低于第二十六轮。
5. 验收文档 `11-round27-verification.md` 回填；分支合并 `main`，工作区干净。

## 2. 节点

| 节点 | 交付 | 预估值 | 验收 |
| ---- | ---- | ------ | ---- |
| P1 | popout **实时同步**：同进程 epoch 槽（`SYNC_SLOT`）+ 400ms 指纹节流，双窗口改动互相同步（last-writer-wins），关闭仍保留快照回写 | 1.0h | 两 app 单测：发布/拉取/防回环/大文本跳过 |
| P2 | 编辑器查找**全文匹配底色**：语法 spans 末尾叠加 `Span::bg`，当前匹配强调色；超限（>1.5MB 或 >5000 匹配）降级 | 0.6h | 纯函数区间/颜色单测 + `editor-find` 截图 |
| P3 | 批量队列**持久化**（prefs.batch_queues 路径，启动/开工具恢复为待处理）+ 左栏「打开的编辑器」**纵向拖拽排序** | 1.0h | prefs 往返单测 + headless 纵向拖拽 |
| P4 | Markdown **内联 HTML** 白名单转换：sanitize（去 script/style/事件属性/javascript: URL）+ `<b>/<i>/<code>/<a>/<img>/<br>/<h*>/<ul>/<li>/<blockquote>/<hr>` → Markdown | 1.2h | 转换/恶意输入单测 + `markdown-rich` 截图 |
| P5 | PDF **表单填写与保存**（AcroForm text/checkbox/choice，写 `/V` + `NeedAppearances`）+ **标注叠加**（text/note/highlight/strike 写入页面内容流；页面拖拽放置） | 2.5h | 表单夹具往返单测 + 标注落盘单测 + 截图 |
| P6 | Office **写回**：xlsx 导出当前工作表（zip+XML 最小工作簿）、docx 导出解析内容（段落/标题） | 2.0h | 导出字节结构断言 + 重新解析往返 |
| P7 | CI：新增 `rune-compile` 作业（自托管 runner 标签 `rune-dev`，检查快照后跑 `check.sh`），parity 静态项扩展；文档说明快照不可分发 | 0.5h | YAML lint + `check-rune-parity --release` |
| P8 | 终门禁、release/打包/性能、验收文档、合并 | 1.2h | 命令输出 |
