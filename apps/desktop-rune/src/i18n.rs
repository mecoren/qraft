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
}
