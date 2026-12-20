import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import java.nio.file.Files
import java.util.Properties

plugins {
    alias(libs.plugins.kotlin.multiplatform)
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.compose)
    alias(libs.plugins.kotlin.serialization)
}

kotlin {
    androidTarget {
        compilerOptions {
            jvmTarget.set(JvmTarget.JVM_17)
        }
    }

    sourceSets {
        commonMain.dependencies {
            implementation(compose.runtime)
            implementation(compose.foundation)
            implementation(compose.animation)
            implementation(compose.ui)
            implementation(libs.miuix.ui)
            implementation(libs.miuix.icons.symbol)
            implementation(libs.miuix.blur)
            implementation(libs.miuix.glass)
            implementation(libs.miuix.material)
            implementation(libs.miuix.preference)
            implementation(libs.kotlinx.coroutines.core)
            implementation(libs.kotlinx.serialization.json)
            implementation(libs.kotlinx.datetime)
            implementation(libs.okio)
        }
        androidMain.dependencies {
            implementation(libs.androidx.activity.compose)
            implementation(libs.androidx.core.ktx)
            implementation(libs.bouncycastle)
            implementation(libs.bouncycastle.pkix)
            implementation(libs.zxing.core)
            // PDF 功能库（非 UI）；旧版 BouncyCastle 由文件末尾 configurations 排除，统一使用 1.87。
            implementation(libs.pdfbox.android)
            implementation(libs.documentfile)
            implementation(libs.kotlinx.coroutines.android)
        }
        commonTest.dependencies {
            implementation(kotlin("test"))
            implementation(libs.kotlinx.coroutines.test)
        }
        androidUnitTest.dependencies {
            implementation(kotlin("test-junit"))
            implementation(libs.junit)
        }
    }
}

dependencies {
    // kotlinx-datetime 0.9 在 JVM/Android 侧依赖 java.time，minSdk 24 需要核心库脱糖。
    add("coreLibraryDesugaring", libs.desugar.jdk.libs)
}

// PDFBox-Android 传递依赖旧版 BouncyCastle（jdk15to18），与项目 1.87（jdk18on）类冲突。
configurations.all {
    exclude(group = "org.bouncycastle", module = "bcprov-jdk15to18")
    exclude(group = "org.bouncycastle", module = "bcpkix-jdk15to18")
    exclude(group = "org.bouncycastle", module = "bcutil-jdk15to18")
}

// JVM 单测没有 Android AssetManager：将 PDFBox AAR 的 assets 解压到单测资源目录，
// 让 Standard14Fonts 走 classpath 回退路径加载 AFM/CMap，与真机行为保持一致。
val pdfboxTestResources = layout.buildDirectory.dir("generated/pdfboxTestResources")
val extractPdfBoxTestResources = tasks.register<Copy>("extractPdfBoxTestResources") {
    val dep = dependencies.create("com.tom-roush:pdfbox-android:${libs.versions.pdfboxAndroid.get()}") as org.gradle.api.artifacts.ExternalModuleDependency
    dep.isTransitive = false
    val aar = configurations.detachedConfiguration(dep).singleFile
    from(zipTree(aar)) {
        include("assets/**")
        eachFile {
            relativePath = org.gradle.api.file.RelativePath(true, *relativePath.segments.drop(1).toTypedArray())
        }
        includeEmptyDirs = false
    }
    into(pdfboxTestResources)
}
tasks.matching { it.name.contains("UnitTest") && (it.name.contains("JavaRes") || it.name.contains("Resources")) }
    .configureEach { dependsOn(extractPdfBoxTestResources) }
tasks.withType<Test>().configureEach {
    dependsOn(extractPdfBoxTestResources)
}

android {
    namespace = "cn.wait.qraft.mobile"
    compileSdkVersion("android-37.2")

    val versionProps = Properties().apply {
        rootProject.file("version.properties").inputStream().use { load(it) }
    }

    defaultConfig {
        applicationId = "cn.wait.qraft.mobile"
        minSdk = 24
        targetSdk = 37
        versionCode = versionProps.getProperty("versionCode").toInt()
        versionName = versionProps.getProperty("versionName")
    }

    val keystorePropsFile = rootProject.file("keystore.properties")
    if (keystorePropsFile.exists()) {
        val keystoreProps = Properties().apply { keystorePropsFile.inputStream().use { load(it) } }
        signingConfigs {
            create("release") {
                storeFile = rootProject.file(keystoreProps.getProperty("storeFile"))
                storePassword = keystoreProps.getProperty("storePassword")
                keyAlias = keystoreProps.getProperty("keyAlias")
                keyPassword = keystoreProps.getProperty("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
            if (keystorePropsFile.exists()) {
                signingConfig = signingConfigs.getByName("release")
            }
        }
    }

    // 多 ABI 分包仅在 -Pqraft.abiSplits=true 时启用（release.sh 先构建分 ABI APK）；
    // ABI splits 与 AAB 互斥，bundleRelease 使用默认关闭分包的配置单独构建。
    if (providers.gradleProperty("qraft.abiSplits").orNull == "true") {
        splits {
            abi {
                isEnable = true
                reset()
                include("armeabi-v7a", "arm64-v8a", "x86", "x86_64")
                isUniversalApk = true
            }
        }
    }

    compileOptions {
        isCoreLibraryDesugaringEnabled = true
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    testOptions {
        unitTests.isReturnDefaultValues = true
        unitTests.all { test ->
            test.dependsOn(extractPdfBoxTestResources)
            test.classpath += files(pdfboxTestResources)
        }
    }

    packaging {
        resources.excludes += "/META-INF/{AL2.0,LGPL2.1}"
        resources.excludes += "/META-INF/LICENSE.md"
        resources.excludes += "/META-INF/LICENSE.html"
        resources.excludes += "/META-INF/NOTICE.md"
        resources.excludes += "/META-INF/NOTICE.html"
        resources.excludes += "/META-INF/versions/**"
    }
}
