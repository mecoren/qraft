# 保留 kotlinx.serialization 生成的序列化器（编辑器草稿持久化）
-keepattributes *Annotation*, InnerClasses
-keep,includedescriptorclasses class cn.wait.qraft.mobile.**$$serializer { *; }
-keepclassmembers class cn.wait.qraft.mobile.** {
    *** Companion;
}
-keepclasseswithmembers class cn.wait.qraft.mobile.** {
    kotlinx.serialization.KSerializer serializer(...);
}
# ZXing 通过反射访问部分实现
-keep class com.google.zxing.** { *; }
-dontwarn com.google.zxing.**

# kotlinx-datetime 0.9 的 JvmTimeZone.toString() 引用 JDK 实现细节，核心库脱糖在 R8 侧仅需忽略该类。
-dontwarn java.time.zone.ZoneRulesProvider
