package cn.wait.qraft.mobile.ui.tools

import androidx.compose.runtime.Composable
import cn.wait.qraft.mobile.core.Strings

@Composable
actual fun PlatformToolHost(toolId: String, strings: Strings): Boolean {
    when (toolId) {
        "qrcode_tool" -> {
            QrToolScreenImpl(strings)
            return true
        }
        "image_converter" -> {
            ImageConverterToolScreenImpl(strings)
            return true
        }
        "png_compressor" -> {
            PngCompressorToolScreenImpl(strings)
            return true
        }
        "image_metadata" -> {
            ImageMetadataToolScreenImpl(strings)
            return true
        }
        "color_blindness_simulator" -> {
            ColorBlindnessToolScreenImpl(strings)
            return true
        }
        "text_editor" -> {
            TextEditorToolScreenImpl(strings)
            return true
        }
        "folder_analyzer" -> {
            FolderAnalyzerToolScreenImpl(strings)
            return true
        }
        "pdf_editor" -> {
            PdfViewerToolScreenImpl(strings)
            return true
        }
        "office_editor" -> {
            OfficeToolScreenImpl(strings)
            return true
        }
        "video_to_gif" -> {
            VideoToGifToolScreenImpl(strings)
            return true
        }
    }
    return false
}
