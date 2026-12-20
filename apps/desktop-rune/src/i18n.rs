//! 轻量双语表（zh-CN 源 / en-US 同步）。
//!
//! Qraft 的源文案是中文；这里每个调用点同时给出英文，缺一不可，因此不存在
//! 「英文漏翻」。工具名称/描述来自 `catalog` 的生成物，也带双语字段。

/// 界面语言。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    ZhCn,
    EnUs,
}

impl Lang {
    /// 与 Tauri `config.json` `general.language` 一致的 BCP-47 标识。
    pub const fn code(self) -> &'static str {
        match self {
            Self::ZhCn => "zh-CN",
            Self::EnUs => "en-US",
        }
    }

    /// 解析持久化值；未知值回退 zh-CN（与前端一致）。
    pub fn from_code(code: &str) -> Self {
        match code {
            "en-US" | "en" => Self::EnUs,
            _ => Self::ZhCn,
        }
    }

    pub const fn is_zh(self) -> bool {
        matches!(self, Self::ZhCn)
    }
}

/// 按语言取一条双语字面量。
pub const fn bi(lang: Lang, zh: &'static str, en: &'static str) -> &'static str {
    if lang.is_zh() { zh } else { en }
}

/// 共享逻辑（`logic/json_entity.rs`）使用的模板占位替换。
///
/// 只覆盖实体类生成需要的两个键：根节点不是对象时的注释。未知键原样返回，
/// 便于共享逻辑在缺失文案时仍给出可读输出而不是 panic。
pub fn t_with(lang: Lang, key: &str, args: &[(&str, &str)]) -> String {
    let template = match (lang.is_zh(), key) {
        (true, "tools.json_formatter.entity_root_not_object_slash") => {
            "// 根节点不是 JSON 对象,无法生成 {{lang}}\n// 推断的根类型:{{base}}"
        }
        (true, "tools.json_formatter.entity_root_not_object_hash") => {
            "# 根节点不是 JSON 对象,无法生成 {{lang}}\n# 推断的根类型:{{base}}"
        }
        (false, "tools.json_formatter.entity_root_not_object_slash") => {
            "// Root is not a JSON object; cannot generate {{lang}}\n// Inferred root type: {{base}}"
        }
        (false, "tools.json_formatter.entity_root_not_object_hash") => {
            "# Root is not a JSON object; cannot generate {{lang}}\n# Inferred root type: {{base}}"
        }
        _ => return key.to_string(),
    };
    args.iter()
        .fold(template.to_string(), |out, (name, value)| {
            out.replace(&format!("{{{{{name}}}}}"), value)
        })
}

#[path = "../../desktop-gpui/src/i18n/generated/en_us.rs"]
#[allow(dead_code)]
mod en_us;
#[path = "../../desktop-gpui/src/i18n/generated/zh_cn.rs"]
#[allow(dead_code)]
mod zh_cn;

/// 按点分 key 查 GPUI 生成的双语表（当前用于正则模板库名称/分类）。
pub fn lookup(lang: Lang, key: &str) -> Option<&'static str> {
    let table = if lang.is_zh() {
        zh_cn::KEYS
    } else {
        en_us::KEYS
    };
    table
        .binary_search_by(|(candidate, _)| (*candidate).cmp(key))
        .ok()
        .map(|index| table[index].1)
}

/// 让 Rune 内建文案（输入框右键菜单、标题栏按钮、Markdown/搜索辅助文字）跟随界面语言。
///
/// 英文直接沿用 Rune 默认值（返回 `None`）；中文逐项映射。`set_locale` 同时决定拼写
/// 词典名的显示语言。启动与切换语言时各调用一次即可。
pub fn install_rune_labels(lang: Lang) {
    rune::labels::set_locale(lang.code());
    rune::set_labels(move |label| {
        use rune::Label;
        if !lang.is_zh() {
            return None;
        }
        Some(match label {
            Label::Cut => "剪切".to_string(),
            Label::Copy => "复制".to_string(),
            Label::Paste => "粘贴".to_string(),
            Label::SelectAll => "全选".to_string(),
            Label::Undo => "撤销".to_string(),
            Label::Redo => "重做".to_string(),
            Label::LearnSpelling => "添加到词典".to_string(),
            Label::NoGuesses => "没有拼写建议".to_string(),
            Label::Spellcheck => "拼写检查".to_string(),
            Label::SpellcheckLanguages => "拼写检查语言".to_string(),
            Label::Minimize => "最小化".to_string(),
            Label::Maximize => "最大化".to_string(),
            Label::Restore => "还原".to_string(),
            Label::Zoom => "缩放".to_string(),
            Label::Close => "关闭".to_string(),
            Label::BringAllToFront => "前置全部窗口".to_string(),
            Label::StartDictation => "开始听写…".to_string(),
            Label::EmojiAndSymbols => "表情与符号".to_string(),
            Label::About(app) => format!("关于 {app}"),
            Label::Services => "服务".to_string(),
            Label::Hide(app) => format!("隐藏 {app}"),
            Label::HideOthers => "隐藏其他".to_string(),
            Label::ShowAll => "显示全部".to_string(),
            Label::Quit(app) => format!("退出 {app}"),
            Label::MoreNestedLines(1) => "还有 1 行嵌套内容".to_string(),
            Label::MoreNestedLines(n) => format!("还有 {n} 行嵌套内容"),
            Label::OpenLink => "打开链接".to_string(),
            Label::CopyLink => "复制链接".to_string(),
            Label::SaveImageAs => "图片另存为…".to_string(),
            Label::CopyImage => "复制图片".to_string(),
            Label::CopyImageAddress => "复制图片地址".to_string(),
            Label::Clear => "清除".to_string(),
            Label::CloseTab => "关闭标签".to_string(),
            Label::Working => "处理中".to_string(),
            Label::NeedsAttention => "需要处理".to_string(),
            Label::Unread => "未读".to_string(),
            Label::Failed => "失败".to_string(),
            Label::Loading => "加载中".to_string(),
            Label::Search(Some(name)) if !name.is_empty() => format!("搜索 {name}"),
            Label::Search(_) => "搜索".to_string(),
            Label::ZoomIn => "放大".to_string(),
            Label::ZoomOut => "缩小".to_string(),
            Label::ZoomToFit => "缩放到适合".to_string(),
            Label::ContextMenu => "上下文菜单".to_string(),
            Label::MoveUp => "上移".to_string(),
            Label::MoveDown => "下移".to_string(),
            Label::PreviousMatch => "上一个匹配".to_string(),
            Label::NextMatch => "下一个匹配".to_string(),
            Label::NoMatches => "没有匹配".to_string(),
            Label::MatchCount(current, total) => format!("第 {current} 个，共 {total} 个"),
            _ => return None,
        })
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_codes_roundtrip() {
        assert_eq!(Lang::from_code("zh-CN"), Lang::ZhCn);
        assert_eq!(Lang::from_code("en-US"), Lang::EnUs);
        assert_eq!(Lang::from_code("unknown"), Lang::ZhCn);
    }

    #[test]
    fn pick_returns_both_languages() {
        assert_eq!(bi(Lang::ZhCn, "设置", "Settings"), "设置");
        assert_eq!(bi(Lang::EnUs, "设置", "Settings"), "Settings");
    }

    #[test]
    fn rune_labels_follow_interface_language() {
        install_rune_labels(Lang::ZhCn);
        assert_eq!(rune::labels::label(rune::Label::Cut), "剪切");
        assert_eq!(rune::labels::label(rune::Label::Close), "关闭");
        assert_eq!(
            rune::labels::label(rune::Label::MatchCount(2, 5)),
            "第 2 个，共 5 个"
        );
        install_rune_labels(Lang::EnUs);
        assert_eq!(rune::labels::label(rune::Label::Cut), "Cut");
        assert_eq!(rune::labels::label(rune::Label::Close), "Close");
    }
}
