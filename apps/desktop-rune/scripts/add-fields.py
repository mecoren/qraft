import io

p = 'src/tools/fields.rs'
s = io.open(p, encoding='utf-8').read()

# File picker spec, placed before `fields()`.
anchor = "/// 按工具 id 返回配置字段；无配置的工具返回空表。"
addition = '''/// 文件类工具的输入选择器。
#[derive(Clone, Copy, Debug)]
pub struct FilePicker {
    pub zh: &'static str,
    pub en: &'static str,
    pub extensions: &'static [&'static str],
    pub folder: bool,
}

/// 返回该工具需要的文件/文件夹选择器。
pub const fn file_picker(id: &str) -> Option<FilePicker> {
    match id.as_bytes() {
        b"certificate_decoder" => Some(FilePicker {
            zh: "选择证书文件",
            en: "Choose a certificate",
            extensions: &["pem", "crt", "cer", "der"],
            folder: false,
        }),
        b"public_key_decoder" => Some(FilePicker {
            zh: "选择公钥文件",
            en: "Choose a public key",
            extensions: &["pem", "pub", "der"],
            folder: false,
        }),
        b"image_converter" | b"png_compressor" | b"image_metadata"
        | b"color_blindness_simulator" => Some(FilePicker {
            zh: "选择图片",
            en: "Choose an image",
            extensions: &["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"],
            folder: false,
        }),
        b"video_to_gif" => Some(FilePicker {
            zh: "选择视频",
            en: "Choose a video",
            extensions: &["mp4", "mov", "webm", "avi", "mkv", "wmv"],
            folder: false,
        }),
        b"folder_analyzer" => Some(FilePicker {
            zh: "选择文件夹",
            en: "Choose a folder",
            extensions: &[],
            folder: true,
        }),
        b"text_editor" => Some(FilePicker {
            zh: "打开文本文件",
            en: "Open a text file",
            extensions: &[
                "txt", "md", "json", "yaml", "yml", "toml", "xml", "csv", "log", "rs", "ts",
                "tsx", "js", "css", "html",
            ],
            folder: false,
        }),
        _ => None,
    }
}

'''
if anchor not in s:
    print('fields anchor missing')
else:
    s = s.replace(anchor, addition + anchor)

# Regex fields: replace the empty arm (regex_tester has no arm currently, so insert before xml_xsd_tester).
old = '''        "xml_xsd_tester" => vec![],'''
new = '''        "regex_tester" => vec![
            field(
                "mode",
                "模式",
                "Mode",
                FieldKind::Segmented(&[
                    choice("match", "匹配", "Match"),
                    choice("replace", "替换", "Replace"),
                ]),
                FieldDefault::Text("match"),
            ),
            field(
                "pattern",
                "表达式",
                "Pattern",
                FieldKind::Text {
                    placeholder_zh: "输入正则表达式",
                    placeholder_en: "Enter a regular expression",
                    width: 240.0,
                },
                FieldDefault::Text(""),
            ),
            field(
                "replacement",
                "替换为",
                "Replace with",
                FieldKind::Text {
                    placeholder_zh: "支持 $1 / $name",
                    placeholder_en: "Supports $1 / $name",
                    width: 240.0,
                },
                FieldDefault::Text(""),
            ),
            field("ignore_case", "忽略大小写", "Ignore case", FieldKind::Toggle, FieldDefault::Bool(false)),
            field("multiline", "多行", "Multiline", FieldKind::Toggle, FieldDefault::Bool(false)),
            field("dotall", "点匹配换行", "Dot matches newline", FieldKind::Toggle, FieldDefault::Bool(false)),
            field("extended", "忽略空白", "Ignore whitespace", FieldKind::Toggle, FieldDefault::Bool(false)),
        ],
        "xml_xsd_tester" => vec![],'''
if old not in s:
    print('xml arm missing')
else:
    s = s.replace(old, new)

# A static seg slice for regex mode: replace inline with const to keep 'static.
s = s.replace('''const CSS_COLOR_FORMATS: &[Choice] = &[''', '''const REGEX_MODES: &[Choice] = &[
    choice("match", "匹配", "Match"),
    choice("replace", "替换", "Replace"),
];

const CSS_COLOR_FORMATS: &[Choice] = &[''')
s = s.replace('''                FieldKind::Segmented(&[
                    choice("match", "匹配", "Match"),
                    choice("replace", "替换", "Replace"),
                ]),''', '''                FieldKind::Segmented(REGEX_MODES),''')

io.open(p, 'w', encoding='utf-8').write(s)
print('fields patched')
