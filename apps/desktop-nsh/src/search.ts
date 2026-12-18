//! 全局搜索「功能模式」索引：工具 / 设置分区与字段 / 页面。
//!
//! 纯索引，不含状态；结果中的 run 由调用方注入（弹层组件负责关闭浮层并跳转）。

import {
  categoryById,
  displayCategoryLabel,
  displayDescription,
  displayName,
  find,
  search as catalogSearch,
} from "./catalog";
import { pick, t } from "./i18n";

export interface FeatureHit {
  key: string;
  kind: "tool" | "setting" | "page";
  icon: string;
  label: string;
  description?: string;
  badge?: string;
  toolId?: string;
  settingsSection?: string;
  page?: "welcome" | "history" | "extensions" | "about";
}

interface SettingEntry {
  key: string;
  section: string;
  icon: string;
  labelKey: string;
  keywords: string;
  descriptionZh?: string;
  descriptionEn?: string;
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
  },
  {
    key: "setting-font",
    section: "font",
    icon: "type",
    labelKey: "settings.font_title",
    keywords: "font family size weight mono 字体 字号 字重",
    descriptionZh: "界面 / 代码字体、字号与字重",
    descriptionEn: "UI and mono fonts, size and weight",
  },
  {
    key: "setting-general",
    section: "general",
    icon: "sliders",
    labelKey: "settings.general_title",
    keywords: "general history language smart detect 通用 历史 语言 智能检测",
    descriptionZh: "历史上限、清空确认、语言与剪贴板智能检测",
    descriptionEn: "History limit, clear confirmation, language and clipboard smart detection",
  },
  {
    key: "setting-tools",
    section: "tools",
    icon: "wand",
    labelKey: "settings.tools_title",
    keywords: "tools editor json formatter indent 工具设置 编辑器 JSON 缩进",
    descriptionZh: "编辑器展示 / 命名风格 / JSON 缩进",
    descriptionEn: "Editor display, naming conventions and JSON indent",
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
  {
    key: "setting-language",
    section: "general",
    icon: "languages",
    labelKey: "settings.language_label",
    keywords: "language chinese english locale 语言 简体中文 English",
    descriptionZh: "简体中文 / English",
    descriptionEn: "Simplified Chinese / English",
  },
  {
    key: "setting-font-ui",
    section: "font",
    icon: "type",
    labelKey: "settings.font_ui_label",
    keywords: "ui font family 界面字体",
    descriptionZh: "界面字体族",
    descriptionEn: "UI font family",
  },
  {
    key: "setting-font-mono",
    section: "font",
    icon: "type",
    labelKey: "settings.font_mono_label",
    keywords: "mono code font 代码字体 等宽",
    descriptionZh: "代码 / 等宽字体族",
    descriptionEn: "Code / monospace font family",
  },
  {
    key: "setting-font-size",
    section: "font",
    icon: "type",
    labelKey: "settings.font_size_label",
    keywords: "font size scale 字号 缩放",
    descriptionZh: "界面字号档位",
    descriptionEn: "Interface font size level",
  },
  {
    key: "setting-font-weight",
    section: "font",
    icon: "type",
    labelKey: "settings.font_weight_label",
    keywords: "font weight bold 字重 粗体",
    descriptionZh: "界面字重档位",
    descriptionEn: "Interface font weight level",
  },
  {
    key: "setting-accent",
    section: "theme",
    icon: "palette",
    labelKey: "settings.accent_label",
    keywords: "accent color 强调色 主色",
    descriptionZh: "自定义强调色",
    descriptionEn: "Custom accent color",
  },
  {
    key: "setting-max-history",
    section: "general",
    icon: "history",
    labelKey: "settings.max_history",
    keywords: "max history 历史数量 上限",
    descriptionZh: "历史记录保存条数",
    descriptionEn: "Maximum history entries",
  },
  {
    key: "setting-smart-detect",
    section: "general",
    icon: "sparkles",
    labelKey: "settings.smart_detect",
    keywords: "clipboard smart detect 剪贴板 智能检测",
    descriptionZh: "自动识别剪贴板内容并建议工具",
    descriptionEn: "Detect clipboard content and suggest tools",
  },
  {
    key: "setting-json-indent",
    section: "tools",
    icon: "braces",
    labelKey: "settings.json_indent",
    keywords: "json indent tabs 缩进",
    descriptionZh: "JSON 格式化器默认缩进",
    descriptionEn: "Default JSON formatter indent",
  },
];

function matches(query: string, ...texts: Array<string | undefined>): boolean {
  if (!query) return true;
  const haystack = texts.filter(Boolean).join(" ").toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter((token) => token.length > 0)
    .every((token) => haystack.includes(token));
}

/** 功能搜索结果：设置字段 → 工具 → 页面（带查询时按匹配过滤）。 */
export function featureResults(query: string): FeatureHit[] {
  const trimmed = query.trim();
  const settings: FeatureHit[] = SETTING_ENTRIES.filter((entry) =>
    matches(trimmed, t(entry.labelKey), entry.keywords, entry.descriptionZh, entry.descriptionEn),
  ).map((entry) => ({
    key: entry.key,
    kind: "setting" as const,
    icon: entry.icon,
    label: t(entry.labelKey),
    description: entry.descriptionZh
      ? pick(entry.descriptionZh, entry.descriptionEn ?? entry.descriptionZh)
      : undefined,
    badge: pick("设置", "Settings"),
    settingsSection: entry.section,
  }));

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

  return [...settings, ...pageHits, ...tools].slice(0, 24);
}

/** 取某条命中对应的 locale 名称（预留：命令面板若有工具跳转）。 */
export function hitToolName(toolId: string): string {
  const entry = find(toolId);
  return entry ? displayName(entry) : toolId;
}
