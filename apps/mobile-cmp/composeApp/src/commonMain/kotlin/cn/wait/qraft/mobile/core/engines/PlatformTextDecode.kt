package cn.wait.qraft.mobile.core.engines

/** 按 BOM → 严格 UTF-8 → GBK → 有损兜底顺序解码文本，返回文本与编码标签。 */
expect fun decodeTextBestEffort(bytes: ByteArray): Pair<String, String>
