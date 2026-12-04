//! 已接入的 GPUI 工具视图。
//!
//! `ToolView` 是壳层唯一持有的工具实体：每个工具一个变体，打开工具时创建、
//! 切走即丢弃（M6 编辑器才需要 keepalive）。未实现的工具落 `Empty`，由
//! `tool_panel` 显示占位，不伪造可用界面。

use gpui::{AnyElement, Context, IntoElement, Render, Window, div};

mod aes_crypto;
mod basic_auth;
pub mod config;
mod cron_parser;
mod hash_calculator;
mod hmac_generator;
mod html_codec;
mod ipv4_subnet;
mod json_csv_converter;
mod jwt_parser;
mod list_comparer;
mod lorem_ipsum;
mod nanoid_generator;
mod number_base_converter;
mod password_generator;
mod sql_formatter;
mod timestamp_converter;
mod toml_formatter;
mod ulid_generator;
mod uuid_generator;
mod xml_formatter;
mod xsd_tester;
mod yaml_formatter;

use crate::i18n::Lang;
use aes_crypto::AesCryptoView;
use basic_auth::BasicAuthView;
use cron_parser::CronParserView;
use hash_calculator::HashCalculatorView;
use hmac_generator::HmacView;
use html_codec::HtmlCodecView;
use ipv4_subnet::Ipv4SubnetView;
use json_csv_converter::JsonCsvView;
use jwt_parser::JwtParserView;
use list_comparer::ListComparerView;
use lorem_ipsum::LoremIpsumView;
use nanoid_generator::NanoidGeneratorView;
use number_base_converter::NumberBaseView;
use password_generator::PasswordGeneratorView;
use sql_formatter::SqlFormatterView;
use timestamp_converter::TimestampConverterView;
use toml_formatter::TomlFormatterView;
use ulid_generator::UlidGeneratorView;
use uuid_generator::UuidGeneratorView;
use xml_formatter::XmlFormatterView;
use xsd_tester::XsdTesterView;
use yaml_formatter::YamlFormatterView;

/// 当前打开的工具视图。
pub enum ToolView {
    /// M3 尚未接入的工具；面板显示占位提示。
    Empty,
    Uuid(UuidGeneratorView),
    Toml(TomlFormatterView),
    Password(PasswordGeneratorView),
    Nanoid(NanoidGeneratorView),
    Ulid(UlidGeneratorView),
    BasicAuth(BasicAuthView),
    Hmac(HmacView),
    Html(HtmlCodecView),
    NumberBase(NumberBaseView),
    Ipv4(Ipv4SubnetView),
    ListCompare(ListComparerView),
    Lorem(LoremIpsumView),
    JsonCsv(JsonCsvView),
    Jwt(JwtParserView),
    Yaml(YamlFormatterView),
    Xml(XmlFormatterView),
    Aes(AesCryptoView),
    Cron(CronParserView),
    Sql(SqlFormatterView),
    Xsd(XsdTesterView),
    Hash(HashCalculatorView),
    Timestamp(TimestampConverterView),
}

impl ToolView {
    /// 按 toolId 创建视图；M3 尚未接入的工具得到 `Empty`。
    pub fn create(
        id: &'static str,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        match id {
            "uuid_generator" => Self::Uuid(UuidGeneratorView::new(lang, window, cx)),
            "toml_formatter" => Self::Toml(TomlFormatterView::new(lang, window, cx)),
            "password_generator" => Self::Password(PasswordGeneratorView::new(lang, window, cx)),
            "nanoid_generator" => Self::Nanoid(NanoidGeneratorView::new(lang, window, cx)),
            "ulid_generator" => Self::Ulid(UlidGeneratorView::new(lang, window, cx)),
            "basic_auth_generator" => Self::BasicAuth(BasicAuthView::new(lang, window, cx)),
            "hmac_generator" => Self::Hmac(HmacView::new(lang, window, cx)),
            "html_codec" => Self::Html(HtmlCodecView::new(lang, window, cx)),
            "number_base_converter" => Self::NumberBase(NumberBaseView::new(lang, window, cx)),
            "ipv4_subnet_calculator" => Self::Ipv4(Ipv4SubnetView::new(lang, window, cx)),
            "list_comparer" => Self::ListCompare(ListComparerView::new(lang, window, cx)),
            "lorem_ipsum" => Self::Lorem(LoremIpsumView::new(lang, window, cx)),
            "json_csv_converter" => Self::JsonCsv(JsonCsvView::new(lang, window, cx)),
            "jwt_parser" => Self::Jwt(JwtParserView::new(lang, window, cx)),
            "yaml_formatter" => Self::Yaml(YamlFormatterView::new(lang, window, cx)),
            "xml_formatter" => Self::Xml(XmlFormatterView::new(lang, window, cx)),
            "aes_crypto" => Self::Aes(AesCryptoView::new(lang, window, cx)),
            "cron_parser" => Self::Cron(CronParserView::new(lang, window, cx)),
            "sql_formatter" => Self::Sql(SqlFormatterView::new(lang, window, cx)),
            "xml_xsd_tester" => Self::Xsd(XsdTesterView::new(lang, window, cx)),
            "hash_calculator" => Self::Hash(HashCalculatorView::new(lang, window, cx)),
            "timestamp_converter" => Self::Timestamp(TimestampConverterView::new(lang, window, cx)),
            _ => Self::Empty,
        }
    }

    pub const fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }

    pub const fn uuid_mut(&mut self) -> Option<&mut UuidGeneratorView> {
        match self {
            Self::Uuid(view) => Some(view),
            _ => None,
        }
    }

    pub const fn toml_mut(&mut self) -> Option<&mut TomlFormatterView> {
        match self {
            Self::Toml(view) => Some(view),
            _ => None,
        }
    }

    pub const fn password_mut(&mut self) -> Option<&mut PasswordGeneratorView> {
        match self {
            Self::Password(view) => Some(view),
            _ => None,
        }
    }

    pub const fn nanoid_mut(&mut self) -> Option<&mut NanoidGeneratorView> {
        match self {
            Self::Nanoid(view) => Some(view),
            _ => None,
        }
    }

    pub const fn ulid_mut(&mut self) -> Option<&mut UlidGeneratorView> {
        match self {
            Self::Ulid(view) => Some(view),
            _ => None,
        }
    }

    pub const fn basic_auth_mut(&mut self) -> Option<&mut BasicAuthView> {
        match self {
            Self::BasicAuth(view) => Some(view),
            _ => None,
        }
    }

    pub const fn hmac_mut(&mut self) -> Option<&mut HmacView> {
        match self {
            Self::Hmac(view) => Some(view),
            _ => None,
        }
    }

    pub const fn html_codec_mut(&mut self) -> Option<&mut HtmlCodecView> {
        match self {
            Self::Html(view) => Some(view),
            _ => None,
        }
    }

    pub const fn number_base_mut(&mut self) -> Option<&mut NumberBaseView> {
        match self {
            Self::NumberBase(view) => Some(view),
            _ => None,
        }
    }

    pub const fn ipv4_mut(&mut self) -> Option<&mut Ipv4SubnetView> {
        match self {
            Self::Ipv4(view) => Some(view),
            _ => None,
        }
    }

    pub const fn list_compare_mut(&mut self) -> Option<&mut ListComparerView> {
        match self {
            Self::ListCompare(view) => Some(view),
            _ => None,
        }
    }

    pub const fn lorem_mut(&mut self) -> Option<&mut LoremIpsumView> {
        match self {
            Self::Lorem(view) => Some(view),
            _ => None,
        }
    }

    pub const fn json_csv_mut(&mut self) -> Option<&mut JsonCsvView> {
        match self {
            Self::JsonCsv(view) => Some(view),
            _ => None,
        }
    }

    pub const fn jwt_mut(&mut self) -> Option<&mut JwtParserView> {
        match self {
            Self::Jwt(view) => Some(view),
            _ => None,
        }
    }

    pub const fn yaml_mut(&mut self) -> Option<&mut YamlFormatterView> {
        match self {
            Self::Yaml(view) => Some(view),
            _ => None,
        }
    }

    pub const fn xml_mut(&mut self) -> Option<&mut XmlFormatterView> {
        match self {
            Self::Xml(view) => Some(view),
            _ => None,
        }
    }

    pub const fn aes_mut(&mut self) -> Option<&mut AesCryptoView> {
        match self {
            Self::Aes(view) => Some(view),
            _ => None,
        }
    }

    pub const fn cron_mut(&mut self) -> Option<&mut CronParserView> {
        match self {
            Self::Cron(view) => Some(view),
            _ => None,
        }
    }

    pub const fn sql_mut(&mut self) -> Option<&mut SqlFormatterView> {
        match self {
            Self::Sql(view) => Some(view),
            _ => None,
        }
    }

    pub const fn xsd_mut(&mut self) -> Option<&mut XsdTesterView> {
        match self {
            Self::Xsd(view) => Some(view),
            _ => None,
        }
    }

    pub const fn hash_mut(&mut self) -> Option<&mut HashCalculatorView> {
        match self {
            Self::Hash(view) => Some(view),
            _ => None,
        }
    }

    pub const fn timestamp_mut(&mut self) -> Option<&mut TimestampConverterView> {
        match self {
            Self::Timestamp(view) => Some(view),
            _ => None,
        }
    }

    pub fn render(&mut self, lang: Lang, window: &Window, cx: &Context<Self>) -> AnyElement {
        match self {
            Self::Uuid(view) => view.render(lang, cx),
            Self::Toml(view) => view.render(lang, window, cx),
            Self::Password(view) => view.render(lang, cx),
            Self::Nanoid(view) => view.render(lang, cx),
            Self::Ulid(view) => view.render(lang, cx),
            Self::BasicAuth(view) => view.render(lang, cx),
            Self::Hmac(view) => view.render(lang, window, cx),
            Self::Html(view) => view.render(lang, window, cx),
            Self::NumberBase(view) => view.render(lang, cx),
            Self::Ipv4(view) => view.render(lang, cx),
            Self::ListCompare(view) => view.render(lang, window, cx),
            Self::Lorem(view) => view.render(lang, cx),
            Self::JsonCsv(view) => view.render(lang, window, cx),
            Self::Jwt(view) => view.render(lang, window, cx),
            Self::Yaml(view) => view.render(lang, window, cx),
            Self::Xml(view) => view.render(lang, window, cx),
            Self::Aes(view) => view.render(lang, window, cx),
            Self::Cron(view) => view.render(lang, cx),
            Self::Sql(view) => view.render(lang, window, cx),
            Self::Xsd(view) => view.render(lang, window, cx),
            Self::Hash(view) => view.render(lang, window, cx),
            Self::Timestamp(view) => view.render(lang, window, cx),
            Self::Empty => div().into_any_element(),
        }
    }
}

impl Render for ToolView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.render(Lang::ZhCn, window, cx)
    }
}
