//! 工具执行层回归测试：每个工具至少一条真实输入 → 输出断言。

use serde_json::{Value, json};

use super::Preview;
use super::run;

type Values = std::collections::BTreeMap<&'static str, Value>;

fn values(pairs: &[(&'static str, Value)]) -> Values {
    pairs
        .iter()
        .map(|(key, value)| (*key, value.clone()))
        .collect()
}

fn run_tool(id: &str, input: &str, pairs: &[(&'static str, Value)]) -> super::Outcome {
    run::execute(id, input, &values(pairs), None).unwrap_or_else(|error| panic!("{id}: {error}"))
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "qraft-rune-test-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos())
    ));
    std::fs::create_dir_all(&path).expect("temp dir");
    path
}

#[test]
fn base64_encode_and_decode() {
    let encoded = run_tool("base64_codec", "hello", &[("direction", json!("encode"))]);
    assert_eq!(encoded.text, "aGVsbG8=");
    let decoded = run_tool(
        "base64_codec",
        &encoded.text,
        &[("direction", json!("decode"))],
    );
    assert_eq!(decoded.text, "hello");
}

#[test]
fn base64_pdf_decode_exposes_preview() {
    use base64::Engine as _;
    let pdf = include_bytes!("../../../desktop-nsh/assets/fixtures/sample.pdf");
    let encoded = base64::engine::general_purpose::STANDARD.encode(pdf);
    let out = run_tool(
        "base64_codec",
        &encoded,
        &[("direction", json!("decode")), ("mode", json!("pdf"))],
    );
    match &out.preview {
        Preview::File { bytes, name, .. } => {
            assert_eq!(name, "decoded.pdf");
            assert_eq!(bytes.as_slice(), pdf.as_slice());
        }
        other => panic!("expected decoded PDF file preview, got {other:?}"),
    }
    assert!(
        crate::tools::documents::render_pdf_preview(pdf).is_some(),
        "valid PDF should render a preview bitmap"
    );
    assert!(crate::tools::documents::render_pdf_preview(b"not a pdf").is_none());
}

#[test]
fn gzip_roundtrip() {
    let compressed = run_tool(
        "gzip_codec",
        "hello gzip",
        &[("direction", json!("compress"))],
    );
    assert_ne!(compressed.text, "");
    let plain = run_tool(
        "gzip_codec",
        &compressed.text,
        &[("direction", json!("decompress"))],
    );
    assert_eq!(plain.text, "hello gzip");
}

#[test]
fn html_codec_roundtrip() {
    let encoded = run_tool(
        "html_codec",
        "<a>\"x\"</a>",
        &[("direction", json!("encode")), ("mode", json!("minimal"))],
    );
    assert_eq!(encoded.text, "&lt;a&gt;&quot;x&quot;&lt;/a&gt;");
    let decoded = run_tool(
        "html_codec",
        &encoded.text,
        &[("direction", json!("decode"))],
    );
    assert_eq!(decoded.text, "<a>\"x\"</a>");
}

#[test]
fn basic_auth_roundtrip() {
    let encoded = run_tool(
        "basic_auth_generator",
        "user:pass",
        &[("direction", json!("encode"))],
    );
    assert_eq!(encoded.text, "Basic dXNlcjpwYXNz");
    let decoded = run_tool(
        "basic_auth_generator",
        &encoded.text,
        &[("direction", json!("decode"))],
    );
    assert_eq!(decoded.text, "user\npass");
}

#[test]
fn jwt_decodes_header_and_payload() {
    use base64::Engine as _;
    let header = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b"{\"alg\":\"HS256\"}");
    let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b"{\"sub\":\"42\"}");
    let token = format!("{header}.{payload}.sig");
    let out = run_tool("jwt_parser", &token, &[]);
    assert!(out.text.contains("\"sub\""));
}

#[test]
fn regex_match_and_replace() {
    let matched = run_tool(
        "regex_tester",
        "a1 b22 c333",
        &[("mode", json!("match")), ("pattern", json!("[a-z]\\d+"))],
    );
    assert!(matched.text.contains("3 matches"));
    assert!(matched.text.contains("1:1"), "match table needs line:col");
    assert!(
        matched.text.contains("0..2"),
        "match table needs byte range: {}",
        matched.text
    );
    let replaced = run_tool(
        "regex_tester",
        "a1 b22",
        &[
            ("mode", json!("replace")),
            ("pattern", json!("[a-z]")),
            ("replacement", json!("X")),
        ],
    );
    assert_eq!(replaced.text, "X1 X22");
}

#[test]
fn regex_match_table_shows_groups_and_codegen() {
    let out = run_tool(
        "regex_tester",
        "key=value other=two",
        &[
            ("mode", json!("match")),
            ("pattern", json!("(?P<name>\\w+)=(?P<value>\\w+)")),
            ("codegen", json!("rust")),
        ],
    );
    assert!(out.text.contains("name=key"));
    assert!(out.text.contains("value=value"));
    assert!(out.text.contains("RegexBuilder::new"));
    assert!(out.text.contains("captures_iter"));
    assert!(out.text.contains("2 matches"));
}

/// 正则工作台三种新模式：解释树、按行用例单测、可过滤快速参考。
#[test]
fn regex_explain_tests_and_reference_modes() {
    let explain = run_tool(
        "regex_tester",
        "",
        &[
            ("mode", json!("explain")),
            ("pattern", json!("(?P<year>\\d{4})")),
        ],
    );
    assert!(
        explain.text.contains("Named capturing group"),
        "{}",
        explain.text
    );
    assert!(explain.text.contains("digit"), "{}", explain.text);

    let tests = run_tool(
        "regex_tester",
        "2024\n!abc\n2024 => 2024",
        &[("mode", json!("tests")), ("pattern", json!("\\d{4}"))],
    );
    assert!(tests.text.contains("3 passed / 0 failed"), "{}", tests.text);
    assert!(tests.text.contains("[PASS] 2024"), "{}", tests.text);

    let reference = run_tool(
        "regex_tester",
        "数字",
        &[("mode", json!("reference")), ("pattern", json!(""))],
    );
    assert!(reference.text.contains("\\d"), "{}", reference.text);
    assert!(reference.text.contains("数字"), "{}", reference.text);

    let debug = run_tool(
        "regex_tester",
        "aa b",
        &[("mode", json!("debug")), ("pattern", json!("a+"))],
    );
    assert!(debug.text.contains("Pattern: /a+/"), "{}", debug.text);
    assert!(debug.text.contains("match"), "{}", debug.text);
    assert!(
        debug
            .status
            .as_deref()
            .is_some_and(|s| s.ends_with("steps"))
    );
}

#[test]
fn json_formatter_and_minifier() {
    let formatted = run_tool(
        "json_formatter",
        "{\"b\":2,\"a\":1}",
        &[("indent", json!("2")), ("sort", json!("alpha_asc"))],
    );
    assert!(formatted.text.contains("\n  \"a\": 1"));
    let minified = run_tool(
        "json_formatter",
        &formatted.text,
        &[("minify", json!(true))],
    );
    assert_eq!(minified.text, "{\"a\":1,\"b\":2}");

    let yaml = run_tool(
        "json_formatter",
        r#"{"a":1,"items":[1,2]}"#,
        &[("target", json!("yaml"))],
    );
    assert!(yaml.text.contains("a: 1"), "{}", yaml.text);
    assert!(yaml.text.contains("- 1"), "{}", yaml.text);

    let csv = run_tool(
        "json_formatter",
        r#"[{"name":"A","score":1}]"#,
        &[("target", json!("csv"))],
    );
    assert!(csv.text.contains("name,score"), "{}", csv.text);
    assert!(csv.text.contains("A,1"), "{}", csv.text);
}

#[test]
fn json_formatter_sorts_keys_by_all_modes() {
    let natural = run_tool(
        "json_formatter",
        r#"{"item10":1,"item2":2,"Item1":3}"#,
        &[("sort", json!("natural_asc"))],
    );
    assert!(
        natural.text.find("Item1").unwrap_or(1) < natural.text.find("item2").unwrap_or(0),
        "{}",
        natural.text
    );
    assert!(
        natural.text.find("item2").unwrap_or(1) < natural.text.find("item10").unwrap_or(0),
        "{}",
        natural.text
    );

    let length = run_tool(
        "json_formatter",
        r#"{"aaaa":1,"b":2,"cc":3}"#,
        &[("sort", json!("length_asc"))],
    );
    assert!(
        length.text.find("\"b\"").unwrap_or(1) < length.text.find("\"cc\"").unwrap_or(0),
        "{}",
        length.text
    );

    let reverse = run_tool(
        "json_formatter",
        r#"{"a":1,"b":2}"#,
        &[("sort", json!("reverse"))],
    );
    assert!(
        reverse.text.find("\"b\"").unwrap_or(1) < reverse.text.find("\"a\"").unwrap_or(0),
        "{}",
        reverse.text
    );
    assert!(
        reverse
            .status
            .as_deref()
            .unwrap_or_default()
            .contains("sort")
    );
}

#[test]
fn json_formatter_parses_non_json_formats() {
    let xml = run_tool("json_formatter", "<root><name>qraft</name></root>", &[]);
    assert!(xml.text.contains("\"root\""), "{}", xml.text);
    assert!(xml.status.as_deref().unwrap_or_default().contains("XML"));

    let json5 = run_tool(
        "json_formatter",
        "{name: 'qraft', // comment\n port: 1420}",
        &[],
    );
    assert!(json5.text.contains("\"name\""), "{}", json5.text);
    assert!(
        json5
            .status
            .as_deref()
            .unwrap_or_default()
            .contains("JSON5")
    );

    let params = run_tool("json_formatter", "a=1&b=two", &[]);
    assert!(params.text.contains("\"b\": \"two\""), "{}", params.text);

    let escaped = run_tool("json_formatter", "\"{\\\"a\\\":1}\"", &[]);
    assert!(
        escaped
            .status
            .as_deref()
            .unwrap_or_default()
            .contains("escaped"),
        "{:?}",
        escaped.status
    );
}

#[test]
fn json_formatter_queries_with_jmespath() {
    let input = r#"{"store":{"book":[{"price":10},{"price":20}]}}"#;
    let out = run_tool(
        "json_formatter",
        input,
        &[
            ("engine", json!("jmespath")),
            ("jsonpath", json!("store.book[?price > `15`].price")),
        ],
    );
    assert!(out.text.contains("20"), "{}", out.text);
    assert!(
        out.status
            .as_deref()
            .unwrap_or_default()
            .starts_with("JMESPath"),
        "{:?}",
        out.status
    );

    let invalid = run::execute(
        "json_formatter",
        input,
        &values(&[
            ("engine", json!("jmespath")),
            ("jsonpath", json!("store..[")),
        ]),
        None,
    );
    assert!(invalid.is_err(), "invalid JMESPath must report an error");
}

#[test]
fn timestamp_rows_follow_the_interface_language() {
    let run_in = |lang| {
        run::execute_controlled(
            "timestamp_converter",
            "1700000000",
            &values(&[("unit", json!("s")), ("timezone", json!("Asia/Shanghai"))]),
            None,
            lang,
            &run::RunControl::detached(),
        )
        .expect("timestamp conversion")
    };
    let zh = run_in(crate::i18n::Lang::ZhCn);
    assert!(zh.text.contains("Unix 秒: 1700000000"), "{}", zh.text);
    assert!(zh.text.contains("Unix 毫秒: 1700000000000"));
    assert!(zh.text.contains("星期: 星期三"), "{}", zh.text);
    assert!(zh.text.contains("相对时间: "), "{}", zh.text);
    assert!(zh.text.contains('前'), "{}", zh.text);
    assert!(!zh.text.contains("Unix (seconds)"));

    let en = run_in(crate::i18n::Lang::EnUs);
    assert!(
        en.text.contains("Unix (seconds): 1700000000"),
        "{}",
        en.text
    );
    assert!(en.text.contains("Weekday: Wednesday"), "{}", en.text);
    assert!(en.text.contains(" ago"), "{}", en.text);

    let to_ts = run_tool(
        "timestamp_converter",
        "2023-11-15 06:13:20",
        &[("direction", json!("to_ts"))],
    );
    assert!(to_ts.text.contains("Unix 秒:"), "{}", to_ts.text);
}

#[test]
fn json_quick_actions_write_state() {
    use crate::app::QraftApp;

    let dir = temp_dir("json-actions");
    crate::prefs::set_test_data_dir(dir.clone());
    let mut app = QraftApp::default();
    app.open_tool("json_formatter");

    {
        let state = app.tools.get_mut("json_formatter").expect("json tool");
        state.input = rune::TextEdit::new("a\"b");
        state.docs[0].text = "a\"b".to_string();
    }
    super::json_escape_current(&mut app);
    let state = app.tools.get("json_formatter").expect("json tool");
    assert_eq!(state.output_text, "\"a\\\"b\"");
    assert_eq!(state.docs[0].output, "\"a\\\"b\"");

    {
        let state = app.tools.get_mut("json_formatter").expect("json tool");
        state.input = rune::TextEdit::new("\"a\\\"b\"");
    }
    super::json_unescape_current(&mut app);
    assert_eq!(
        app.tools
            .get("json_formatter")
            .expect("json tool")
            .output_text,
        "a\"b"
    );

    {
        let state = app.tools.get_mut("json_formatter").expect("json tool");
        state.input = rune::TextEdit::new(r#""\q""#);
    }
    super::json_unescape_current(&mut app);
    let state = app.tools.get("json_formatter").expect("json tool");
    assert!(state.error.is_some());
    assert_eq!(state.output_text, "");

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn json_quick_actions_escape_unescape_expand_and_timestamps() {
    assert_eq!(run::json_escape("a\"b"), "\"a\\\"b\"");
    assert_eq!(run::json_unescape("\"a\\\"b\"").expect("unescape"), "a\"b");
    assert!(run::json_unescape(r#""\q""#).is_err());

    let (expanded, count) = run::json_expand_nested(r#"{"payload":"{\"a\":1}"}"#).expect("expand");
    assert_eq!(count, 1);
    assert!(expanded.contains("\"a\": 1"), "{expanded}");
    assert_eq!(
        run::json_expand_nested(r#"{"a":1}"#)
            .expect("nothing to expand")
            .1,
        0
    );

    let (dates, count) = run::json_convert_timestamps(r#"{"ts":1700000000}"#, true).expect("dates");
    assert_eq!(count, 1);
    assert!(!dates.contains("1700000000"), "{dates}");
    assert_eq!(
        run::json_convert_timestamps(r#"{"a":1}"#, true)
            .expect("no timestamps")
            .1,
        0
    );
}

#[test]
fn json_repair_action_writes_back_and_reports() {
    use crate::i18n::Lang;

    // 待修复 JSON：写回合法文本，报告处数。
    let (write_back, report) = super::repair_json_text(Lang::ZhCn, r#"{"a":1,}"#);
    let text = write_back.expect("invalid JSON should be repaired");
    assert!(
        serde_json::from_str::<serde_json::Value>(&text).is_ok(),
        "{text}"
    );
    assert_eq!(report.as_deref(), Some("已修复 1 处并写回输入"));

    // 合法 JSON：无需修复，也不产生报告。
    let (write_back, report) = super::repair_json_text(Lang::ZhCn, r#"{"a":1}"#);
    assert_eq!(write_back, None);
    assert_eq!(report, None);

    // 非 JSON 格式：如实报告，不修复。
    let (write_back, report) =
        super::repair_json_text(Lang::ZhCn, r#"<?xml version="1.0"?><a>1</a>"#);
    assert_eq!(write_back, None);
    assert_eq!(
        report.as_deref(),
        Some("当前输入已识别为其他格式，无需修复 JSON")
    );

    // 修不动（未闭合字符串）：输入不变，报告失败。
    let (write_back, report) = super::repair_json_text(Lang::ZhCn, "{\"a\": \"oops");
    assert_eq!(write_back, None);
    assert_eq!(
        report.as_deref(),
        Some("未能修复：错误原因不明确，请参照错误位置手动处理")
    );

    // 英文报告与 Tauri 文案同义。
    let (_, report) = super::repair_json_text(Lang::EnUs, r#"{"a":1,}"#);
    assert_eq!(
        report.as_deref(),
        Some("Repaired 1 issue(s), written back to input")
    );
}

#[test]
fn json_formatter_generates_entity_types() {
    let input = r#"{"name":"qraft","owner":{"id":1,"admin":true},"tags":["a"]}"#;
    let typescript = run_tool("json_formatter", input, &[("entity", json!("typescript"))]);
    assert!(typescript.text.contains("export interface Root {"));
    assert!(typescript.text.contains("export interface Owner {"));
    assert!(typescript.text.contains("name: string"));

    let rust = run_tool("json_formatter", input, &[("entity", json!("rust"))]);
    assert!(rust.text.contains("pub struct Root {"));
    assert!(rust.text.contains("pub struct Owner {"));
    assert_eq!(rust.status.as_deref(), Some("generated rust"));
}

#[test]
fn jsonpath_query_returns_matching_values() {
    let out = run_tool(
        "json_formatter",
        r#"{"items":[{"name":"alpha"},{"name":"beta"}]}"#,
        &[("jsonpath", json!("$.items[*].name"))],
    );
    assert!(out.text.contains("\"alpha\""));
    assert!(out.text.contains("\"beta\""));
    assert_eq!(out.status.as_deref(), Some("JSONPath 2 results"));
    let invalid = run::execute(
        "json_formatter",
        "{\"a\":1}",
        &values(&[("jsonpath", json!("$.["))]),
        None,
    );
    assert!(invalid.is_err(), "invalid JSONPath must report an error");
}

#[test]
fn json_to_csv_and_back() {
    let csv = run_tool(
        "json_csv_converter",
        "[{\"a\":1,\"b\":\"x\"}]",
        &[
            ("direction", json!("json_to_csv")),
            ("delimiter", json!(",")),
        ],
    );
    assert!(csv.text.contains("a,b"));
    let json = run_tool(
        "json_csv_converter",
        &csv.text,
        &[
            ("direction", json!("csv_to_json")),
            ("delimiter", json!(",")),
        ],
    );
    assert!(json.text.contains("\"a\""));
}

#[test]
fn sql_formatter_uppercases_keywords() {
    let out = run_tool(
        "sql_formatter",
        "select a from t where x = 1",
        &[("dialect", json!("sql")), ("case", json!("upper"))],
    );
    assert!(out.text.contains("SELECT"));
    let lower = run_tool(
        "sql_formatter",
        "SELECT a FROM t",
        &[("dialect", json!("sql")), ("case", json!("lower"))],
    );
    assert!(lower.text.contains("select"));
    let minified = run_tool(
        "sql_formatter",
        "SELECT a\nFROM t",
        &[("dialect", json!("sql")), ("minify", json!(true))],
    );
    assert!(!minified.text.contains('\n'));
}

#[test]
fn xml_and_yaml_formatters() {
    let xml = run_tool(
        "xml_formatter",
        "<a><b>1</b></a>",
        &[("indent", json!("2"))],
    );
    assert!(xml.text.contains('\n'));
    let minified = run_tool(
        "xml_formatter",
        "<a>\n  <b>1</b>\n</a>",
        &[("minify", json!(true))],
    );
    assert_eq!(minified.text, "<a><b>1</b></a>");
    let yaml = run_tool(
        "yaml_formatter",
        "a: 1\nb:\n  c: 2",
        &[("indent", json!("2"))],
    );
    assert!(yaml.text.contains("a: 1"));
}

#[test]
fn toml_formatter_runs_backend() {
    let out = run_tool("toml_formatter", "a=1\n", &[]);
    assert!(out.text.contains("a = 1"));
}

#[test]
fn hash_lists_all_algorithms() {
    let out = run_tool("hash_calculator", "abc", &[("encoding", json!("hex"))]);
    let lines: Vec<&str> = out.text.lines().collect();
    assert_eq!(lines.len(), 5);
    assert!(lines[2].starts_with("SHA256  "));
    assert_eq!(lines[2].split_whitespace().nth(1).unwrap().len(), 64);
}

#[test]
fn generators_produce_expected_shapes() {
    let password = run_tool(
        "password_generator",
        "",
        &[
            ("length", json!(16)),
            ("count", json!(1)),
            ("uppercase", json!(true)),
            ("digits", json!(true)),
            ("symbols", json!(false)),
        ],
    );
    assert_eq!(password.text.chars().count(), 16);

    let uuid = run_tool(
        "uuid_generator",
        "",
        &[("version", json!("v4")), ("count", json!(2))],
    );
    assert_eq!(uuid.text.lines().count(), 2);
    assert_eq!(uuid.text.lines().next().unwrap().len(), 36);

    let ulid_value = run_tool("ulid_generator", "", &[("count", json!(1))]);
    assert_eq!(ulid_value.text.chars().count(), 26);

    let nanoid_value = run_tool(
        "nanoid_generator",
        "",
        &[("size", json!(21)), ("count", json!(1))],
    );
    assert_eq!(nanoid_value.text.chars().count(), 21);

    let lorem = run_tool(
        "lorem_ipsum",
        "",
        &[("kind", json!("words")), ("count", json!(5))],
    );
    assert!(lorem.text.split_whitespace().count() >= 5);
}

#[test]
fn hmac_matches_known_vector() {
    let out = run_tool(
        "hmac_generator",
        "",
        &[
            ("algorithm", json!("sha256")),
            ("encoding", json!("hex")),
            ("secret", json!("key")),
        ],
    );
    assert_eq!(
        out.text,
        "5d5d139563c95b5967b9bd9a8c9b233a9dedb45072794cd232dc1b74832607d0"
    );
    let sha224 = run_tool(
        "hmac_generator",
        "message",
        &[
            ("algorithm", json!("sha224")),
            ("encoding", json!("hex")),
            ("secret", json!("key")),
        ],
    );
    assert_eq!(sha224.text.len(), 56);
    let sha384 = run_tool(
        "hmac_generator",
        "message",
        &[
            ("algorithm", json!("sha384")),
            ("encoding", json!("base64url")),
            ("secret", json!("key")),
        ],
    );
    assert_eq!(sha384.text.len(), 64);
    assert!(!sha384.text.contains(['+', '/', '=']));
}

#[test]
fn otp_returns_six_digits() {
    let out = run_tool(
        "otp_generator",
        "JBSWY3DPEHPK3PXP",
        &[
            ("mode", json!("hotp")),
            ("counter", json!(0)),
            ("digits", json!(6)),
        ],
    );
    assert_eq!(out.text.len(), 6);
    assert!(out.text.chars().all(|character| character.is_ascii_digit()));

    let verified = run_tool(
        "otp_generator",
        "JBSWY3DPEHPK3PXP",
        &[
            ("mode", json!("hotp")),
            ("counter", json!(0)),
            ("digits", json!(6)),
            ("verify", json!(true)),
            ("code", json!(out.text)),
        ],
    );
    assert_eq!(verified.status.as_deref(), Some("verified"));
    let mismatch = run_tool(
        "otp_generator",
        "JBSWY3DPEHPK3PXP",
        &[
            ("mode", json!("hotp")),
            ("counter", json!(0)),
            ("digits", json!(6)),
            ("verify", json!(true)),
            ("code", json!("000000")),
        ],
    );
    assert_eq!(mismatch.status.as_deref(), Some("mismatch"));
}

#[test]
fn password_and_nanoid_honour_options() {
    let password = run_tool(
        "password_generator",
        "",
        &[
            ("length", json!(64)),
            ("count", json!(1)),
            ("lowercase", json!(true)),
            ("uppercase", json!(false)),
            ("digits", json!(false)),
            ("symbols", json!(false)),
            ("exclude_ambiguous", json!(true)),
        ],
    );
    assert_eq!(password.text.len(), 64);
    assert!(password.text.chars().all(|ch| ch.is_ascii_lowercase()));
    assert!(!password.text.contains(['l', 'o']));

    let nanoid = run_tool(
        "nanoid_generator",
        "",
        &[
            ("size", json!(12)),
            ("count", json!(3)),
            ("alphabet", json!("ab")),
        ],
    );
    assert_eq!(nanoid.text.lines().count(), 3);
    assert!(
        nanoid
            .text
            .chars()
            .all(|ch| ch == 'a' || ch == 'b' || ch == '\n')
    );
}

#[test]
fn aes_roundtrip() {
    let encrypted = run_tool(
        "aes_crypto",
        "secret text",
        &[
            ("direction", json!("encrypt")),
            ("key_mode", json!("password")),
            ("key", json!("correct horse")),
        ],
    );
    let decrypted = run_tool(
        "aes_crypto",
        &encrypted.text,
        &[
            ("direction", json!("decrypt")),
            ("key_mode", json!("password")),
            ("key", json!("correct horse")),
        ],
    );
    assert_eq!(decrypted.text, "secret text");
}

#[test]
fn cron_previews_runs() {
    let out = run_tool("cron_parser", "*/5 * * * *", &[("count", json!(3))]);
    assert!(out.text.lines().count() >= 5);
}

/// Cron 输出首行附近必须带当前界面语言的语义描述，而不是只给表达式与时间。
#[test]
fn cron_describes_common_expressions_in_both_languages() {
    let zh = run::execute_controlled(
        "cron_parser",
        "0 9 * * 1-5",
        &values(&[]),
        None,
        crate::i18n::Lang::ZhCn,
        &run::RunControl::detached(),
    )
    .expect("zh cron");
    assert!(zh.text.contains("工作日 09:00"), "{}", zh.text);

    let en = run::execute_controlled(
        "cron_parser",
        "*/5 * * * *",
        &values(&[]),
        None,
        crate::i18n::Lang::EnUs,
        &run::RunControl::detached(),
    )
    .expect("en cron");
    assert!(en.text.contains("Every 5 minutes"), "{}", en.text);
}

#[test]
fn ipv4_subnet_and_ip_parser() {
    let subnet = run_tool(
        "ipv4_subnet_calculator",
        "192.168.1.10",
        &[("prefix", json!(24)), ("show_hosts", json!(false))],
    );
    assert!(subnet.text.contains("192.168.1.0"));
    assert!(subnet.text.contains("254"));
    assert!(
        subnet
            .text
            .contains("Binary mask:  11111111.11111111.11111111.00000000"),
        "{}",
        subnet.text
    );
    assert!(subnet.text.contains("Class:        C"), "{}", subnet.text);
    assert!(
        subnet.text.contains("Scope:        private"),
        "{}",
        subnet.text
    );
    let multicast = run_tool(
        "ipv4_subnet_calculator",
        "224.0.0.1",
        &[("prefix", json!(24)), ("show_hosts", json!(false))],
    );
    assert!(
        multicast.text.contains("Class:        D (multicast)"),
        "{}",
        multicast.text
    );
    assert!(
        multicast.text.contains("Scope:        multicast"),
        "{}",
        multicast.text
    );
    let ip = run_tool("ip_parser", "192.168.1.1", &[]);
    assert!(ip.text.contains("Private: true"));
    assert!(!ip.text.contains("归属地"), "{}", ip.text);

    let cidr = run_tool("ip_parser", "192.168.1.130/26", &[]);
    assert!(
        cidr.text.contains("CIDR: 192.168.1.128/26"),
        "{}",
        cidr.text
    );
    assert!(cidr.text.contains("Netmask: 255.255.255.192"));
    assert!(cidr.text.contains("Broadcast: 192.168.1.191"));
    assert!(
        cidr.text
            .contains("Host range: 192.168.1.129 - 192.168.1.190")
    );
    assert!(cidr.text.contains("Usable hosts: 62"));
    assert!(cidr.text.contains("130.1.168.192.in-addr.arpa"));

    let v6 = run_tool("ip_parser", "2001:db8::/48", &[]);
    assert!(v6.text.contains("Network: 2001:db8::/48") || v6.text.contains("Network: 2001:db8::"));
    assert!(
        v6.text
            .contains("Last address: 2001:db8:0:ffff:ffff:ffff:ffff:ffff"),
        "{}",
        v6.text
    );
    assert!(
        v6.text
            .contains("Total addresses: 1208925819614629174706176"),
        "{}",
        v6.text
    );
    assert!(v6.text.contains(".ip6.arpa"), "{}", v6.text);
    assert!(
        v6.text
            .contains("Full: 2001:0db8:0000:0000:0000:0000:0000:0000"),
        "{}",
        v6.text
    );

    assert!(run::execute("ip_parser", "192.168.1.1/33", &values(&[]), None).is_err());
}

/// 联网用例默认忽略；发布前手动跑一次确认 ip-api.com 白名单链路可用。
#[test]
#[ignore = "network: ip-api.com"]
fn ip_parser_online_geolocation_returns_country() {
    let out = run_tool("ip_parser", "8.8.8.8", &[("geo", json!(true))]);
    assert!(out.text.contains("国家/地区"), "{}", out.text);
    assert!(
        out.text.contains("United States") || out.text.contains("美国"),
        "{}",
        out.text
    );
}

#[test]
fn timestamps_convert_both_ways() {
    let date = run_tool(
        "timestamp_converter",
        "0",
        &[("direction", json!("to_date")), ("unit", json!("s"))],
    );
    assert!(date.text.contains("1970"));
    let stamp = run_tool(
        "timestamp_converter",
        "1970-01-01 00:00:00",
        &[("direction", json!("to_ts")), ("timezone", json!("UTC"))],
    );
    assert!(stamp.text.contains("Unix 秒: 0"));
    // 自动识别（与 Tauri/核心工具同口径）：量级、ISO 8601 与 now，无需显式单位/方向。
    let auto = run_tool("timestamp_converter", "1700000000", &[]);
    assert!(auto.text.contains("2023-11-14"), "{}", auto.text);
    let iso = run_tool("timestamp_converter", "2023-11-14T22:13:20Z", &[]);
    assert!(iso.text.contains("Unix 秒: 1700000000"), "{}", iso.text);
    let now = run_tool("timestamp_converter", "now", &[]);
    assert!(now.text.contains("Unix 秒:"), "{}", now.text);
}

#[test]
fn number_base_converts() {
    let out = run_tool(
        "number_base_converter",
        "255",
        &[
            ("from", json!(10)),
            ("to", json!("16")),
            ("uppercase", json!(true)),
        ],
    );
    assert_eq!(out.text, "FF");
    let all = run_tool(
        "number_base_converter",
        "255",
        &[("from", json!(10)), ("to", json!("all"))],
    );
    assert!(all.text.contains("2: 11111111"));
    assert!(all.text.contains("16: FF"));
    assert!(all.text.contains("36: 73"));
    let overflow = run_tool(
        "number_base_converter",
        "300",
        &[
            ("from", json!(10)),
            ("to", json!("16")),
            ("width", json!(8)),
        ],
    );
    assert_eq!(overflow.status.as_deref(), Some("value exceeds 8 bit"));
}

#[test]
fn json_array_table_renders_markdown() {
    let out = run_tool("json_array_table", "[{\"a\":1,\"b\":2}]", &[]);
    assert!(out.text.contains("| a | b |"));
    assert!(out.text.contains("| 1 | 2 |"));
}

#[test]
fn list_compare_and_duplicates() {
    let compared = run_tool(
        "list_comparer",
        "a\nb\n---\nb\nc",
        &[("mode", json!("intersection")), ("trim", json!(true))],
    );
    assert!(compared.text.contains('b'));
    let duplicates = run_tool("duplicate_detector", "x\ny\nx\n", &[("trim", json!(true))]);
    assert!(duplicates.text.contains('x'));
}

#[test]
fn duplicate_detector_dedupes_with_strategies_and_substrings() {
    let keep_first = run_tool("duplicate_detector", "x\ny\nx\n", &[("trim", json!(true))]);
    assert_eq!(keep_first.text, "x\ny");
    let keep_last = run_tool(
        "duplicate_detector",
        "a\nx\nb\nx\n",
        &[("strategy", json!("keep_last"))],
    );
    assert_eq!(keep_last.text, "a\nb\nx");
    let remove_all = run_tool(
        "duplicate_detector",
        "a\nx\nb\nx\n",
        &[("strategy", json!("remove_all"))],
    );
    assert_eq!(remove_all.text, "a\nb");
    // 子串模式：按第 0..1 个字符分组（字符而非字节，代理对安全）。
    let substring = run_tool(
        "duplicate_detector",
        "1one\n2two\n1three\n",
        &[
            ("mode", json!("substring")),
            ("offset", json!(0)),
            ("length", json!(1)),
        ],
    );
    assert_eq!(substring.text, "1one\n2two");
    let case = run_tool(
        "duplicate_detector",
        "Alpha\nALPHA\nbeta\n",
        &[("ignore_case", json!(true))],
    );
    assert_eq!(case.text, "Alpha\nbeta");
}

#[test]
fn duplicate_table_reports_rows_stats_and_dedupe() {
    let all = run::build_duplicates(
        "x\ny\nx\n",
        &values(&[("trim", json!(true)), ("stat_unique", json!(true))]),
    );
    assert_eq!(all.total, 3);
    assert_eq!(all.unique, 1);
    assert_eq!(all.duplicated, 2);
    assert_eq!(
        all.rows,
        vec![
            super::DuplicateRow {
                value: "x".to_string(),
                count: 2
            },
            super::DuplicateRow {
                value: "y".to_string(),
                count: 1
            },
        ]
    );
    assert_eq!(all.deduped, "x\ny");
    assert_eq!(all.table_text(), "x\t2\ny\t1");

    let only_dupes = run::build_duplicates(
        "x\ny\nx\n",
        &values(&[("trim", json!(true)), ("stat_unique", json!(false))]),
    );
    assert_eq!(only_dupes.rows.len(), 1);
    assert_eq!(only_dupes.rows[0].value, "x");
    assert!(!only_dupes.include_unique);

    let substring = run::build_duplicates(
        "1one\n2two\n1three\n",
        &values(&[
            ("mode", json!("substring")),
            ("offset", json!(0)),
            ("length", json!(1)),
        ]),
    );
    assert_eq!(substring.total, 3);
    assert_eq!(substring.unique, 1);
    assert_eq!(substring.duplicated, 2);
    assert_eq!(substring.rows[0].value, "1one");
    assert_eq!(substring.rows[0].count, 2);
}

#[test]
fn folder_analyzer_reports_structured_scan_and_search() {
    let dir = temp_dir("folder-report");
    std::fs::write(dir.join("a.txt"), "hello world\nsecond line\n").expect("write");
    std::fs::write(dir.join("b.rs"), "fn main() {}\n").expect("write");
    let (outcome, report) = run::execute_with_report(
        "folder_analyzer",
        "",
        &values(&[("mode", json!("all")), ("depth", json!(4))]),
        Some(&dir),
        crate::i18n::Lang::ZhCn,
        &run::RunControl::detached(),
    );
    outcome.expect("scan");
    let report = report.expect("scan report");
    assert_eq!(report.mode, "scan");
    assert_eq!(report.total_files, 2);
    assert_eq!(report.text_metrics.files_analyzed, 2);
    assert!(report.text_metrics.lines >= 3);
    assert!(report.by_extension.iter().any(|item| item.ext == "txt"));
    assert!(report.by_extension.iter().any(|item| item.ext == "rs"));
    assert_eq!(report.largest_files.len(), 2);

    let (outcome, report) = run::execute_with_report(
        "folder_analyzer",
        "",
        &values(&[
            ("mode", json!("search")),
            ("pattern", json!("hello")),
            ("depth", json!(4)),
        ]),
        Some(&dir),
        crate::i18n::Lang::ZhCn,
        &run::RunControl::detached(),
    );
    outcome.expect("search");
    let search = report
        .and_then(|report| report.search)
        .expect("search report");
    assert_eq!(search.total_matches, 1);
    assert_eq!(search.files_with_matches, 1);
    assert_eq!(search.results.len(), 1);
    assert_eq!(search.results[0].path, "a.txt");
    assert_eq!(search.results[0].matches[0].line, 1);
    assert_eq!(search.results[0].matches[0].column, 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn text_compare_reports_changes() {
    let out = run_tool("text_compare", "a\nb\n---\na\nc", &[]);
    assert!(out.text.contains("+c"));
    assert!(out.text.contains("-b"));
}

#[test]
fn text_compare_computes_similarity() {
    let values = std::collections::BTreeMap::new();
    let compare =
        super::run::build_compare("l1\nl2\nl3\nabcXYZdef\n---\nl1\nl2\nl3\nabc123def", &values)
            .expect("compare");
    assert!(
        (compare.similarity - 0.75).abs() < 0.01,
        "{}",
        compare.similarity
    );
    let identical = super::run::build_compare("same\n---\nsame", &values).expect("compare");
    assert!((identical.similarity - 1.0).abs() < 0.001);
}

#[test]
fn xsd_validates() {
    let schema = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"><xs:element name="a" type="xs:string"/></xs:schema>"#;
    let xml = "<a>hello</a>";
    let input = format!("{xml}\n---\n{schema}");
    let out = run_tool("xml_xsd_tester", &input, &[]);
    assert!(out.text.contains("Valid"));
}

#[test]
fn qr_returns_png() {
    let out = run_tool("qrcode_tool", "https://qraft.dev", &[("ec", json!("M"))]);
    match out.preview {
        Preview::File { bytes, name, .. } => {
            assert_eq!(&bytes[..4], b"\x89PNG");
            assert_eq!(name, "qrcode.png");
        }
        other => panic!("expected PNG preview, got {other:?}"),
    }
}

fn sample_png() -> Vec<u8> {
    let mut image = image::RgbaImage::new(4, 4);
    for pixel in image.pixels_mut() {
        *pixel = image::Rgba([255, 0, 0, 255]);
    }
    let mut cursor = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut cursor, image::ImageFormat::Png)
        .expect("encode png");
    cursor.into_inner()
}

#[test]
fn image_tools_use_file_channel() {
    let dir = temp_dir("image");
    let path = dir.join("sample.png");
    let png = sample_png();
    std::fs::write(&path, &png).expect("write png");

    let metadata = run::execute("image_metadata", "", &values(&[]), Some(&path)).expect("metadata");
    assert!(metadata.text.contains("4 × 4") || metadata.text.contains("4 x 4"));
    match &metadata.preview {
        Preview::File { bytes, name, .. } => {
            assert!(name.ends_with("sample.png"));
            assert_eq!(*bytes, png);
        }
        other => panic!("expected source image preview, got {other:?}"),
    }

    let converted = run::execute(
        "image_converter",
        "",
        &values(&[("format", json!("jpeg")), ("quality", json!(85))]),
        Some(&path),
    )
    .expect("convert");
    match converted.preview {
        Preview::File { bytes, .. } => assert_eq!(&bytes[..2], b"\xff\xd8"),
        other => panic!("expected jpeg, got {other:?}"),
    }

    let compressed = run::execute(
        "png_compressor",
        "",
        &values(&[("level", json!(2))]),
        Some(&path),
    )
    .expect("compress");
    match compressed.preview {
        Preview::File { bytes, .. } => assert_eq!(&bytes[..4], b"\x89PNG"),
        other => panic!("expected png, got {other:?}"),
    }

    let simulated = run::execute(
        "color_blindness_simulator",
        "",
        &values(&[("type", json!("deuteranopia"))]),
        Some(&path),
    )
    .expect("simulate");
    match simulated.preview {
        Preview::File { bytes, .. } => assert_eq!(&bytes[..4], b"\x89PNG"),
        other => panic!("expected png, got {other:?}"),
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn folder_analyzer_scans() {
    let dir = temp_dir("folder");
    std::fs::write(dir.join("a.txt"), "hello").expect("write");
    std::fs::write(dir.join("b.rs"), "fn main() {}").expect("write");
    std::fs::create_dir_all(dir.join("nested")).expect("mkdir");
    let out = run::execute(
        "folder_analyzer",
        "",
        &values(&[("mode", json!("all")), ("depth", json!(4))]),
        Some(&dir),
    )
    .expect("analyze");
    assert!(out.text.contains("Files: 2"));
    assert!(out.text.contains("Directories: 1"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn text_editor_passes_text_through() {
    let out = run_tool("text_editor", "hello editor", &[]);
    assert_eq!(out.text, "hello editor");
}

#[test]
fn certificate_decoder_reads_pem() {
    // 公开自签名测试证书；`.txt` 后缀避开仓库对真实证书/密钥的忽略规则。
    let pem = include_str!("../../tests/fixtures/cert.pem.txt");
    let out = run_tool("certificate_decoder", pem, &[]);
    assert!(out.text.contains("example.com"));
    assert!(out.text.contains("SHA-256:"));
    assert!(out.text.contains("Public key:"));
}

#[test]
fn public_key_decoder_reads_pem() {
    // 与上一条证书配套的公开测试公钥。
    let pem = include_str!("../../tests/fixtures/pub.pem.txt");
    let out = run_tool("public_key_decoder", pem, &[]);
    assert!(out.text.contains("RSA: true"));
    assert!(out.text.contains("2048 bits"));
}

#[test]
fn certificate_decoder_accepts_hex_and_base64_der() {
    use base64::Engine as _;
    let pem = include_str!("../../tests/fixtures/cert.pem.txt");
    let (_, parsed) = x509_parser::pem::parse_x509_pem(pem.as_bytes()).expect("pem");
    let base64 = base64::engine::general_purpose::STANDARD.encode(&parsed.contents);
    let decoded = run_tool("certificate_decoder", &base64, &[]);
    assert!(decoded.text.contains("example.com"));
    assert!(decoded.text.contains("PEM label: DER (base64)"));

    let hex = hex::encode(&parsed.contents);
    let decoded = run_tool("certificate_decoder", &hex, &[]);
    assert!(decoded.text.contains("example.com"));
    assert!(decoded.text.contains("PEM label: DER (hex)"));
}

#[test]
fn public_key_decoder_reads_pkcs8_private_key_metadata() {
    use base64::Engine as _;

    fn tlv(tag: u8, content: &[u8]) -> Vec<u8> {
        let mut out = vec![tag];
        if content.len() < 128 {
            out.push(content.len() as u8);
        } else {
            out.push(0x82);
            out.push((content.len() >> 8) as u8);
            out.push((content.len() & 0xff) as u8);
        }
        out.extend_from_slice(content);
        out
    }
    fn sequence(parts: &[Vec<u8>]) -> Vec<u8> {
        let content = parts.concat();
        tlv(0x30, &content)
    }
    fn integer(value: &[u8]) -> Vec<u8> {
        tlv(0x02, value)
    }
    fn oid(bytes: &[u8]) -> Vec<u8> {
        tlv(0x06, bytes)
    }

    // 构造一个仅含版本/模数/指数的 PKCS#1 结构，再包进 PKCS#8（测试元数据解析，不涉及真实私钥）。
    let mut modulus = vec![0x80];
    modulus.extend(std::iter::repeat_n(0x00_u8, 31));
    let pkcs1 = sequence(&[
        integer(&[0]),
        integer(&modulus),
        integer(&[0x01, 0x00, 0x01]),
    ]);
    let rsa_oid = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01];
    let pkcs8 = sequence(&[integer(&[0]), sequence(&[oid(&rsa_oid)]), tlv(0x04, &pkcs1)]);
    let base64 = base64::engine::general_purpose::STANDARD.encode(&pkcs8);
    let out = run_tool("public_key_decoder", &base64, &[]);
    assert!(out.text.contains("Private key (PKCS#8)"), "{}", out.text);
    assert!(out.text.contains("Key type: RSA"), "{}", out.text);
    assert!(out.text.contains("Key size: 256 bits"), "{}", out.text);
    assert!(out.text.contains("Algorithm: 1.2.840.113549.1.1.1"));
    assert!(!out.text.contains(&base64), "不得回显私钥材料");

    let pem = format!("-----BEGIN PRIVATE KEY-----\n{base64}\n-----END PRIVATE KEY-----");
    let out = run_tool("public_key_decoder", &pem, &[]);
    assert!(out.text.contains("PEM label: PRIVATE KEY"));
    assert!(out.text.contains("Private key (PKCS#8)"));

    let encrypted =
        "-----BEGIN ENCRYPTED PRIVATE KEY-----\nAAAA\n-----END ENCRYPTED PRIVATE KEY-----";
    let error = run::execute("public_key_decoder", encrypted, &values(&[]), None)
        .expect_err("encrypted key");
    assert!(
        error.contains("not supported") || error.contains("parse"),
        "{error}"
    );
}

#[test]
fn base64_file_encodes_bytes() {
    let dir = temp_dir("base64-file");
    let path = dir.join("hello.txt");
    std::fs::write(&path, b"hello").expect("write");
    let out = run::execute(
        "base64_codec",
        "",
        &values(&[
            ("direction", json!("encode")),
            ("mode", json!("file")),
            ("url_safe", json!(false)),
        ]),
        Some(&path),
    )
    .expect("encode file");
    assert_eq!(out.text, "aGVsbG8=");
    let data_url = run::execute(
        "base64_codec",
        "",
        &values(&[
            ("direction", json!("encode")),
            ("mode", json!("file")),
            ("data_url_prefix", json!(true)),
        ]),
        Some(&path),
    )
    .expect("data url");
    assert_eq!(data_url.text, "data:text/plain;base64,aGVsbG8=");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn hash_file_hashes_bytes() {
    let dir = temp_dir("hash-file");
    let path = dir.join("abc.txt");
    std::fs::write(&path, b"abc").expect("write");
    let out = run::execute(
        "hash_calculator",
        "",
        &values(&[("encoding", json!("hex"))]),
        Some(&path),
    )
    .expect("hash file");
    assert_eq!(out.text.lines().count(), 5);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn hash_source_chooses_text_or_file() {
    let dir = temp_dir("hash-source");
    let path = dir.join("abc.txt");
    std::fs::write(&path, b"file-bytes").expect("write");
    let text = run::execute(
        "hash_calculator",
        "abc",
        &values(&[("source", json!("text")), ("encoding", json!("hex"))]),
        Some(&path),
    )
    .expect("text source");
    assert_eq!(
        text.text.lines().nth(2).unwrap().split_whitespace().nth(1),
        Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
    let file = run::execute(
        "hash_calculator",
        "abc",
        &values(&[("source", json!("file")), ("encoding", json!("hex"))]),
        Some(&path),
    )
    .expect("file source");
    assert_ne!(file.text, text.text);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn invalid_certificate_reports_an_error() {
    let error = run::execute(
        "certificate_decoder",
        "not a certificate",
        &values(&[]),
        None,
    )
    .expect_err("invalid cert");
    assert!(error.contains("parse") || error.contains("PEM"));
}

#[test]
fn base64_binary_decode_previews_file() {
    // PNG magic bytes 的 base64；后端嗅探 MIME 并返回二进制结果。
    let out = run::execute(
        "base64_codec",
        "iVBORw0KGgo=",
        &values(&[("direction", json!("decode")), ("mode", json!("file"))]),
        None,
    )
    .expect("decode binary");
    match out.preview {
        Preview::File {
            bytes,
            name,
            extensions,
            ..
        } => {
            assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']));
            assert_eq!(name, "decoded.png");
            assert_eq!(extensions, &["png"]);
        }
        other => panic!("expected decoded file, got {other:?}"),
    }
}

#[test]
fn base64_text_modes_share_text_semantics() {
    for mode in ["text", "url", "css", "html"] {
        let out = run_tool(
            "base64_codec",
            "hello",
            &[("direction", json!("encode")), ("mode", json!(mode))],
        );
        assert_eq!(out.text, "aGVsbG8=", "mode {mode}");
    }
    let hex = run_tool(
        "base64_codec",
        "68656c6c6f",
        &[("direction", json!("encode")), ("mode", json!("hex"))],
    );
    assert_eq!(hex.text, "aGVsbG8=");
    let upper = run_tool(
        "base64_codec",
        "aGVsbG8=",
        &[
            ("direction", json!("decode")),
            ("mode", json!("hex")),
            ("hex_case_upper", json!(true)),
        ],
    );
    assert_eq!(upper.text, "68656C6C6F");
}

#[test]
fn gzip_file_channel_roundtrips() {
    let dir = temp_dir("gzip-file");
    let path = dir.join("hello.txt");
    std::fs::write(&path, b"hello gzip file").expect("write");
    let compressed = run::execute(
        "gzip_codec",
        "",
        &values(&[("direction", json!("compress"))]),
        Some(&path),
    )
    .expect("compress file");
    let gz_path = dir.join("hello.txt.gz");
    match &compressed.preview {
        Preview::File { bytes, name, .. } => {
            assert_eq!(name, "hello.txt.gz");
            std::fs::write(&gz_path, bytes).expect("write gz");
        }
        other => panic!("expected gzip preview, got {other:?}"),
    }
    let plain = run::execute(
        "gzip_codec",
        "",
        &values(&[("direction", json!("decompress"))]),
        Some(&gz_path),
    )
    .expect("decompress file");
    match plain.preview {
        Preview::File { bytes, name, .. } => {
            assert_eq!(bytes, b"hello gzip file");
            assert_eq!(name, "hello.txt");
        }
        other => panic!("expected plain file, got {other:?}"),
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn qr_scan_reads_generated_png() {
    let dir = temp_dir("qr-scan");
    let path = dir.join("qrcode.png");
    let generated = run_tool(
        "qrcode_tool",
        "https://qraft.dev/scan",
        &[("mode", json!("generate")), ("size", json!(256))],
    );
    match generated.preview {
        Preview::File { bytes, .. } => std::fs::write(&path, bytes).expect("write png"),
        other => panic!("expected QR png, got {other:?}"),
    }
    let scanned = run::execute(
        "qrcode_tool",
        "",
        &values(&[("mode", json!("scan"))]),
        Some(&path),
    )
    .expect("scan");
    assert_eq!(scanned.text, "https://qraft.dev/scan");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn qr_svg_is_crisp_vector() {
    let svg =
        run::qr_svg("https://qraft.dev", &values(&[("ec", json!("M"))])).expect("svg generation");
    assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(svg.contains("shape-rendering=\"crispEdges\""));
    assert!(svg.contains("fill=\"#000000\""));
    assert!(svg.matches("h1v1h-1z").count() > 10);
    assert!(run::qr_svg("", &values(&[])).is_err());
}

#[test]
fn json_document_tabs_keep_independent_text_and_output() {
    let mut state = super::ToolState::new("json_formatter");
    state.input = rune::TextEdit::new("{\"a\":1}");
    state.output_text = "A".to_string();
    state.new_doc();
    assert_eq!(state.docs.len(), 2);
    assert_eq!(state.input.text, "");
    state.input = rune::TextEdit::new("{\"b\":2}");
    state.output_text = "B".to_string();
    state.switch_doc(0);
    assert_eq!(state.input.text, "{\"a\":1}");
    assert_eq!(state.output_text, "A");
    state.close_doc(0);
    assert_eq!(state.docs.len(), 1);
    assert_eq!(state.input.text, "{\"b\":2}");
}

#[test]
fn json_document_tabs_support_pin_rename_and_close_confirm() {
    let mut state = super::ToolState::new("json_formatter");
    assert!(state.toggle_doc_pin(0));
    assert!(state.docs[0].pinned);
    assert!(!state.toggle_doc_pin(0));
    assert!(!state.docs[0].pinned);

    assert!(state.start_doc_rename(0));
    state.json_rename.as_mut().unwrap().1 = rune::TextEdit::new("Config");
    state.confirm_doc_rename();
    assert_eq!(state.docs[0].title, "Config");

    state.new_doc();
    state.docs[1].text = "{\"b\":2}".to_string();
    assert!(!state.request_close_doc(1));
    assert_eq!(state.json_close_confirm, Some(1));
    state.cancel_close_doc();
    assert_eq!(state.json_close_confirm, None);
    assert_eq!(state.docs.len(), 2);

    assert!(!state.request_close_doc(1));
    state.confirm_close_doc();
    assert_eq!(state.docs.len(), 1);
    assert_eq!(state.json_close_confirm, None);
}

/// 46 个工具对空输入与垃圾输入都必须给出可读结果或错误：不 panic、不泄露原始 i18n 键。
#[test]
fn every_tool_survives_empty_and_garbage_input() {
    for entry in crate::catalog::tools() {
        let state = super::ToolState::new(entry.id);
        let values = state.snapshot_values();
        for input in ["", "\u{0}bad {{[ input \u{1F600}"] {
            match run::execute(entry.id, input, &values, None) {
                Ok(outcome) => {
                    assert!(
                        !outcome.text.contains("tools."),
                        "{} output leaked an i18n key for {input:?}",
                        entry.id
                    );
                    assert!(
                        !outcome
                            .status
                            .as_deref()
                            .is_some_and(|status| status.contains("tools.")),
                        "{} status leaked an i18n key for {input:?}",
                        entry.id
                    );
                }
                Err(error) => {
                    assert!(
                        !error.trim().is_empty(),
                        "{} returned an empty error for {input:?}",
                        entry.id
                    );
                    assert!(
                        !error.contains("tools."),
                        "{} error leaked an i18n key for {input:?}: {error}",
                        entry.id
                    );
                }
            }
        }
    }
}

/// 共享逻辑返回的 i18n 键必须在执行层翻译成当前界面语言（GPUI 在视图层翻译，
/// rune 在这里补同一语义），避免用户看到 `tools.*` 原始键或英文界面里的中文。
#[test]
fn tool_errors_follow_the_interface_language() {
    let run_in = |id: &str, input: &str, pairs: &[(&'static str, Value)], lang| {
        run::execute_controlled(
            id,
            input,
            &values(pairs),
            None,
            lang,
            &run::RunControl::detached(),
        )
    };

    let zh =
        run_in("cron_parser", "a b", &[], crate::i18n::Lang::ZhCn).expect_err("two cron fields");
    assert!(zh.contains("5 段"), "{zh}");
    let en =
        run_in("cron_parser", "a b", &[], crate::i18n::Lang::EnUs).expect_err("two cron fields");
    assert!(en.contains("5 fields"), "{en}");

    let zh = run_in("cron_parser", "a b c d e", &[], crate::i18n::Lang::ZhCn)
        .expect_err("bad cron field");
    assert_eq!(zh, "Cron 表达式无效");
    let en = run_in("cron_parser", "a b c d e", &[], crate::i18n::Lang::EnUs)
        .expect_err("bad cron field");
    assert_eq!(en, "Invalid cron expression");

    let base = [("from", json!(10))];
    let zh = run_in(
        "number_base_converter",
        "@@",
        &base,
        crate::i18n::Lang::ZhCn,
    )
    .expect_err("invalid base-10 digit");
    assert!(zh.contains("10 进制"), "{zh}");
    let en = run_in(
        "number_base_converter",
        "@@",
        &base,
        crate::i18n::Lang::EnUs,
    )
    .expect_err("invalid base-10 digit");
    assert!(en.contains("base-10"), "{en}");

    let en = run_in(
        "json_formatter",
        "{",
        &[("entity", json!("java"))],
        crate::i18n::Lang::EnUs,
    )
    .expect_err("invalid JSON");
    assert!(en.starts_with("JSON parse failed"), "{en}");
    let entity = run_in(
        "json_formatter",
        "42",
        &[("entity", json!("java"))],
        crate::i18n::Lang::EnUs,
    )
    .expect("entity code");
    assert!(
        entity.text.contains("Root is not a JSON object"),
        "{}",
        entity.text
    );
}

#[test]
fn toml_formatter_honors_indent_align_and_reorder() {
    let aligned = run_tool(
        "toml_formatter",
        "a=1\nlonger_key=\"x\"\n",
        &[("align_entries", json!(true))],
    );
    assert!(aligned.text.contains("a          = 1"), "{}", aligned.text);
    assert!(
        aligned.text.contains("longer_key = \"x\""),
        "{}",
        aligned.text
    );

    let sorted = run_tool(
        "toml_formatter",
        "z=1\na=2\nm=3\n",
        &[("reorder_keys", json!(true))],
    );
    assert!(sorted.text.find("a =").unwrap() < sorted.text.find("z =").unwrap());

    let indented = run_tool(
        "toml_formatter",
        "[t]\narr = [\n  11111111, 22222222, 33333333, 44444444, 55555555, 66666666, 77777777, 88888888,\n]\n",
        &[("indent", json!("4"))],
    );
    assert!(indented.text.contains("    11111111"), "{}", indented.text);
}

#[test]
fn json_csv_flags_and_pipe_delimiter() {
    let csv = run_tool(
        "json_csv_converter",
        "[{\"a\":{\"b\":1},\"c\":2}]",
        &[
            ("direction", json!("json_to_csv")),
            ("delimiter", json!("|")),
            ("deep_flatten", json!(true)),
        ],
    );
    assert!(csv.text.contains("a.b|c"), "{}", csv.text);
    assert!(csv.text.contains("1|2"), "{}", csv.text);

    let raw = run_tool(
        "json_csv_converter",
        "a|b\n1|x",
        &[
            ("direction", json!("csv_to_json")),
            ("delimiter", json!("|")),
            ("infer", json!(false)),
        ],
    );
    assert!(raw.text.contains("\"1\""), "{}", raw.text);

    let inferred = run_tool(
        "json_csv_converter",
        "a|b\n1|x",
        &[
            ("direction", json!("csv_to_json")),
            ("delimiter", json!("|")),
        ],
    );
    assert!(inferred.text.contains("\"a\": 1"), "{}", inferred.text);
}

#[test]
fn cron_seconds_previous_runs_and_bounds() {
    let out = run_tool(
        "cron_parser",
        "0 0 12 * * *",
        &[("include_seconds", json!(true)), ("count", json!(2))],
    );
    assert!(out.text.contains("接下来:"), "{}", out.text);
    assert!(out.text.contains("上次执行:"), "{}", out.text);
    assert!(
        out.text.matches("12:00:00").count() >= 4,
        "expected 2 next + 2 previous runs: {}",
        out.text
    );

    assert!(
        run::execute(
            "cron_parser",
            "0 0 12 * * *",
            &values(&[("include_seconds", json!(false))]),
            None
        )
        .is_err()
    );
    assert!(
        run::execute(
            "cron_parser",
            "0 12 * * *",
            &values(&[("include_seconds", json!(true))]),
            None
        )
        .is_err()
    );
}

#[test]
fn ipv4_subnet_split_lists_subnets() {
    let out = run_tool(
        "ipv4_subnet_calculator",
        "192.168.1.10",
        &[("prefix", json!(24)), ("split_prefix", json!(26))],
    );
    assert!(out.text.contains("Subnets: 4 × /26"), "{}", out.text);
    assert!(out.text.contains("192.168.1.0/26"), "{}", out.text);
    assert!(out.text.contains("192.168.1.192/26"), "{}", out.text);
    assert!(
        out.text.contains("192.168.1.193 – 192.168.1.254"),
        "{}",
        out.text
    );
}

#[test]
fn regex_swap_greed_crlf_and_more_languages() {
    let lazy = run_tool(
        "regex_tester",
        "aaa",
        &[
            ("mode", json!("match")),
            ("pattern", json!("a+")),
            ("swap_greed", json!(true)),
        ],
    );
    assert!(lazy.text.contains("3 matches"), "{}", lazy.text);

    let crlf = run_tool(
        "regex_tester",
        "a\r\nb",
        &[
            ("mode", json!("match")),
            ("pattern", json!("a$")),
            ("multiline", json!(true)),
            ("crlf", json!(true)),
        ],
    );
    assert!(crlf.text.contains("1 match"), "{}", crlf.text);

    for (language, needle) in [
        ("java", "Pattern.compile"),
        ("csharp", "using System.Text.RegularExpressions"),
        ("go", "regexp.MustCompile"),
    ] {
        let out = run_tool(
            "regex_tester",
            "a1",
            &[
                ("mode", json!("match")),
                ("pattern", json!(r"\d+")),
                ("codegen", json!(language)),
            ],
        );
        assert!(out.text.contains(needle), "{language}: {}", out.text);
    }
}

#[test]
fn text_compare_ignores_eol() {
    let strict = run_tool("text_compare", "a\r\nb\r\n---\na\nb\n", &[]);
    assert_ne!(strict.status.as_deref(), Some("+0 -0"), "{}", strict.text);

    let ignored = run_tool(
        "text_compare",
        "a\r\nb\r\n---\na\nb\n",
        &[("ignore_eol", json!(true))],
    );
    assert_eq!(ignored.status.as_deref(), Some("+0 -0"), "{}", ignored.text);
}

#[test]
fn list_compare_defaults_ignore_case_and_optional_counts() {
    let compared = run_tool(
        "list_comparer",
        "Apple\ncommon\n---\napple\ncommon",
        &[("mode", json!("intersection"))],
    );
    assert_eq!(compared.text, "Apple\ncommon", "{}", compared.text);

    let plain = run_tool("list_comparer", "x\nx\n---\nx", &[]);
    assert_eq!(plain.text, "x");
    let counted = run_tool(
        "list_comparer",
        "x\nx\n---\nx",
        &[("with_counts", json!(true))],
    );
    assert_eq!(counted.text, "x\t2");
}

#[test]
fn color_converter_accepts_hsv_cmyk_and_named() {
    let hsv = run_tool(
        "color_converter",
        "hsv(0, 100%, 100%)",
        &[("format", json!("hsv"))],
    );
    assert!(hsv.text.contains("#ff0000"), "{}", hsv.text);
    let cmyk = run_tool(
        "color_converter",
        "cmyk(0%, 100%, 100%, 0%)",
        &[("format", json!("cmyk"))],
    );
    assert!(cmyk.text.contains("#ff0000"), "{}", cmyk.text);
    let named = run_tool("color_converter", "tomato", &[("format", json!("name"))]);
    assert!(named.text.contains("#ff6347"), "{}", named.text);
}

#[test]
fn yaml_formatter_minify_choice() {
    let out = run_tool(
        "yaml_formatter",
        "a: 1\nb:\n  c: 2\n",
        &[("indent", json!("minify"))],
    );
    assert_eq!(out.text.trim(), "{\"a\":1,\"b\":{\"c\":2}}");
}

#[test]
fn folder_analyzer_hides_hidden_items_by_default() {
    let dir = temp_dir("folder-hidden");
    std::fs::write(dir.join("visible.txt"), "needle").expect("write");
    std::fs::write(dir.join(".secret.txt"), "needle").expect("write");

    let hidden_off = run::execute(
        "folder_analyzer",
        "",
        &values(&[("mode", json!("scan")), ("depth", json!(4))]),
        Some(&dir),
    )
    .expect("scan");
    assert!(hidden_off.text.contains("Files: 1"), "{}", hidden_off.text);

    let hidden_on = run::execute(
        "folder_analyzer",
        "",
        &values(&[
            ("mode", json!("scan")),
            ("depth", json!(4)),
            ("include_hidden", json!(true)),
        ]),
        Some(&dir),
    )
    .expect("scan hidden");
    assert!(hidden_on.text.contains("Files: 2"), "{}", hidden_on.text);

    let search_off = run::execute(
        "folder_analyzer",
        "",
        &values(&[("mode", json!("search")), ("pattern", json!("needle"))]),
        Some(&dir),
    )
    .expect("search");
    assert!(
        search_off.text.contains("Matches: 1"),
        "{}",
        search_off.text
    );

    let search_on = run::execute(
        "folder_analyzer",
        "",
        &values(&[
            ("mode", json!("search")),
            ("pattern", json!("needle")),
            ("include_hidden", json!(true)),
        ]),
        Some(&dir),
    )
    .expect("search hidden");
    assert!(search_on.text.contains("Matches: 2"), "{}", search_on.text);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn json_array_table_sorts_and_exports_csv_tsv() {
    let input = r#"[{"name":"B","score":2},{"name":"A","score":10},{"name":"C","score":1}]"#;
    let csv = run_tool(
        "json_array_table",
        input,
        &[("sort_column", json!("score")), ("format", json!("csv"))],
    );
    assert_eq!(
        csv.text,
        "name,score
C,1
B,2
A,10"
    );
    assert!(csv.status.unwrap_or_default().contains("score"));

    let tsv = run_tool(
        "json_array_table",
        input,
        &[
            ("sort_column", json!("name")),
            ("sort_order", json!("desc")),
            ("format", json!("tsv")),
        ],
    );
    assert_eq!(
        tsv.text,
        "name	score
C	1
B	2
A	10"
    );

    let quoted = run_tool(
        "json_array_table",
        r#"[{"note":"a,b","quote":"say \"hi\""},{"note":"plain","quote":"ok"}]"#,
        &[("format", json!("csv"))],
    );
    assert!(quoted.text.contains("\"a,b\",\"say \"\"hi\"\"\""));
}

#[test]
fn json_array_table_handles_matrices_scalars_and_deep_flatten() {
    let matrix = run_tool(
        "json_array_table",
        "[[\"a\",\"b\"],[\"1\",\"2\"]]",
        &[("first_row_header", json!(true))],
    );
    assert!(matrix.text.contains("| a | b |"), "{}", matrix.text);
    assert!(matrix.text.contains("| 1 | 2 |"), "{}", matrix.text);

    let generated = run_tool("json_array_table", "[[1,2]]", &[]);
    assert!(generated.text.contains("列 1"), "{}", generated.text);
    assert!(generated.text.contains("列 2"), "{}", generated.text);

    let deep = run_tool(
        "json_array_table",
        "[{\"a\":{\"b\":1},\"c\":2}]",
        &[("deep_flatten", json!(true))],
    );
    assert!(deep.text.contains("| a.b | c |"), "{}", deep.text);
    assert!(deep.text.contains("| 1 | 2 |"), "{}", deep.text);

    let scalars = run_tool("json_array_table", "[1,2]", &[]);
    assert!(scalars.text.contains("| value |"), "{}", scalars.text);
    assert!(scalars.text.contains("| 1 |"), "{}", scalars.text);
}

#[test]
fn color_converter_and_qrcode_defaults_match_tauri() {
    let color_state = super::ToolState::new("color_converter");
    assert_eq!(color_state.str_value("format"), "auto");
    let out = run::execute(
        "color_converter",
        "rgb(59, 130, 246)",
        &color_state.snapshot_values(),
        None,
    )
    .expect("auto-detect color");
    assert!(out.text.contains("#3b82f6"), "{}", out.text);

    let qr_state = super::ToolState::new("qrcode_tool");
    assert_eq!(qr_state.str_value("mode"), "scan");
}

#[test]
fn jwt_reports_validity_and_readable_claims() {
    use base64::Engine as _;
    let encode = |value: &str| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(value);
    let token = |payload: &str| {
        format!(
            "{}.{}.sig",
            encode(r#"{"alg":"HS256","typ":"JWT"}"#),
            encode(payload)
        )
    };

    let expired = run_tool("jwt_parser", &token(r#"{"sub":"u1","iat":1,"exp":2}"#), &[]);
    assert!(expired.text.contains("已过期"), "{}", expired.text);
    assert!(expired.text.contains("exp (过期时间)"), "{}", expired.text);
    assert_eq!(expired.status.as_deref(), Some("已过期"));

    let valid = run_tool(
        "jwt_parser",
        &token(r#"{"sub":"u1","nbf":1,"exp":4102444800}"#),
        &[],
    );
    assert!(valid.text.contains("有效"), "{}", valid.text);
    assert_eq!(valid.status.as_deref(), Some("有效"));

    let pending = run_tool("jwt_parser", &token(r#"{"nbf":4102444800}"#), &[]);
    assert!(pending.text.contains("尚未生效"), "{}", pending.text);

    let undated = run_tool("jwt_parser", &token(r#"{"sub":"u1"}"#), &[]);
    assert!(!undated.text.contains("状态:"), "{}", undated.text);
}
