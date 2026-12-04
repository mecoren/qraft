import io

p = 'prd/gpui-migration/.parts/02a-api-shell.md'
lines = io.open(p, encoding='utf-8').read().split('\n')

new_oklch = ("- **OKLCH 已有现成换算（2026-12-03 核实，修正本节旧判断）**：gpui-pre 只有 `rgb()/rgba()`"
             "（`gpui-pre-0.3.14/src/color.rs:14/20`），但 gpui-component 0.11 提供 "
             "`theme::color::oklch(lightness: f32, chroma: f32, hue: f32) -> Hsla`"
             "（`gpui-component-0.11.0/src/theme/color.rs:149`，OKLab→linear sRGB→sRGB，逐通道裁剪，无 alpha）。"
             "因此生成期**不必自研 OKLab 公式**：生成 `oklch(L, C, H)` 常量即可，含 `/ N%` 的 token 生成 alpha 并套 "
             "`Colorize::opacity(a)`；`color-mix()` 仍需生成期按 CSS 规则求值（Qraft 的 `--sidebar-layer` 等 token 涉及）。"
             "兜底：M0 抽样与 WebView2 实测差 >1 个 8bit 步进时切 `--srgb` 生成模式（登记 DIFF-THEME-02）。")

replacements = {
    'OKLCH 是迁移的最大缺口': new_oklch,
    'V1 | `KeyBinding::new`': "| V1 | `KeyBinding::new` 精确签名与行号 | ✅ 已核实：结构体在 `gpui-pre-0.3.14/src/keymap/binding.rs:10`（字段 `pub(crate)`）；`Keymap::new(Vec<KeyBinding>)` 在 `src/keymap.rs:51`，动作绑定构造器 M0 探针确认 |",
    'V3 | gpui 是否有 OKLCH': "| V3 | gpui 是否有 OKLCH 颜色类型 | ✅ 已核实：gpui-pre 无；gpui-component `theme/color.rs:149` 有 `oklch() -> Hsla` |",
    'V4 | `InputBaseState::set_value`': "| V4 | `InputBaseState::set_value` 等写值 API | ✅ 已核实：`gpui-base-0.11.0/src/input/base/state.rs:1312` `pub fn set_value(...)` |",
    'V6 | `ResizablePanelGroup`': "| V6 | `ResizablePanelGroup` 面板尺寸/最小尺寸配置 | ✅ 部分：`gpui-base-0.11.0/src/resizable/panel.rs:38` `impl ResizablePanelGroup`（尺寸参数待读实现） |",
}

out = []
hit = set()
for line in lines:
    replaced = False
    for key, val in replacements.items():
        if key in line:
            out.append(val)
            hit.add(key)
            replaced = True
            break
    if not replaced:
        out.append(line)

missing = set(replacements) - hit
assert not missing, f'missed: {missing}'
io.open(p, 'w', encoding='utf-8').write('\n'.join(out))
print('patched 02a, replaced', len(hit), 'lines')
