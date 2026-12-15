package cn.wait.qraft.mobile.core

import androidx.compose.runtime.compositionLocalOf

/**
 * 极简双语层：zh-CN 为源语言，en-US 必须成对提供。
 * 工具目录的双语字段在 `ToolSpec` 内，界面 chrome 与工具内标签走 [L]。
 */
class Strings(val language: AppLanguage) {
    fun t(zh: String, en: String): String = if (language == AppLanguage.En) en else zh
}

val LocalStrings = compositionLocalOf { Strings(AppLanguage.Zh) }

fun L(zh: String, en: String): String = zh

fun Strings.label(category: ToolCategory): String =
    if (language == AppLanguage.En) category.label.en else category.label.zh

fun ToolSpec.name(language: AppLanguage): String =
    if (language == AppLanguage.En) name.en else name.zh

fun ToolSpec.description(language: AppLanguage): String =
    if (language == AppLanguage.En) description.en else description.zh
