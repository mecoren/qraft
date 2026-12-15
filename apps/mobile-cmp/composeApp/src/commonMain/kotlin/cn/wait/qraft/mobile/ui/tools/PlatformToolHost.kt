package cn.wait.qraft.mobile.ui.tools

import androidx.compose.runtime.Composable
import cn.wait.qraft.mobile.core.Strings

/**
 * 平台能力工具入口（文件、图像、PDF、Office、视频）。
 * 返回 true 表示已由平台实现接管渲染，工具页不再套通用滚动容器。
 */
@Composable
expect fun PlatformToolHost(toolId: String, strings: Strings): Boolean
