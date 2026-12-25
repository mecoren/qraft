//! 全局搜索「功能模式」索引：工具 / 工具区块 / 设置分区与字段 / 页面。
//!
//! 纯索引，不含状态；结果中的跳转由弹层组件注入（关闭浮层、切页、高亮锚点）。
//! 条目结构对齐 Tauri `search-index`：tool → tool-section → setting / setting-field → page。

import {
  categoryById,
  displayCategoryLabel,
  displayDescription,
  displayName,
  find,
  search as catalogSearch,
  tools as catalogTools,
} from "./catalog";
import { lang, pick, t } from "./i18n";

export interface FeatureHit {
  key: string;
  kind: "tool" | "tool-section" | "setting" | "page";
  icon: string;
  label: string;
  description?: string;
  badge?: string;
  toolId?: string;
  anchor?: string;
  settingsSection?: string;
  settingsTab?: "editor" | "json_formatter";
  page?: "welcome" | "history" | "extensions" | "about";
}

interface SettingEntry {
  key: string;
  section: string;
  icon: string;
  labelKey?: string;
  labelZh?: string;
  labelEn?: string;
  keywords: string;
  descriptionZh?: string;
  descriptionEn?: string;
  anchor?: string;
  settingsTab?: "editor" | "json_formatter";
}

const SETTING_ENTRIES: SettingEntry[] = [
  {
    key: "setting-theme",
    section: "theme",
    icon: "palette",
    labelKey: "settings.theme_title",
    keywords: "theme appearance dark light accent color 主题 外观 亮色 暗色 强调色",
    descriptionZh: "外观模式与自定义强调色",
    descriptionEn: "Appearance mode and custom accent color",
    anchor: "setting-theme-mode",
  },
  {
    key: "setting-theme-mode",
    section: "theme",
    icon: "palette",
    labelKey: "settings.theme_mode",
    keywords: "theme mode system light dark 外观 模式 跟随系统 亮色 暗色",
    descriptionZh: "跟随系统 / 亮色 / 暗色外观模式",
    descriptionEn: "Follow system, light or dark appearance",
    anchor: "setting-theme-mode",
  },
  {
    key: "setting-palette",
    section: "theme",
    icon: "palette",
    labelZh: "预设色板",
    labelEn: "Preset palette",
    keywords: "palette preset linear obsidian daylight 色板 主题预设 配色",
    descriptionZh: "7 套预设色板与跟随系统",
    descriptionEn: "Seven preset palettes and follow system",
    anchor: "setting-palette",
  },
  {
    key: "setting-accent",
    section: "theme",
    icon: "palette",
    labelKey: "settings.accent_label",
    keywords: "accent color 强调色 主色",
    descriptionZh: "自定义强调色",
    descriptionEn: "Custom accent color",
    anchor: "setting-accent",
  },
  {
    key: "setting-font",
    section: "font",
    icon: "type",
    labelKey: "settings.font_title",
    keywords: "font family size weight mono 字体 字号 字重",
    descriptionZh: "界面 / 代码字体、字号与字重",
    descriptionEn: "UI and mono fonts, size and weight",
    anchor: "setting-font-ui",
  },
  {
    key: "setting-font-ui",
    section: "font",
    icon: "type",
    labelKey: "settings.font_ui_label",
    keywords: "ui font family 界面字体",
    descriptionZh: "界面字体族",
    descriptionEn: "UI font family",
    anchor: "setting-font-ui",
  },
  {
    key: "setting-font-mono",
    section: "font",
    icon: "type",
    labelKey: "settings.font_mono_label",
    keywords: "mono code font 代码字体 等宽",
    descriptionZh: "代码 / 等宽字体族",
    descriptionEn: "Code / monospace font family",
    anchor: "setting-font-mono",
  },
  {
    key: "setting-font-size",
    section: "font",
    icon: "type",
    labelKey: "settings.font_size_label",
    keywords: "font size scale 字号 缩放",
    descriptionZh: "界面字号档位",
    descriptionEn: "Interface font size level",
    anchor: "setting-font-size",
  },
  {
    key: "setting-font-weight",
    section: "font",
    icon: "type",
    labelKey: "settings.font_weight_label",
    keywords: "font weight bold 字重 粗体",
    descriptionZh: "界面字重档位",
    descriptionEn: "Interface font weight level",
    anchor: "setting-font-weight",
  },
  {
    key: "setting-animations",
    section: "font",
    icon: "type",
    labelZh: "减少动效",
    labelEn: "Reduce motion",
    keywords: "reduce motion animation 动效 动画 减少动效",
    descriptionZh: "关闭过渡与动画",
    descriptionEn: "Turn transitions and animations off",
    anchor: "setting-animations",
  },
  {
    key: "setting-general",
    section: "general",
    icon: "sliders",
    labelKey: "settings.general_title",
    keywords: "general history language smart detect 通用 历史 语言 智能检测",
    descriptionZh: "历史上限、清空确认、语言与剪贴板智能检测",
    descriptionEn: "History limit, clear confirmation, language and clipboard smart detection",
    anchor: "setting-max-history",
  },
  {
    key: "setting-max-history",
    section: "general",
    icon: "history",
    labelKey: "settings.max_history",
    keywords: "max history 历史数量 上限",
    descriptionZh: "历史记录保存条数",
    descriptionEn: "Maximum history entries",
    anchor: "setting-max-history",
  },
  {
    key: "setting-confirm-clear",
    section: "general",
    icon: "history",
    labelKey: "settings.confirm_clear",
    keywords: "confirm clear history 清空 确认",
    descriptionZh: "清空历史前的二次确认",
    descriptionEn: "Ask before clearing history",
    anchor: "setting-confirm-clear",
  },
  {
    key: "setting-smart-detect",
    section: "general",
    icon: "sparkles",
    labelKey: "settings.smart_detect",
    keywords: "clipboard smart detect 剪贴板 智能检测",
    descriptionZh: "自动识别剪贴板内容并建议工具",
    descriptionEn: "Detect clipboard content and suggest tools",
    anchor: "setting-smart-detect",
  },
  {
    key: "setting-language",
    section: "general",
    icon: "languages",
    labelKey: "settings.language_label",
    keywords: "language chinese english locale 语言 简体中文 English",
    descriptionZh: "简体中文 / English",
    descriptionEn: "Simplified Chinese / English",
    anchor: "setting-language",
  },
  {
    key: "setting-tools",
    section: "tools",
    icon: "wand",
    labelKey: "settings.tools_title",
    keywords: "tools editor json formatter indent 工具设置 编辑器 JSON 缩进",
    descriptionZh: "编辑器展示 / 命名风格 / JSON 缩进",
    descriptionEn: "Editor display, naming conventions and JSON indent",
    anchor: "setting-editor-font-size",
    settingsTab: "editor",
  },
  {
    key: "setting-editor-font-size",
    section: "tools",
    icon: "type",
    labelKey: "settings.editor_fontSize",
    keywords: "editor font size 编辑器 字号",
    descriptionZh: "文本编辑器默认字号",
    descriptionEn: "Editor default font size",
    anchor: "setting-editor-font-size",
    settingsTab: "editor",
  },
  {
    key: "setting-editor-tab-size",
    section: "tools",
    icon: "type",
    labelKey: "settings.editor_tabSize",
    keywords: "editor tab size indent 编辑器 缩进 制表符",
    descriptionZh: "编辑器制表符宽度",
    descriptionEn: "Editor tab width",
    anchor: "setting-editor-tab-size",
    settingsTab: "editor",
  },
  {
    key: "setting-editor-word-wrap",
    section: "tools",
    icon: "type",
    labelKey: "settings.editor_wordWrap",
    keywords: "editor word wrap 自动换行",
    descriptionZh: "编辑器自动换行",
    descriptionEn: "Editor word wrap",
    anchor: "setting-editor-wordWrap",
    settingsTab: "editor",
  },
  {
    key: "setting-editor-minimap",
    section: "tools",
    icon: "type",
    labelKey: "settings.editor_minimap",
    keywords: "editor minimap 缩略图",
    descriptionZh: "编辑器缩略图",
    descriptionEn: "Editor minimap",
    anchor: "setting-editor-minimap",
    settingsTab: "editor",
  },
  {
    key: "setting-editor-sticky-scroll",
    section: "tools",
    icon: "type",
    labelKey: "settings.editor_stickyScroll",
    keywords: "editor sticky scroll scope 吸顶 作用域",
    descriptionZh: "编辑器粘性作用域条",
    descriptionEn: "Editor sticky scope",
    anchor: "setting-editor-stickyScroll",
    settingsTab: "editor",
  },
  {
    key: "setting-editor-bracket-pair",
    section: "tools",
    icon: "type",
    labelKey: "settings.editor_bracketPairColorization",
    keywords: "editor brackets colorization 括号 着色",
    descriptionZh: "编辑器括号对着色",
    descriptionEn: "Editor bracket pair colorization",
    anchor: "setting-editor-bracketPairColorization",
    settingsTab: "editor",
  },
  {
    key: "setting-editor-indentation-guides",
    section: "tools",
    icon: "type",
    labelKey: "settings.editor_indentationGuides",
    keywords: "editor indentation guides 缩进参考线",
    descriptionZh: "编辑器缩进参考线",
    descriptionEn: "Editor indentation guides",
    anchor: "setting-editor-indentationGuides",
    settingsTab: "editor",
  },
  {
    key: "setting-naming-convention",
    section: "tools",
    icon: "wand",
    labelKey: "settings.editor_naming_title",
    keywords: "naming convention case snake camel 命名 风格 大小写",
    descriptionZh: "命名风格识别与循环顺序",
    descriptionEn: "Naming convention detection and cycle order",
    anchor: "setting-naming-convention",
    settingsTab: "editor",
  },
  {
    key: "setting-json-indent",
    section: "tools",
    icon: "braces",
    labelKey: "settings.json_indent",
    keywords: "json indent tabs 缩进",
    descriptionZh: "JSON 格式化器默认缩进",
    descriptionEn: "Default JSON formatter indent",
    anchor: "setting-json-indent",
    settingsTab: "json_formatter",
  },
  {
    key: "setting-json-use-tabs",
    section: "tools",
    icon: "braces",
    labelKey: "settings.json_use_tabs",
    keywords: "json tabs indent 制表符 缩进",
    descriptionZh: "JSON 缩进使用制表符",
    descriptionEn: "Use tabs for JSON indentation",
    anchor: "setting-json-use-tabs",
    settingsTab: "json_formatter",
  },
  {
    key: "setting-shortcuts",
    section: "shortcuts",
    icon: "keyboard",
    labelKey: "settings.shortcut_title",
    keywords: "shortcuts keyboard keymap 快捷键 按键 绑定",
    descriptionZh: "自定义全局快捷键",
    descriptionEn: "Customize global shortcuts",
  },
];

interface ToolSectionDef {
  key: string;
  zh: string;
  en: string;
  zhDesc: string;
  enDesc: string;
  keywords: string;
}

/** 工具内部区块锚点：与视图 `SearchAnchor` 一一对应，避免产生无落点的搜索命中。 */
const TOOL_ANCHORS: Record<string, ToolSectionDef[]> = {
  base64_codec: [
    {
      key: "config",
      zh: "配置",
      en: "Configuration",
      zhDesc: "方向、模式与选项",
      enDesc: "Direction, mode and options",
      keywords: "config options direction mode 配置 选项 方向 模式 url 安全 严格 data url 十六进制",
    },
    {
      key: "input",
      zh: "输入",
      en: "Input",
      zhDesc: "文本、文件或 Base64 输入",
      enDesc: "Text, file or Base64 input",
      keywords: "input text file 输入 文本 文件",
    },
    {
      key: "output",
      zh: "结果",
      en: "Result",
      zhDesc: "编码 / 解码结果与图片预览",
      enDesc: "Encoded / decoded result and image preview",
      keywords: "output result preview 输出 结果 图片 预览",
    },
  ],
  hash_calculator: [
    {
      key: "config",
      zh: "配置",
      en: "Configuration",
      zhDesc: "算法、编码与输入来源",
      enDesc: "Algorithm, encoding and source",
      keywords: "config options algorithm encoding source 配置 选项 算法 编码 来源",
    },
    {
      key: "input",
      zh: "输入",
      en: "Input",
      zhDesc: "待哈希文本或文件",
      enDesc: "Text or file to hash",
      keywords: "input text file 输入 文本 文件",
    },
    {
      key: "output",
      zh: "输出",
      en: "Output",
      zhDesc: "哈希结果与复制",
      enDesc: "Digest result and copy",
      keywords: "output digest result 输出 结果 哈希 摘要",
    },
  ],
  text_compare: [
    {
      key: "config",
      zh: "比较选项",
      en: "Compare options",
      zhDesc: "忽略空白、大小写与换行符",
      enDesc: "Ignore whitespace, case and EOL",
      keywords: "config options ignore whitespace case eol 配置 选项 忽略 空白 大小写 换行",
    },
    {
      key: "input",
      zh: "比较输入",
      en: "Compare inputs",
      zhDesc: "原始文本 A 与修改文本 B",
      enDesc: "Original A and modified B",
      keywords: "input original modified 输入 原始 修改 文本",
    },
    {
      key: "output",
      zh: "差异结果",
      en: "Diff result",
      zhDesc: "差异行、统计、补丁与逐块替换",
      enDesc: "Diff rows, stats, patch and hunk actions",
      keywords: "output result diff patch 差异 结果 补丁 统计",
    },
  ],
  json_formatter: [
    {
      key: "config",
      zh: "格式化配置",
      en: "Format options",
      zhDesc: "缩进、制表符、压缩、排序与转换",
      enDesc: "Indent, tabs, minify, sort and convert",
      keywords: "config options indent tabs minify sort convert 配置 选项 缩进 排序 转换 压缩",
    },
    {
      key: "input",
      zh: "JSON 输入",
      en: "JSON input",
      zhDesc: "多格式智能输入与文档标签",
      enDesc: "Smart multi-format input and document tabs",
      keywords: "input json xml yaml toml 输入 多格式",
    },
    {
      key: "output",
      zh: "格式化结果",
      en: "Formatted output",
      zhDesc: "结果、树视图、JSONPath 查询与历史",
      enDesc: "Output, tree view, JSONPath query and history",
      keywords: "output result tree jsonpath query history 输出 结果 树 查询 历史",
    },
  ],
  regex_tester: [
    {
      key: "config",
      zh: "正则配置",
      en: "Regex options",
      zhDesc: "模式、标志与替换",
      enDesc: "Mode, flags and replacement",
      keywords: "config options flags mode replace 配置 选项 标志 模式 替换",
    },
    {
      key: "input",
      zh: "正则与测试文本",
      en: "Pattern and text",
      zhDesc: "表达式与待匹配文本",
      enDesc: "Pattern and test text",
      keywords: "input pattern text 输入 正则 表达式 文本",
    },
    {
      key: "output",
      zh: "匹配结果",
      en: "Matches",
      zhDesc: "匹配列表、解释、测试与调试",
      enDesc: "Matches, explanation, tests and debug",
      keywords: "output matches explain tests debug 输出 结果 匹配 解释 测试 调试",
    },
  ],
  markdown_editor: [
    {
      key: "source",
      zh: "源码",
      en: "Source",
      zhDesc: "Markdown 源码编辑与格式工具栏",
      enDesc: "Markdown source editor and format toolbar",
      keywords: "source editor markdown 源码 编辑 工具栏",
    },
    {
      key: "preview",
      zh: "预览",
      en: "Preview",
      zhDesc: "排版预览、公式、图表与导出",
      enDesc: "Rendered preview, math, diagrams and export",
      keywords: "preview render export 预览 渲染 导出 公式 图表",
    },
    {
      key: "wysiwyg",
      zh: "所见即所得",
      en: "WYSIWYG",
      zhDesc: "富文本写作模式",
      enDesc: "Rich text writing mode",
      keywords: "wysiwyg rich editor 所见即所得 富文本",
    },
    {
      key: "outline",
      zh: "大纲",
      en: "Outline",
      zhDesc: "文档标题大纲与跳转",
      enDesc: "Document heading outline and navigation",
      keywords: "outline headings 大纲 标题 目录",
    },
  ],
  text_editor: [
    {
      key: "sidebar",
      zh: "打开的编辑器",
      en: "Open editors",
      zhDesc: "已开标签、历史与文件夹树",
      enDesc: "Open tabs, history and folder tree",
      keywords: "sidebar open editors history folder 侧栏 打开 编辑器 历史 文件夹",
    },
    {
      key: "workspace",
      zh: "编辑区",
      en: "Editor",
      zhDesc: "文本编辑、查找替换、语言服务与对比",
      enDesc: "Editing, find and replace, language service and compare",
      keywords: "editor workspace find replace 编辑区 文本 查找 替换 对比",
    },
    {
      key: "preview",
      zh: "Markdown 预览",
      en: "Markdown preview",
      zhDesc: "编辑器内 Markdown 分栏预览",
      enDesc: "Split Markdown preview inside the editor",
      keywords: "preview markdown 预览 分栏",
    },
  ],
  pdf_editor: [
    {
      key: "pages",
      zh: "页面",
      en: "Pages",
      zhDesc: "连续页渲染、缩放与文本视图",
      enDesc: "Continuous pages, zoom and text view",
      keywords: "pages render zoom 页面 渲染 缩放",
    },
    {
      key: "overlays",
      zh: "标注与表单",
      en: "Annotations and forms",
      zhDesc: "页内标注、AcroForm 与导出",
      enDesc: "Overlay annotations, AcroForm and export",
      keywords: "overlay annotation form export 标注 表单 导出",
    },
  ],
  office_editor: [
    {
      key: "word",
      zh: "Word 版式",
      en: "Word layout",
      zhDesc: "段落、样式、表格与图片",
      enDesc: "Paragraphs, styles, tables and images",
      keywords: "word docx layout 版式 段落 表格 图片",
    },
    {
      key: "sheet",
      zh: "工作表",
      en: "Sheet",
      zhDesc: "单元格编辑、窗口渲染与导出",
      enDesc: "Cell editing, windowed grid and export",
      keywords: "sheet xlsx grid export 工作表 表格 单元格",
    },
  ],
};

function matches(query: string, ...texts: Array<string | undefined>): boolean {
  if (!query) return true;
  const haystack = texts.filter(Boolean).join(" ").toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter((token) => token.length > 0)
    .every((token) => haystack.includes(token));
}

function settingLabel(entry: SettingEntry): string {
  if (entry.labelKey) return t(entry.labelKey);
  return pick(entry.labelZh ?? "", entry.labelEn ?? entry.labelZh ?? "");
}

let featureResultsCache: {
  query: string;
  lang: string;
  result: FeatureHit[];
} | null = null;

/** 功能搜索结果：工具 → 工具区块 → 设置字段 → 页面（带查询时按匹配过滤）。 */
export function featureResults(query: string): FeatureHit[] {
  const currentLang = lang();
  if (
    featureResultsCache &&
    featureResultsCache.query === query &&
    featureResultsCache.lang === currentLang
  ) {
    return featureResultsCache.result;
  }
  const trimmed = query.trim();

  const tools: FeatureHit[] = catalogSearch(trimmed).map((entry) => {
    const category = categoryById(entry.category);
    return {
      key: entry.id,
      kind: "tool" as const,
      icon: entry.icon,
      label: displayName(entry),
      description: displayDescription(entry),
      badge: category ? displayCategoryLabel(category) : entry.category,
      toolId: entry.id,
    };
  });

  const toolSections: FeatureHit[] =
    trimmed === ""
      ? []
      : catalogTools().flatMap((entry) => {
          const sections = TOOL_ANCHORS[entry.id];
          if (!sections) return [];
          const toolName = displayName(entry);
          const category = categoryById(entry.category);
          return sections
            .filter((section) =>
              matches(
                trimmed,
                section.zh,
                section.en,
                section.zhDesc,
                section.enDesc,
                section.keywords,
                toolName,
                displayDescription(entry),
              ),
            )
            .map((section) => ({
              key: `${entry.id}-${section.key}`,
              kind: "tool-section" as const,
              icon: entry.icon,
              label: `${toolName} · ${pick(section.zh, section.en)}`,
              description: pick(section.zhDesc, section.enDesc),
              badge: category ? displayCategoryLabel(category) : entry.category,
              toolId: entry.id,
              anchor: `${entry.id}:${section.key}`,
            }));
        });

  const settings: FeatureHit[] = SETTING_ENTRIES.filter((entry) =>
    matches(
      trimmed,
      settingLabel(entry),
      entry.keywords,
      entry.descriptionZh,
      entry.descriptionEn,
    ),
  ).map((entry) => ({
    key: entry.key,
    kind: "setting" as const,
    icon: entry.icon,
    label: settingLabel(entry),
    description: entry.descriptionZh
      ? pick(entry.descriptionZh, entry.descriptionEn ?? entry.descriptionZh)
      : undefined,
    badge: pick("设置", "Settings"),
    settingsSection: entry.section,
    settingsTab: entry.settingsTab,
    anchor: entry.anchor,
  }));

  const pages: Array<{ key: string; icon: string; zh: string; en: string; page: FeatureHit["page"]; keywords: string }> = [
    { key: "page-welcome", icon: "house", zh: "欢迎页", en: "Welcome", page: "welcome", keywords: "home welcome start 首页 欢迎" },
    { key: "page-history", icon: "history", zh: "历史记录", en: "History", page: "history", keywords: "history 历史" },
    { key: "page-extensions", icon: "puzzle", zh: "管理扩展", en: "Extensions", page: "extensions", keywords: "extensions 扩展" },
    { key: "page-about", icon: "info", zh: "关于", en: "About", page: "about", keywords: "about version changelog license 关于 版本 许可" },
  ];
  const pageHits: FeatureHit[] = pages
    .filter((item) => matches(trimmed, item.zh, item.en, item.keywords))
    .map((item) => ({
      key: item.key,
      kind: "page" as const,
      icon: item.icon,
      label: pick(item.zh, item.en),
      badge: pick("页面", "Page"),
      page: item.page,
    }));

  const result =
    trimmed === ""
      ? [...settings, ...pageHits, ...tools].slice(0, 40)
      : [...tools, ...toolSections, ...settings, ...pageHits].slice(0, 40);
  featureResultsCache = { query, lang: currentLang, result };
  return result;
}

/** 取某条命中对应的 locale 名称（预留：命令面板若有工具跳转）。 */
export function hitToolName(toolId: string): string {
  const entry = find(toolId);
  return entry ? displayName(entry) : toolId;
}
