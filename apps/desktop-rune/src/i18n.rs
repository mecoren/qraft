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
