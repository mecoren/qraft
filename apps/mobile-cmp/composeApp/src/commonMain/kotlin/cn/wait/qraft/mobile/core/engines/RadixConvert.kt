package cn.wait.qraft.mobile.core.engines

/**
 * 任意精度进制转换平台入口：输入已校验为 [from] 进制数字串（不含符号/前缀）。
 * Android/JVM 实现走 `BigInteger`，大数转换由 O(n²) 字符级运算降为库内最优算法。
 */
expect fun convertRadixDigits(digits: String, from: Int, to: Int): String
