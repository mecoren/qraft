package cn.wait.qraft.mobile.core.engines

import java.math.BigInteger

actual fun convertRadixDigits(digits: String, from: Int, to: Int): String =
    BigInteger(digits, from).toString(to).uppercase()
