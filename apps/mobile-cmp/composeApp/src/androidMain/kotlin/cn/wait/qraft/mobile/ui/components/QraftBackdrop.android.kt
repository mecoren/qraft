package cn.wait.qraft.mobile.ui.components

import android.os.Build
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import top.yukonga.miuix.kmp.blur.Backdrop
import top.yukonga.miuix.kmp.blur.BlendColorEntry
import top.yukonga.miuix.kmp.blur.BlurDefaults
import top.yukonga.miuix.kmp.blur.LayerBackdrop
import top.yukonga.miuix.kmp.blur.ProgressiveBlur
import top.yukonga.miuix.kmp.blur.layerBackdrop
import top.yukonga.miuix.kmp.blur.progressiveTextureBlur
import top.yukonga.miuix.kmp.blur.rememberLayerBackdrop
import top.yukonga.miuix.kmp.blur.textureBlur
import top.yukonga.miuix.kmp.glass.GlassTopAppBarDefaults
import top.yukonga.miuix.kmp.material.isRuntimeShaderSupported
import top.yukonga.miuix.kmp.theme.MiuixTheme

@Composable
actual fun rememberQraftBarBackdrop(enabled: Boolean): QraftBarBackdrop? {
    if (!enabled || Build.VERSION.SDK_INT < 33 || !isRuntimeShaderSupported()) return null
    val surface = MiuixTheme.colorScheme.surface
    val layer = rememberLayerBackdrop(onDrawUnderlay = { drawRect(surface) })
    return remember(layer) { AndroidBarBackdrop(layer) }
}

private class AndroidBarBackdrop(private val layer: LayerBackdrop) : QraftBarBackdrop {
    override val rawBackdrop: Backdrop get() = layer

    override fun recordModifier(): Modifier = Modifier.layerBackdrop(layer)

    @Composable
    override fun blurModifier(shape: Shape): Modifier = Modifier.textureBlur(
        backdrop = layer,
        shape = shape,
        blurRadius = 25f,
        colors = BlurDefaults.blurColors(
            blendColors = listOf(BlendColorEntry(MiuixTheme.colorScheme.surface.copy(alpha = 0.8f))),
        ),
    )

    @Composable
    override fun progressiveBlurModifier(shape: Shape): Modifier {
        val surface = MiuixTheme.colorScheme.surface
        val scrim = remember(surface) {
            Brush.verticalGradient(
                0f to surface.copy(alpha = 0.56f),
                0.25f to surface.copy(alpha = 0.48f),
                0.5f to surface.copy(alpha = 0.34f),
                0.75f to surface.copy(alpha = 0.16f),
                0.9f to surface.copy(alpha = 0.05f),
                1f to Color.Transparent,
            )
        }
        return Modifier.progressiveTextureBlur(
            backdrop = layer,
            shape = shape,
            blurRadius = GlassTopAppBarDefaults.ProgressiveBlurRadius.value,
            gradient = ProgressiveBlur.Top.copy(curve = 0.6f),
        ).drawWithContent {
            drawContent()
            drawRect(brush = scrim)
        }
    }
}
