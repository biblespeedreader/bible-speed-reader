import java.util.Properties
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("rust")
}

val tauriProperties = Properties().apply {
    val propFile = file("tauri.properties")
    if (propFile.exists()) {
        propFile.inputStream().use { load(it) }
    }
}

// Which edition (tools/build-release.sh sets BSR_EDITION):
//   english        the English, Hebrew and Greek voices built in (the original app);
//   international  every voice built in, the international ones too (voices-international/);
//   lite           no voices inside: readers add the voices they want as voice packs.
val edition = System.getenv("BSR_EDITION") ?: "english"
val lite = edition == "lite"
// The Lite editions install side by side with the others, under their own id and a discreet name
// (tools/build-release.sh sets BSR_APP_ID and BSR_APP_LABEL for them).
val appId = System.getenv("BSR_APP_ID")?.takeIf { it.isNotBlank() } ?: "org.biblespeedreader.reader"
val appLabel = System.getenv("BSR_APP_LABEL")?.takeIf { it.isNotBlank() } ?: "Bible Speed Reader"

android {
    compileSdk = 37
    namespace = "org.biblespeedreader.reader"
    defaultConfig {
        manifestPlaceholders["usesCleartextTraffic"] = "false"
        applicationId = appId
        manifestPlaceholders["appLabel"] = appLabel
        // Each edition its own icon, so they're told apart on the phone (0.3.19).
        manifestPlaceholders["appIcon"] = when (edition) {
            "international" -> "@mipmap/ic_launcher_intl"
            "lite" -> "@mipmap/ic_launcher_lite"
            else -> "@mipmap/ic_launcher"
        }
        minSdk = 26
        targetSdk = 37
        versionCode = tauriProperties.getProperty("tauri.android.versionCode", "1").toInt()
        versionName = tauriProperties.getProperty("tauri.android.versionName", "1.0")
        buildConfigField("boolean", "LITE", lite.toString())
        buildConfigField("String", "EDITION", "\"$edition\"")
    }
    buildTypes {
        getByName("debug") {
            manifestPlaceholders["usesCleartextTraffic"] = "true"
            isDebuggable = true
            isJniDebuggable = true
            isMinifyEnabled = false
            packaging {
                jniLibs.keepDebugSymbols.add("*/arm64-v8a/*.so")
                jniLibs.keepDebugSymbols.add("*/armeabi-v7a/*.so")
                jniLibs.keepDebugSymbols.add("*/x86/*.so")
                jniLibs.keepDebugSymbols.add("*/x86_64/*.so")
            }
        }
        getByName("release") {
            optimization {
               enable = true
            }
            proguardFiles(
                *fileTree(".") {
                  include("**/*.pro")
                  exclude("build/**")
                }.files.toTypedArray()
            )
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
    buildFeatures {
        buildConfig = true
    }
    // ONNX Runtime for the built-in voices (tools/fetch-onnxruntime.sh android). It must
    // be inside the APK: Android won't run native code from a file the app saved itself.
    sourceSets {
        getByName("main") {
            jniLibs.srcDir("../../../android-native")
            // The built-in voices (tools/fetch-voices.sh): assets/voices/…
            if (!lite) assets.srcDir("../../../voices-bundle")
            if (edition == "international") assets.srcDir("../../../voices-international")
        }
    }
    // Voice files stay uncompressed so the app reads them in place (SystemPlugin.voiceAssets).
    androidResources {
        noCompress += listOf("onnx", "kvx", "json", "txt")  // txt: the Mandarin pronunciation data (zh-g2p.txt)
    }
    // Native libraries compressed in the APK (smaller download; unpacked when installed).
    packaging {
        jniLibs.useLegacyPackaging = true
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_1_8
    }
}

rust {
    rootDirRel = "../../../"
}

dependencies {
    implementation("androidx.webkit:webkit:1.18.0")
    implementation("androidx.appcompat:appcompat:1.8.0")
    implementation("androidx.activity:activity-ktx:1.13.0")
    implementation("com.google.android.material:material:1.12.0")
    implementation("androidx.lifecycle:lifecycle-process:2.11.1")
    testImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test.ext:junit:1.1.4")
    androidTestImplementation("androidx.test.espresso:espresso-core:3.5.0")
}

apply(from = file("tauri.build.gradle.kts"))
