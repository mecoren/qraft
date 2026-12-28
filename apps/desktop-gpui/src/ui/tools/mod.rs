//! 已接入的 GPUI 工具视图。
//!
//! `ToolView` 是壳层唯一持有的工具实体：每个工具一个变体，打开工具时创建、
//! 切走即丢弃（M6 编辑器才需要 keepalive）。未实现的工具落 `Empty`，由
//! `tool_panel` 显示占位，不伪造可用界面。
//!
//! 注册表用宏生成：新增工具只需在 `tool_views!` 列表补一行（变体 / 访问器 /
//! 模块 / 类型 / toolId），并保证视图提供 `new(lang, window, cx)` 与
//! `render(lang, window, cx)`。

use gpui::{AnyElement, Context, IntoElement, Render, Window, div};

pub mod config;
pub mod diff;
pub mod json_ops;
pub mod json_repair;

macro_rules! tool_views {
    ($( $variant:ident / $accessor:ident => $module:ident : $ty:ident @ $id:literal ),* $(,)?) => {
        $( mod $module; )*
        $( use $module::$ty; )*

        /// 当前打开的工具视图。
        #[allow(clippy::large_enum_variant)] // 各工具视图体量差异大，变体按值持有以保持访问简单
        pub enum ToolView {
            /// 未接入的工具；面板显示占位提示。
            Empty,
            $( $variant($ty), )*
        }

        impl ToolView {
            /// 按 toolId 创建视图；未知 id 得到 `Empty`。
            pub fn create(
                id: &'static str,
                lang: crate::i18n::Lang,
                window: &mut Window,
                cx: &mut Context<Self>,
            ) -> Self {
                match id {
                    $( $id => Self::$variant($ty::new(lang, window, cx)), )*
                    _ => Self::Empty,
                }
            }

            /// 是否为未接入工具。
            pub const fn is_empty(&self) -> bool {
                matches!(self, Self::Empty)
            }

            $(
                /// 取当前工具的具体视图（类型不匹配时为 `None`）。
                pub const fn $accessor(&mut self) -> Option<&mut $ty> {
                    match self {
                        Self::$variant(view) => Some(view),
                        _ => None,
                    }
                }
            )*

            /// 渲染当前工具；`Empty` 由面板显示占位提示。
            pub fn render(
                &mut self,
                lang: crate::i18n::Lang,
                window: &Window,
                cx: &Context<Self>,
            ) -> AnyElement {
                match self {
                    $( Self::$variant(view) => view.render(lang, window, cx), )*
                    Self::Empty => div().into_any_element(),
                }
            }
        }
    };
}

impl ToolView {
    /// 文本编辑器是否打开着标签（标题栏菜单据此推导可用状态）。
    pub const fn editor_has_tabs(&self) -> bool {
        matches!(self, Self::TextEditor(view) if !view.tabs_empty())
    }

    /// 文本编辑器是否有未保存标签（Save All 可用状态）。
    pub fn editor_any_dirty(&self) -> bool {
        matches!(self, Self::TextEditor(view) if view.any_dirty())
    }

    /// 当前工具切走 / 切回：暂停或恢复后台轮询（时间戳横幅、TOTP 倒计时、
    /// 文本比较的滚动同步）。
    ///
    /// 工具实体在会话内保留以保存输入与滚动位置；若轮询不停，切走后仍会
    /// 每秒唤醒前台循环，空闲 CPU 与窗口最小化时的耗电都会偏高。
    pub fn set_active(&mut self, active: bool, window: &Window, cx: &Context<Self>) {
        match self {
            Self::Timestamp(view) => view.set_active(active, window, cx),
            Self::Otp(view) => view.set_active(active, window, cx),
            Self::TextCompare(view) => view.set_active(active, window, cx),
            Self::TextEditor(view) => view.set_active(active, window, cx),
            _ => {}
        }
    }

    /// 切换界面语言后刷新视图缓存的文案；未实现的语言无关视图直接忽略。
    pub fn relocalize(
        &mut self,
        lang: crate::i18n::Lang,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self {
            Self::Markdown(view) => view.relocalize(lang, window, cx),
            Self::Pdf(view) => view.relocalize(lang, window, cx),
            Self::Office(view) => view.relocalize(lang, window, cx),
            Self::TextCompare(view) => view.relocalize(lang, window, cx),
            _ => {}
        }
    }

    /// 关闭窗口前冲刷文本编辑器工作区；其余工具无持久化草稿。
    pub fn flush_workspace(&mut self, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.flush_workspace(cx);
        }
    }

    /// 文本编辑器左栏当前是否可见。
    pub const fn editor_sidebar_visible(&self) -> bool {
        matches!(self, Self::TextEditor(view) if view.sidebar_visible())
    }

    /// 把跨工具 handoff 文本写入接收方主输入位；未接入的工具忽略。
    ///
    /// `side` 只对文本比较有意义（0 修改后 / 1 修改前），其余工具忽略。
    pub fn apply_handoff(
        &mut self,
        text: String,
        side: u8,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self {
            Self::Base64(view) => view.set_handoff_text(text, window, cx),
            Self::Certificate(view) => view.set_handoff_text(text, window, cx),
            Self::Duplicate(view) => view.set_handoff_text(text, window, cx),
            Self::Hash(view) => view.set_handoff_text(text, window, cx),
            Self::Jwt(view) => view.set_handoff_text(text, window, cx),
            Self::JsonFormatter(view) => view.set_handoff_text(text, window, cx),
            Self::ListCompare(view) => view.set_handoff_text(text, window, cx),
            Self::PublicKey(view) => view.set_handoff_text(text, window, cx),
            Self::Qrcode(view) => view.set_handoff_text(text, window, cx),
            Self::TextEditor(view) => view.open_dropped_text(&text, window, cx),
            Self::TextCompare(view) => view.set_handoff_document(text, side, window, cx),
            Self::TextProcessor(view) => view.set_handoff_text(text, window, cx),
            Self::Timestamp(view) => view.set_handoff_text(text, window, cx),
            Self::Toml(view) => view.set_handoff_text(text, window, cx),
            _ => {}
        }
    }

    /// 文件关联/转发：按扩展名把路径载入对应文档工具。
    pub fn open_document_path(
        &mut self,
        path: &std::path::Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self {
            Self::Markdown(view) => view.open_document_path(path, window, cx),
            Self::Pdf(view) => view.open_document_path(path, window, cx),
            Self::Office(view) => view.open_document_path(path, window, cx),
            _ => {}
        }
    }

    /// Markdown 菜单动作转发：新建文档。
    pub fn markdown_new_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Self::Markdown(view) = self {
            view.new_document(window, cx);
        }
    }

    /// Markdown 菜单动作转发：打开文件。
    pub fn markdown_open_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Self::Markdown(view) = self {
            view.open_file(window, cx);
        }
    }

    /// Markdown 菜单动作转发：保存。
    pub fn markdown_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Self::Markdown(view) = self {
            view.save_document(window, cx);
        }
    }

    /// Markdown 菜单动作转发：另存为。
    pub fn markdown_save_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Self::Markdown(view) = self {
            view.save_as_document(window, cx);
        }
    }

    /// Markdown 菜单动作转发：关闭。
    pub fn markdown_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Self::Markdown(view) = self {
            view.close_document(window, cx);
        }
    }

    /// Markdown 菜单动作转发：导出 HTML。
    pub fn markdown_export_html(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Self::Markdown(view) = self {
            view.export_html(window, cx);
        }
    }

    /// Markdown 菜单动作转发：另存为 Markdown 文件。
    pub fn markdown_export_markdown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Self::Markdown(view) = self {
            view.export_markdown(window, cx);
        }
    }

    /// Markdown 菜单动作转发：复制 HTML 源码。
    pub fn markdown_copy_html(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if let Self::Markdown(view) = self {
            view.copy_html_source(cx);
        }
    }

    /// 文本编辑器菜单动作转发：新建标签。
    pub fn editor_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.new_tab(window, cx);
        }
    }

    /// 文本编辑器菜单动作转发：打开文件。
    pub fn editor_open_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.open_file(window, cx);
        }
    }

    /// 全局 Ctrl+Enter：触发当前工具的主执行动作；未注册的工具忽略。
    pub fn shortcut_execute(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self {
            Self::Base64(view) => view.shortcut_execute(window, cx),
            Self::Hash(view) => view.shortcut_execute(window, cx),
            Self::JsonFormatter(view) => view.shortcut_execute(window, cx),
            Self::Nanoid(view) => view.shortcut_execute(window, cx),
            Self::Ulid(view) => view.shortcut_execute(window, cx),
            Self::Uuid(view) => view.shortcut_execute(window, cx),
            Self::Regex(view) => view.shortcut_execute(window, cx),
            // 与 Tauri `useToolShortcutActions.execute` 覆盖一致：仅上述工具注册；
            // 其余工具均为输入即算，无独立执行按钮。
            _ => {}
        }
    }

    /// 全局 Ctrl+L：清空当前工具的输入区；未注册的工具忽略。
    pub fn shortcut_clear_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self {
            Self::Base64(view) => view.shortcut_clear_input(window, cx),
            Self::Gzip(view) => view.shortcut_clear_input(window, cx),
            Self::Html(view) => view.shortcut_clear_input(window, cx),
            Self::Sql(view) => view.shortcut_clear_input(window, cx),
            Self::Xml(view) => view.shortcut_clear_input(window, cx),
            Self::Yaml(view) => view.shortcut_clear_input(window, cx),
            Self::Toml(view) => view.shortcut_clear_input(window, cx),
            Self::JsonCsv(view) => view.shortcut_clear_input(window, cx),
            Self::Jwt(view) => view.shortcut_clear_input(window, cx),
            Self::Aes(view) => view.shortcut_clear_input(window, cx),
            Self::BasicAuth(view) => view.shortcut_clear_input(window, cx),
            Self::Hmac(view) => view.shortcut_clear_input(window, cx),
            Self::Otp(view) => view.shortcut_clear_input(window, cx),
            Self::Ipv4(view) => view.shortcut_clear_input(window, cx),
            Self::Hash(view) => view.shortcut_clear_input(window, cx),
            Self::Nanoid(view) => view.shortcut_clear_input(window, cx),
            Self::Ulid(view) => view.shortcut_clear_input(window, cx),
            Self::Uuid(view) => view.shortcut_clear_input(window, cx),
            Self::JsonArrayTable(view) => view.shortcut_clear_input(window, cx),
            Self::JsonFormatter(view) => view.shortcut_clear_input(window, cx),
            _ => {}
        }
    }

    /// 全局 Ctrl+Shift+C：复制当前工具的输出；未注册的工具忽略。
    pub fn shortcut_copy_output(&mut self, cx: &mut Context<Self>) {
        match self {
            Self::Base64(view) => view.shortcut_copy_output(cx),
            Self::Gzip(view) => view.shortcut_copy_output(cx),
            Self::Html(view) => view.shortcut_copy_output(cx),
            Self::Sql(view) => view.shortcut_copy_output(cx),
            Self::Xml(view) => view.shortcut_copy_output(cx),
            Self::Yaml(view) => view.shortcut_copy_output(cx),
            Self::Toml(view) => view.shortcut_copy_output(cx),
            Self::JsonCsv(view) => view.shortcut_copy_output(cx),
            Self::Jwt(view) => view.shortcut_copy_output(cx),
            Self::Aes(view) => view.shortcut_copy_output(cx),
            Self::BasicAuth(view) => view.shortcut_copy_output(cx),
            Self::Hmac(view) => view.shortcut_copy_output(cx),
            Self::Otp(view) => view.shortcut_copy_output(cx),
            Self::Ipv4(view) => view.shortcut_copy_output(cx),
            Self::Hash(view) => view.shortcut_copy_output(cx),
            Self::Nanoid(view) => view.shortcut_copy_output(cx),
            Self::Ulid(view) => view.shortcut_copy_output(cx),
            Self::Uuid(view) => view.shortcut_copy_output(cx),
            Self::JsonArrayTable(view) => view.shortcut_copy_output(cx),
            Self::JsonFormatter(view) => view.shortcut_copy_output(cx),
            _ => {}
        }
    }

    /// 全局 Ctrl+V：图片类工具从剪贴板粘贴图片；文本工具不接管。
    pub fn shortcut_paste_image(
        &mut self,
        lang: crate::i18n::Lang,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self {
            Self::ImageConverter(view) => view.load_clipboard(lang, window, cx),
            Self::ColorBlindness(view) => view.load_clipboard(cx),
            Self::ImageMetadata(view) => view.load_clipboard(window, cx),
            Self::PngCompressor(view) => view.load_clipboard(lang, window, cx),
            Self::Qrcode(view) => view.load_clipboard(window, cx),
            _ => {}
        }
    }

    /// 测试用：读取已接入快捷键的工具输出（目前覆盖 `NanoID` 清空与 JSON 智能解析断言）。
    #[cfg(test)]
    pub fn test_shortcut_output(&self, cx: &gpui::App) -> Option<String> {
        match self {
            Self::Nanoid(view) => Some(view.test_output(cx)),
            Self::JsonFormatter(view) => Some(view.test_output(cx)),
            _ => None,
        }
    }

    /// 文本编辑器菜单动作转发：打开文件夹。
    pub fn editor_open_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.open_folder(window, cx);
        }
    }

    /// 文本编辑器菜单动作转发：保存。
    pub fn editor_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.save(window, cx);
        }
    }

    /// 文本编辑器菜单动作转发：保存全部。
    pub fn editor_save_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.save_all(window, cx);
        }
    }

    /// 文本编辑器菜单动作转发：关闭当前标签。
    pub fn editor_close_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.close_active(window, cx);
        }
    }

    /// 文本编辑器菜单动作转发：关闭全部标签。
    pub fn editor_close_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.close_all(window, cx);
        }
    }

    /// 文本编辑器菜单动作转发：切换左栏。
    pub fn editor_toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.toggle_sidebar(cx);
        }
    }

    /// 文本编辑器菜单动作转发：折叠光标所在行。
    pub fn editor_fold_at_cursor(&mut self, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.fold_at_cursor(cx);
        }
    }

    /// 文本编辑器菜单动作转发：展开光标所在折叠。
    pub fn editor_unfold_at_cursor(&mut self, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.unfold_at_cursor(cx);
        }
    }

    /// 文本编辑器菜单动作转发：折叠全部。
    pub fn editor_fold_all(&mut self, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.fold_all(cx);
        }
    }

    /// 文本编辑器菜单动作转发：展开全部。
    pub fn editor_unfold_all(&mut self, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.unfold_all(cx);
        }
    }

    /// 全局「切换字符命名风格」：只对文本编辑器生效。
    pub fn editor_cycle_naming_case(
        &mut self,
        enabled: &[String],
        order: &[String],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Self::TextEditor(view) = self {
            view.naming_cycle(enabled, order, window, cx);
        }
    }

    /// 全局「切换大小写」：只对文本编辑器生效。
    pub fn editor_toggle_case(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.naming_toggle(window, cx);
        }
    }

    /// 文本比较差异导航（F7 / Shift+F7）。
    pub fn compare_navigate(&mut self, forward: bool, cx: &mut Context<Self>) {
        if let Self::TextCompare(view) = self {
            view.navigate_compare(forward, cx);
        }
    }

    /// 在文本编辑器中打开指定路径（文件关联/命令行）。
    pub fn open_editor_path(
        &mut self,
        path: std::path::PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Self::TextEditor(view) = self {
            view.open_path_external(path, window, cx);
        }
    }

    /// 文本编辑器全部可编辑 Tab 的 `(id, 标题, 内容)`（全局搜索使用）。
    pub fn editor_buffers(&self, cx: &gpui::App) -> Vec<(u64, String, String)> {
        match self {
            Self::TextEditor(view) => view.buffers(cx),
            _ => Vec::new(),
        }
    }

    /// 文本编辑器当前 Tab 的自动换行开关。
    pub fn editor_toggle_word_wrap(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.toggle_active_word_wrap(window, cx);
        }
    }

    /// 文本编辑器全局展示默认值（自动换行 / 缩进）同步。
    pub fn editor_set_display_defaults(
        &mut self,
        word_wrap: bool,
        tab_size: usize,
        insert_spaces: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Self::TextEditor(view) = self {
            view.set_display_defaults(word_wrap, tab_size, insert_spaces, window, cx);
        }
    }

    /// 文本编辑器缩进参考线开关。
    pub fn editor_set_indent_guides(
        &mut self,
        enabled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Self::TextEditor(view) = self {
            view.set_indent_guides(enabled, window, cx);
        }
    }

    /// 文本编辑器括号配对着色开关。
    pub fn editor_set_bracket_pair_colorization(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.set_bracket_pair_colorization(enabled, cx);
        }
    }

    /// 文本编辑器吸顶滚动开关。
    pub fn editor_set_sticky_scroll(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.set_sticky_scroll(enabled, cx);
        }
    }

    /// 文本编辑器 Minimap 开关。
    pub fn editor_set_minimap(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.set_minimap(enabled, cx);
        }
    }

    /// 文本编辑器悬浮提示开关。
    pub fn editor_set_hover(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.set_hover(enabled, cx);
        }
    }

    /// 跳到全局文本搜索命中，并在编辑器中高亮查询词。
    #[allow(clippy::too_many_arguments)]
    pub fn editor_jump_to_search_match(
        &mut self,
        tab_id: u64,
        line: u64,
        query: &str,
        case_sensitive: bool,
        regex: bool,
        whole_word: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Self::TextEditor(view) = self {
            view.jump_to_search_match(
                tab_id,
                line,
                query,
                case_sensitive,
                regex,
                whole_word,
                window,
                cx,
            );
        }
    }

    /// 替换文本编辑器指定 Tab 的内容；返回替换次数。
    #[allow(clippy::too_many_arguments)]
    pub fn replace_editor_tab(
        &mut self,
        tab_id: u64,
        needle: &str,
        replacement: &str,
        case_sensitive: bool,
        regex_mode: bool,
        whole_word: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> usize {
        match self {
            Self::TextEditor(view) => view.replace_tab_text(
                tab_id,
                needle,
                replacement,
                case_sensitive,
                regex_mode,
                whole_word,
                window,
                cx,
            ),
            _ => 0,
        }
    }
}

#[cfg(test)]
impl ToolView {
    /// 无头测试：聚焦当前编辑器的编辑区。
    pub fn editor_test_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self
            && let Some(editor) = view.active_editor()
        {
            editor.update(cx, |state, cx| state.focus(window, cx));
        }
    }

    /// 无头测试：读取查找栏可见性与 Tab 数（读取活动编辑器内置 find 状态）。
    pub fn editor_test_state(&self, cx: &gpui::App) -> (bool, usize) {
        match self {
            Self::TextEditor(view) => (view.test_find_visible(cx), view.test_tab_count()),
            _ => (false, 0),
        }
    }

    /// 无头测试：切换活动 Markdown 标签视图模式。
    pub fn editor_test_set_markdown_mode(
        &mut self,
        mode: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Self::TextEditor(view) = self {
            view.test_set_markdown_mode(mode, window, cx);
        }
    }

    /// 无头测试：激活第 `index` 个 Tab。
    pub fn editor_test_select_tab(&mut self, index: usize) {
        if let Self::TextEditor(view) = self {
            view.test_select_tab(index);
        }
    }

    /// 无头测试：活动 Tab 的 Markdown 视图模式。
    pub fn editor_test_markdown_mode(&self) -> &'static str {
        match self {
            Self::TextEditor(view) => view.test_markdown_mode(),
            _ => "edit",
        }
    }

    /// 无头测试：活动 Tab 已解析的 Markdown 预览块数。
    pub fn editor_test_markdown_block_count(&self, cx: &gpui::App) -> usize {
        match self {
            Self::TextEditor(view) => view.test_markdown_block_count(cx),
            _ => 0,
        }
    }

    /// 无头测试：写入编辑器内容并把光标放到指定字节偏移。
    pub fn editor_test_set_text_cursor(
        &mut self,
        text: &str,
        offset: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Self::TextEditor(view) = self {
            view.test_set_text_cursor(text, offset, window, cx);
        }
    }

    /// 无头测试：活动 Tab 文本。
    pub fn editor_test_text(&self, cx: &gpui::App) -> String {
        match self {
            Self::TextEditor(view) => view.test_active_text(cx),
            _ => String::new(),
        }
    }

    /// 无头测试：向活动编辑器输入文本并触发 Change 事件。
    pub fn editor_test_insert_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.test_insert_text(text, cx);
        }
    }

    /// 无头测试：活动 Tab 的后台分析缓存是否待回写。
    pub fn editor_test_analysis_dirty(&self) -> bool {
        match self {
            Self::TextEditor(view) => view.test_analysis_dirty(),
            _ => false,
        }
    }

    /// 无头测试：跳过确认态关闭当前 Tab。
    pub fn editor_test_force_close_active(&mut self, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.test_force_close_active(cx);
        }
    }

    /// 无头测试：活动选区。
    pub fn editor_test_selection(&self, cx: &gpui::App) -> Option<std::ops::Range<usize>> {
        match self {
            Self::TextEditor(view) => view.test_active_selection(cx),
            _ => None,
        }
    }

    /// 无头测试：固定活动 Tab 语言。
    pub fn editor_test_set_language(&mut self, language: &str) {
        if let Self::TextEditor(view) = self {
            view.test_set_language(language);
        }
    }

    /// 无头测试：折叠全部候选区域。
    pub fn editor_test_fold_all(&mut self, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.test_fold_all(cx);
        }
    }

    /// 无头测试：活动编辑器的折叠候选数。
    pub fn editor_test_fold_candidates(&self, cx: &gpui::App) -> usize {
        match self {
            Self::TextEditor(view) => view.test_fold_candidates(cx),
            _ => 0,
        }
    }

    /// 无头测试：打开编辑器的缩进浮层。
    pub fn editor_test_open_indent_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.test_open_indent_picker(window, cx);
        }
    }

    /// 无头测试：当前编辑 Tab 的自动换行开关。
    pub fn editor_test_word_wrap(&self) -> Option<bool> {
        match self {
            Self::TextEditor(view) => view.test_word_wrap(),
            _ => None,
        }
    }

    /// 无头测试：全局编辑器展示默认值。
    pub fn editor_test_global_display(&self) -> (bool, bool, usize) {
        match self {
            Self::TextEditor(view) => view.test_global_display(),
            _ => (true, true, 2),
        }
    }

    /// 无头测试：当前编辑 Tab 的缩进覆盖。
    pub fn editor_test_indent(&self) -> Option<(bool, usize)> {
        match self {
            Self::TextEditor(view) => view.test_indent(),
            _ => None,
        }
    }

    /// 无头测试：浮层高亮下标。
    pub fn editor_test_picker_index(&self) -> Option<usize> {
        match self {
            Self::TextEditor(view) => view.test_picker_index(),
            _ => None,
        }
    }

    /// 无头测试：打开语言浮层。
    pub fn editor_test_open_language_picker(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Self::TextEditor(view) = self {
            view.test_open_language_picker(window, cx);
        }
    }

    /// 无头测试：当前 Tab 的语言 id。
    pub fn editor_test_language(&self) -> Option<String> {
        match self {
            Self::TextEditor(view) => view.test_language(),
            _ => None,
        }
    }

    /// 无头测试：触发 F12 转到定义。
    pub fn editor_test_goto_definition(&mut self, cx: &mut Context<Self>) -> bool {
        match self {
            Self::TextEditor(view) => view.test_goto_definition(cx),
            _ => false,
        }
    }

    /// 无头测试：当前是否打开重命名符号浮层。
    pub fn editor_test_rename_symbol_picker(&self) -> bool {
        match self {
            Self::TextEditor(view) => view.test_rename_symbol_picker(),
            _ => false,
        }
    }

    /// 无头测试：编辑器 chrome 元素焦点句柄。
    pub fn editor_test_chrome_focus(
        &mut self,
        key: &str,
        cx: &Context<Self>,
    ) -> Option<gpui::FocusHandle> {
        match self {
            Self::TextEditor(view) => Some(view.test_chrome_focus(key, cx)),
            _ => None,
        }
    }

    /// 无头测试：文本编辑器当前激活标签下标。
    pub fn editor_test_active_index(&self) -> usize {
        match self {
            Self::TextEditor(view) => view.test_active_index(),
            _ => 0,
        }
    }

    /// 无头测试：写入重命名输入框内容。
    pub fn editor_test_set_picker_input(
        &mut self,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Self::TextEditor(view) = self {
            view.test_set_picker_input(value, window, cx);
        }
    }

    /// 无头测试：确认当前输入型浮层。
    pub fn editor_test_confirm_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Self::TextEditor(view) = self {
            view.test_confirm_picker(window, cx);
        }
    }

    /// 无头测试：当前重命名输入框内容。
    pub fn editor_test_picker_input_value(&self, cx: &gpui::App) -> Option<String> {
        match self {
            Self::TextEditor(view) => view.test_picker_input_value(cx),
            _ => None,
        }
    }

    /// 无头测试：活动编辑器参数提示快照。
    pub fn editor_test_signature_help(
        &self,
        cx: &gpui::App,
    ) -> Option<(String, Vec<String>, usize)> {
        match self {
            Self::TextEditor(view) => view.test_signature_help(cx),
            _ => None,
        }
    }

    /// 无头测试：活动 Tab 的诊断数量。
    pub fn editor_test_diagnostics(&self, cx: &gpui::App) -> usize {
        match self {
            Self::TextEditor(view) => view.test_diagnostics(cx),
            _ => 0,
        }
    }

    /// 无头测试：写入文本比较两侧内容并立即比较。
    pub fn compare_test_set_documents(
        &mut self,
        original: &str,
        modified: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Self::TextCompare(view) = self {
            view.test_set_documents(original, modified, window, cx);
        }
    }

    /// 无头测试：设置原始侧滚动偏移。
    pub fn compare_test_set_original_scroll(&mut self, y: f64, cx: &mut Context<Self>) {
        if let Self::TextCompare(view) = self {
            view.test_set_original_scroll(y, cx);
        }
    }

    /// 无头测试：执行一次滚动同步。
    pub fn compare_test_sync_scroll(&mut self, cx: &mut Context<Self>) {
        if let Self::TextCompare(view) = self {
            view.test_sync_scroll(cx);
        }
    }

    /// 无头测试：文本比较两侧滚动偏移。
    pub fn compare_test_scroll_offsets(&self, cx: &gpui::App) -> Option<(f64, f64)> {
        match self {
            Self::TextCompare(view) => view.test_scroll_offsets(cx),
            _ => None,
        }
    }

    /// 无头测试：文本比较两侧装饰区间。
    pub fn compare_test_decoration_ranges(
        &self,
        cx: &gpui::App,
    ) -> Option<text_compare::DecorationRanges> {
        match self {
            Self::TextCompare(view) => view.test_decoration_ranges(cx),
            _ => None,
        }
    }

    /// 无头测试：写入已知缩进。
    pub fn editor_test_set_indent(
        &mut self,
        insert_spaces: bool,
        tab_size: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if let Self::TextEditor(view) = self {
            view.test_set_indent(insert_spaces, tab_size, window, cx);
        }
    }
}

tool_views! {
    Aes / aes_mut => aes_crypto: AesCryptoView @ "aes_crypto",
    Base64 / base64_mut => base64_codec: Base64View @ "base64_codec",
    BasicAuth / basic_auth_mut => basic_auth: BasicAuthView @ "basic_auth_generator",
    Certificate / certificate_mut => certificate_decoder: CertificateDecoderView @ "certificate_decoder",
    ColorBlindness / color_blindness_mut => color_blindness_simulator: ColorBlindnessView @ "color_blindness_simulator",
    ColorConverter / color_converter_mut => color_converter: ColorConverterView @ "color_converter",
    Cron / cron_mut => cron_parser: CronParserView @ "cron_parser",
    Duplicate / duplicate_mut => duplicate_detector: DuplicateDetectorView @ "duplicate_detector",
    FolderAnalyzer / folder_analyzer_mut => folder_analyzer: FolderAnalyzerView @ "folder_analyzer",
    Gzip / gzip_mut => gzip_codec: GzipCodecView @ "gzip_codec",
    Hash / hash_mut => hash_calculator: HashCalculatorView @ "hash_calculator",
    Hmac / hmac_mut => hmac_generator: HmacView @ "hmac_generator",
    Html / html_codec_mut => html_codec: HtmlCodecView @ "html_codec",
    ImageConverter / image_converter_mut => image_converter: ImageConverterView @ "image_converter",
    ImageMetadata / image_metadata_mut => image_metadata: ImageMetadataView @ "image_metadata",
    IpParser / ip_parser_mut => ip_parser: IpParserView @ "ip_parser",
    Ipv4 / ipv4_mut => ipv4_subnet: Ipv4SubnetView @ "ipv4_subnet_calculator",
    JsonArrayTable / json_array_table_mut => json_array_table: JsonArrayTableView @ "json_array_table",
    JsonCsv / json_csv_mut => json_csv_converter: JsonCsvView @ "json_csv_converter",
    JsonFormatter / json_formatter_mut => json_formatter: JsonFormatterView @ "json_formatter",
    Jwt / jwt_mut => jwt_parser: JwtParserView @ "jwt_parser",
    ListCompare / list_compare_mut => list_comparer: ListComparerView @ "list_comparer",
    Lorem / lorem_mut => lorem_ipsum: LoremIpsumView @ "lorem_ipsum",
    Markdown / markdown_mut => markdown_editor: MarkdownEditorView @ "markdown_editor",
    Nanoid / nanoid_mut => nanoid_generator: NanoidGeneratorView @ "nanoid_generator",
    NumberBase / number_base_mut => number_base_converter: NumberBaseView @ "number_base_converter",
    Office / office_mut => office_editor: OfficeEditorView @ "office_editor",
    Otp / otp_mut => otp_generator: OtpGeneratorView @ "otp_generator",
    Password / password_mut => password_generator: PasswordGeneratorView @ "password_generator",
    Pdf / pdf_mut => pdf_editor: PdfEditorView @ "pdf_editor",
    PngCompressor / png_compressor_mut => png_compressor: PngCompressorView @ "png_compressor",
    PublicKey / public_key_mut => public_key_decoder: PublicKeyDecoderView @ "public_key_decoder",
    Qrcode / qrcode_mut => qrcode_tool: QrcodeToolView @ "qrcode_tool",
    Regex / regex_mut => regex_tester: RegexTesterView @ "regex_tester",
    Sql / sql_mut => sql_formatter: SqlFormatterView @ "sql_formatter",
    TextCompare / text_compare_mut => text_compare: TextCompareView @ "text_compare",
    TextEditor / text_editor_mut => text_editor: TextEditorView @ "text_editor",
    TextProcessor / text_processor_mut => json_minifier: TextProcessorView @ "json_minifier",
    Timestamp / timestamp_mut => timestamp_converter: TimestampConverterView @ "timestamp_converter",
    Toml / toml_mut => toml_formatter: TomlFormatterView @ "toml_formatter",
    Ulid / ulid_mut => ulid_generator: UlidGeneratorView @ "ulid_generator",
    Uuid / uuid_mut => uuid_generator: UuidGeneratorView @ "uuid_generator",
    VideoToGif / video_to_gif_mut => video_to_gif: VideoToGifView @ "video_to_gif",
    Xml / xml_mut => xml_formatter: XmlFormatterView @ "xml_formatter",
    Xsd / xsd_mut => xsd_tester: XsdTesterView @ "xml_xsd_tester",
    Yaml / yaml_mut => yaml_formatter: YamlFormatterView @ "yaml_formatter",
}

impl Render for ToolView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.render(crate::i18n::current(), window, cx)
    }
}
