package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.AppLanguage
import cn.wait.qraft.mobile.core.AppSettings
import cn.wait.qraft.mobile.core.BackNavigationMode
import cn.wait.qraft.mobile.core.HapticMode
import cn.wait.qraft.mobile.core.backNavigationMode
import cn.wait.qraft.mobile.core.engines.Base64Codec
import cn.wait.qraft.mobile.core.engines.Ipv4Calculator
import cn.wait.qraft.mobile.core.engines.JwtEngine
import cn.wait.qraft.mobile.core.engines.ipGeoLanguageParam
import cn.wait.qraft.mobile.core.hapticMode
import cn.wait.qraft.mobile.core.localizeError
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class InteractionAndLocalizationTest {
    @Test
    fun englishErrorLocalizationCoversFixedDynamicAndFallbackMessages() {
        assertEquals("Invalid Base64 length", localizeError("Base64 长度非法", AppLanguage.En))
        assertEquals("Invalid Base64 character: !", localizeError("非法 Base64 字符：!", AppLanguage.En))
        assertEquals(
            "Line 3, column 5: Missing colon",
            localizeError("第 3 行第 5 列：缺少冒号", AppLanguage.En),
        )
        assertEquals(
            "Cron field has no valid values: minute",
            localizeError("Cron 字段没有有效值：minute", AppLanguage.En),
        )
        assertEquals(
            "avg() expects an array of numbers",
            localizeError("avg() 参数必须是数字数组", AppLanguage.En),
        )
        assertEquals(
            "Operation failed: check your input and try again.",
            localizeError("完全没有映射的中文异常", AppLanguage.En),
        )
        assertEquals("invalid query", localizeError("invalid query", AppLanguage.En))
        assertEquals("Base64 长度非法", localizeError("Base64 长度非法", AppLanguage.Zh))
    }

    @Test
    fun realEngineErrorsTranslateToEnglish() {
        val base64 = runCatching { Base64Codec.decode("A") }.exceptionOrNull()!!
        assertEquals("Invalid Base64 length", localizeError(base64.message.orEmpty(), AppLanguage.En))

        val jwt = runCatching { JwtEngine.decode("a.b") }.exceptionOrNull()!!
        assertEquals(
            "JWT must have header.payload.signature segments",
            localizeError(jwt.message.orEmpty(), AppLanguage.En),
        )

        val ipv4 = Ipv4Calculator.calculate("010.1.1.1").exceptionOrNull()!!
        val translated = localizeError(ipv4.message.orEmpty(), AppLanguage.En)
        assertTrue(translated.startsWith("IPv4 octets must not have leading zeros: 010"))
    }

    @Test
    fun everyFixedEngineErrorHasEnglishTranslation() {
        val srcRoot = listOf("src", "../src", "composeApp/src")
            .map(::File)
            .firstOrNull { it.isDirectory }
            ?: error("Cannot locate mobile source root from ${File(".").absolutePath}")
        val literal = Regex("\"([^\"\\n]*[\\u4e00-\\u9fff][^\"\\n]*)\"")
        val missing = mutableListOf<String>()
        srcRoot.walkTopDown()
            .filter { it.isFile && it.extension == "kt" && "androidUnitTest" !in it.invariantSeparatorsPath }
            .forEach { file ->
                file.readLines().forEach { line ->
                    if (!line.contains("require(") && !line.contains("error(") &&
                        !line.contains("IllegalArgumentException") && !line.contains("throw ")
                    ) {
                        return@forEach
                    }
                    literal.findAll(line).forEach { match ->
                        val text = match.groupValues[1]
                        if ('$' in text) return@forEach
                        val translated = localizeError(text, AppLanguage.En)
                        if (translated.any { it in '\u4e00'..'\u9fff' } ||
                            translated.startsWith("Operation failed: check your input")
                        ) {
                            missing += "${file.name}: $text -> $translated"
                        }
                    }
                }
            }
        assertTrue("未翻译的引擎错误：\n${missing.joinToString("\n")}", missing.isEmpty())
    }

    @Test
    fun geoLookupLanguageFollowsInterfaceLanguage() {
        assertEquals("zh-CN", ipGeoLanguageParam(AppLanguage.Zh))
        assertEquals("en", ipGeoLanguageParam(AppLanguage.En))
    }

    @Test
    fun hapticModeHonorsSettingsAndSystemVersion() {
        val defaults = AppSettings()
        assertEquals(HapticMode.System, defaults.hapticMode(33))
        assertEquals(HapticMode.Off, defaults.copy(hapticFeedback = false).hapticMode(33))

        val custom = defaults.copy(customHaptics = true)
        assertEquals(HapticMode.System, custom.hapticMode(25))
        assertEquals(HapticMode.Custom, custom.hapticMode(26))
        assertEquals(HapticMode.Off, custom.copy(hapticFeedback = false).hapticMode(33))
    }

    @Test
    fun backNavigationModeFollowsPredictiveBackSetting() {
        assertEquals(BackNavigationMode.Predictive, backNavigationMode(true))
        assertEquals(BackNavigationMode.Legacy, backNavigationMode(false))
        assertFalse(backNavigationMode(false) == BackNavigationMode.Predictive)
    }
}
