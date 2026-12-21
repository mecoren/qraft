package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.AppLanguage
import cn.wait.qraft.mobile.core.AppSettings
import cn.wait.qraft.mobile.core.BottomBarStyle
import cn.wait.qraft.mobile.core.HapticStrength
import cn.wait.qraft.mobile.core.KeyValueStore
import cn.wait.qraft.mobile.core.PaletteStyleOption
import cn.wait.qraft.mobile.core.QraftState
import cn.wait.qraft.mobile.core.ThemeMode
import cn.wait.qraft.mobile.core.ThemeType
import cn.wait.qraft.mobile.core.TopBarStyle
import cn.wait.qraft.mobile.core.TOOL_CATALOG
import cn.wait.qraft.mobile.core.TOOL_ONLY_CATALOG
import cn.wait.qraft.mobile.core.ToolCategory
import cn.wait.qraft.mobile.core.engines.PdfInspector
import cn.wait.qraft.mobile.core.searchTools
import cn.wait.qraft.mobile.core.toolById
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

private class MemoryStore(initial: Map<String, String> = emptyMap()) : KeyValueStore {
    val data = initial.toMutableMap()
    override fun getString(key: String): String? = data[key]
    override fun putString(key: String, value: String?) {
        if (value == null) data.remove(key) else data[key] = value
    }
}

class CatalogTest {
    @Test
    fun catalogMatchesDesktopContractAndHasNoPlaceholderGlyphs() {
        assertEquals(46, TOOL_ONLY_CATALOG.size)
        assertEquals(48, TOOL_CATALOG.size)
        assertEquals(TOOL_CATALOG.size, TOOL_CATALOG.map { it.id }.toSet().size)
        assertEquals(ToolCategory.entries.toSet(), TOOL_CATALOG.map { it.category }.toSet())
        TOOL_CATALOG.forEach { tool ->
            assertTrue(tool.name.zh.isNotBlank() && tool.name.en.isNotBlank())
            assertTrue(tool.description.zh.isNotBlank() && tool.description.en.isNotBlank())
            assertFalse("HTML entity leaked into glyph: ${tool.id}", tool.glyph.contains("&lt;"))
        }
        assertNotNull(toolById("settings"))
        assertNotNull(toolById("extensions"))
        assertTrue(toolById("settings")!!.isSpecial)
    }

    @Test
    fun searchFindsEnglishAndChineseKeywords() {
        val results = searchTools("html", AppLanguage.En)
        assertTrue(results.any { it.id == "html_codec" })
        assertTrue(searchTools("二维码", AppLanguage.En).any { it.id == "qrcode_tool" })
        assertTrue(searchTools("totp", AppLanguage.Zh).any { it.id == "otp_generator" })
        assertTrue(searchTools("", AppLanguage.Zh).size == TOOL_CATALOG.size)
    }
}

class QraftStateTest {
    @Test
    fun persistedFavoritesAndRecentsDropUnknownAndSpecialIds() {
        val store = MemoryStore(
            mapOf(
                "favorites" to "base64_codec, unknown_tool, settings, json_formatter, , json_formatter",
                "recents" to "base64_codec,json_formatter,base64_codec,settings,missing",
            ),
        )
        val state = QraftState(store)
        assertEquals(setOf("base64_codec", "json_formatter"), state.favorites)
        assertEquals(listOf("base64_codec", "json_formatter"), state.recents)
    }

    @Test
    fun missingKeysUseDefaultFavoritesAndEmptyRecents() {
        val state = QraftState(MemoryStore())
        assertEquals(setOf("base64_codec", "json_formatter", "hash_calculator", "qrcode_tool"), state.favorites)
        assertTrue(state.recents.isEmpty())
        assertEquals("", state.query)
        assertEquals(ToolCategory.Encoder, ToolCategory.entries.first())
    }

    @Test
    fun favoriteTogglePersistsAndIgnoresSpecialOrUnknownTools() {
        val store = MemoryStore()
        val state = QraftState(store)
        state.toggleFavorite("json_formatter")
        assertFalse("json_formatter" in state.favorites)
        state.toggleFavorite("json_formatter")
        assertTrue("json_formatter" in state.favorites)
        state.toggleFavorite("settings")
        state.toggleFavorite("does_not_exist")
        assertFalse("settings" in state.favorites)
        assertEquals(state.favorites, store.getString("favorites")!!.split(",").toSet())
    }

    @Test
    fun openToolTracksRecentsDedupesCapsAndBackStack() {
        val store = MemoryStore()
        val state = QraftState(store)
        val ids = TOOL_ONLY_CATALOG.map { it.id }
        ids.take(14).forEach { id -> state.openTool(id) }
        assertEquals(12, state.recents.size)
        assertEquals(ids[13], state.recents.first())
        state.openTool(ids[0])
        assertEquals(ids[0], state.recents.first())
        assertEquals(12, state.recents.size)
        assertEquals(1, state.recents.count { it == ids[0] })
        assertTrue(state.current is cn.wait.qraft.mobile.core.Screen.Tool)
        assertTrue(state.back())
        assertTrue(state.current is cn.wait.qraft.mobile.core.Screen.Tool)
        state.home()
        assertEquals(cn.wait.qraft.mobile.core.Screen.Home, state.current)
        assertFalse(state.back())
        state.openTool("settings")
        assertEquals(cn.wait.qraft.mobile.core.Screen.Home, state.current)
    }

    @Test
    fun settingsRoundTripThroughStore() {
        val store = MemoryStore()
        val state = QraftState(store)
        state.updateSettings { it.copy(themeMode = ThemeMode.Dark, language = AppLanguage.En) }
        val reloaded = QraftState(store)
        assertEquals(ThemeMode.Dark, reloaded.settings.themeMode)
        assertEquals(AppLanguage.En, reloaded.settings.language)
        reloaded.clearRecents()
        reloaded.resetFavorites()
        assertEquals("", store.getString("recents"))
        assertEquals("base64_codec,json_formatter,hash_calculator,qrcode_tool".split(",").toSet(), reloaded.favorites)
    }

    @Test
    fun appearanceSettingsRoundTripAndLegacyDynamicColorCompat() {
        val store = MemoryStore()
        val state = QraftState(store)
        state.updateSettings {
            it.copy(
                materialYou = true,
                themeType = ThemeType.Custom,
                customSeedColor = "12ABEF",
                paletteStyle = 3,
                pureBlack = true,
                dimImages = false,
                blurBars = true,
                fontScale = 1.2f,
                contentScale = 0.9f,
                predictiveBack = false,
                hapticFeedback = false,
                customHaptics = true,
                hapticStrength = HapticStrength.Strong,
                reverseHapticEffects = true,
                topBarStyle = TopBarStyle.Classic,
                bottomBarStyle = BottomBarStyle.Floating,
            )
        }
        val reloaded = QraftState(store)
        assertTrue(reloaded.settings.materialYou)
        assertEquals(ThemeType.Custom, reloaded.settings.themeType)
        assertEquals("12ABEF", reloaded.settings.customSeedColor)
        assertEquals(3, reloaded.settings.paletteStyle)
        assertTrue(reloaded.settings.pureBlack)
        assertFalse(reloaded.settings.dimImages)
        assertTrue(reloaded.settings.blurBars)
        assertEquals(1.2f, reloaded.settings.fontScale)
        assertEquals(0.9f, reloaded.settings.contentScale)
        assertFalse(reloaded.settings.predictiveBack)
        assertFalse(reloaded.settings.hapticFeedback)
        assertTrue(reloaded.settings.customHaptics)
        assertEquals(HapticStrength.Strong, reloaded.settings.hapticStrength)
        assertTrue(reloaded.settings.reverseHapticEffects)
        assertEquals(TopBarStyle.Classic, reloaded.settings.topBarStyle)
        assertEquals(BottomBarStyle.Floating, reloaded.settings.bottomBarStyle)

        val defaults = QraftState(MemoryStore()).settings
        assertFalse(defaults.materialYou)
        assertTrue(defaults.blurBars)
        assertTrue(defaults.dimImages)
        assertTrue(defaults.predictiveBack)
        assertTrue(defaults.hapticFeedback)
        assertFalse(defaults.customHaptics)
        assertEquals(HapticStrength.Medium, defaults.hapticStrength)
        assertEquals(1f, defaults.fontScale)
        assertEquals(1f, defaults.contentScale)
        assertEquals(TopBarStyle.Os4, defaults.topBarStyle)
        assertEquals(BottomBarStyle.Os4, defaults.bottomBarStyle)

        val legacy = QraftState(MemoryStore(mapOf("settings.dynamicColor" to "true")))
        assertTrue(legacy.settings.materialYou)
        val invalidSeed = QraftState(MemoryStore(mapOf("settings.customSeedColor" to "#zzz")))
        assertEquals("", invalidSeed.settings.customSeedColor)
    }

    @Test
    fun legacyBlurDefaultMigratesOnceThenRespectsUserChoice() {
        val store = MemoryStore(mapOf("settings.blurBars" to "false"))
        val upgraded = QraftState(store)
        assertTrue(upgraded.settings.blurBars)

        upgraded.updateSettings { it.copy(blurBars = false) }
        assertFalse(QraftState(store).settings.blurBars)
    }

    @Test
    fun invalidSettingsClampAndFallBackWithoutCrashing() {
        val hostile = QraftState(
            MemoryStore(
                mapOf(
                    "settings.theme" to "Neon",
                    "settings.language" to "Klingon",
                    "settings.themeType" to "Glass",
                    "settings.paletteStyle" to "99",
                    "settings.pureBlack" to "maybe",
                    "settings.fontScale" to "9.5",
                    "settings.contentScale" to "0.1",
                    "settings.hapticStrength" to "Extreme",
                    "settings.topBarStyle" to "Broken",
                    "settings.bottomBarStyle" to "Broken",
                ),
            ),
        ).settings
        assertEquals(ThemeMode.System, hostile.themeMode)
        assertEquals(AppLanguage.Zh, hostile.language)
        assertEquals(ThemeType.Default, hostile.themeType)
        assertEquals(PaletteStyleOption.entries.lastIndex, hostile.paletteStyle)
        assertFalse(hostile.pureBlack)
        assertEquals(AppSettings.MAX_SCALE, hostile.fontScale)
        assertEquals(AppSettings.MIN_SCALE, hostile.contentScale)
        assertEquals(HapticStrength.Medium, hostile.hapticStrength)
        assertEquals(TopBarStyle.Os4, hostile.topBarStyle)
        assertEquals(BottomBarStyle.Os4, hostile.bottomBarStyle)

        val negativePalette = QraftState(MemoryStore(mapOf("settings.paletteStyle" to "-3"))).settings
        assertEquals(0, negativePalette.paletteStyle)
        val invalidScale = QraftState(MemoryStore(mapOf("settings.fontScale" to "NaN"))).settings
        assertEquals(1f, invalidScale.fontScale)
    }

    @Test
    fun legacyDynamicColorOnlyAppliesWhenNewKeyIsMissing() {
        val legacyOnly = QraftState(MemoryStore(mapOf("settings.dynamicColor" to "true")))
        assertTrue(legacyOnly.settings.materialYou)

        val explicitNew = QraftState(
            MemoryStore(
                mapOf(
                    "settings.dynamicColor" to "true",
                    "settings.materialYou" to "false",
                ),
            ),
        )
        assertFalse(explicitNew.settings.materialYou)
    }

    @Test
    fun everyAppearanceEnumRoundTripsThroughPersistence() {
        val store = MemoryStore()
        val state = QraftState(store)
        ThemeType.entries.forEach { type ->
            state.updateSettings { it.copy(themeType = type) }
            assertEquals(type, QraftState(store).settings.themeType)
        }
        TopBarStyle.entries.forEach { style ->
            state.updateSettings { it.copy(topBarStyle = style) }
            assertEquals(style, QraftState(store).settings.topBarStyle)
        }
        BottomBarStyle.entries.forEach { style ->
            state.updateSettings { it.copy(bottomBarStyle = style) }
            assertEquals(style, QraftState(store).settings.bottomBarStyle)
        }
        HapticStrength.entries.forEach { strength ->
            state.updateSettings { it.copy(hapticStrength = strength) }
            assertEquals(strength, QraftState(store).settings.hapticStrength)
        }
    }
}

class PdfInspectorTest {
    private fun samplePdf(encrypted: Boolean = false): ByteArray = buildString {
        append("%PDF-1.7\n")
        append("1 0 obj\n<< /Type /Catalog /Pages 2 0 R")
        if (encrypted) append(" /Encrypt 9 0 R")
        append(" /AcroForm 4 0 R >>\nendobj\n")
        append("2 0 obj\n<< /Type /Pages /Count 2 /Kids [3 0 R 7 0 R] >>\nendobj\n")
        append("3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] >>\nendobj\n")
        append("4 0 obj\n<< /Fields [5 0 R 6 0 R 8 0 R] >>\nendobj\n")
        append("5 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Tx /T (full_name) /V (Qraft \\(Mobile\\)) >>\nendobj\n")
        append("6 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Btn /T <FEFF4E2D6587> /V /Yes /Ff 1 >>\nendobj\n")
        append("7 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] >>\nendobj\n")
        append("8 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Ch /T (country) /V (CN) >>\nendobj\n")
        append("trailer\n<< /Root 1 0 R >>\n%%EOF\n")
    }.encodeToByteArray()

    @Test
    fun inspectsHeaderPagesAndFormFields() {
        val info = PdfInspector.inspect(samplePdf()).getOrThrow()
        assertEquals("1.7", info.version)
        assertFalse(info.encrypted)
        assertEquals(2, info.pageCount)
        assertTrue(info.hasAcroForm)
        assertEquals(3, info.formFields.size)
        val name = info.formFields.first { it.name == "full_name" }
        assertEquals("Text", name.type)
        assertEquals("Qraft (Mobile)", name.value)
        assertFalse(name.readOnly)
        val chinese = info.formFields.first { it.name == "中文" }
        assertEquals("Button", chinese.type)
        assertEquals("Yes", chinese.value)
        assertTrue(chinese.readOnly)
        assertEquals("Choice", info.formFields.first { it.name == "country" }.type)
    }

    @Test
    fun detectsEncryptionAndRejectsNonPdf() {
        val encrypted = PdfInspector.inspect(samplePdf(encrypted = true)).getOrThrow()
        assertTrue(encrypted.encrypted)
        val failure = PdfInspector.inspect("not a pdf".encodeToByteArray())
        assertTrue(failure.isFailure)
        assertTrue(failure.exceptionOrNull()?.message?.contains("PDF") == true)
        assertNull(PdfInspector.inspect(ByteArray(0)).getOrNull())
    }
}
