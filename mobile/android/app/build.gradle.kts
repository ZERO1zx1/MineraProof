import java.net.URI
import java.util.Base64

plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}


val releaseCredentials = listOf(
    "ANDROID_RELEASE_STORE_FILE",
    "ANDROID_RELEASE_STORE_PASSWORD",
    "ANDROID_RELEASE_KEY_ALIAS",
    "ANDROID_RELEASE_KEY_PASSWORD",
).associateWith { providers.environmentVariable(it).orNull }
val hasReleaseCredentials = releaseCredentials.values.all { !it.isNullOrBlank() }

fun validateReleaseApiOrigin() {
    val encoded = providers.gradleProperty("dart-defines").orNull.orEmpty()
    val values = encoded.split(',').filter { it.isNotEmpty() }.map {
        Base64.getDecoder().decode(it).toString(Charsets.UTF_8)
    }.filter { it.startsWith("API_BASE_URL=") }
    check(values.size == 1) { "Pass exactly one --dart-define=API_BASE_URL=https://<api-host>" }
    val url = URI(values.single().substringAfter('='))
    val host = url.host?.lowercase()?.trim('[', ']')?.trimEnd('.')
    check(
        url.scheme == "https" && !host.isNullOrEmpty() &&
            url.rawUserInfo == null && url.rawQuery == null && url.rawFragment == null &&
            url.rawPath in listOf("", "/") && (url.port == -1 || url.port in 1..65535) &&
            host !in listOf("localhost", "::1", "0.0.0.0", "10.0.2.2") &&
            !host.endsWith(".localhost") && !host.startsWith("127.")
    ) { "API_BASE_URL must be a phone-reachable HTTPS origin" }
}

android {
    namespace = "mn.mineraproof.mineraproof_mobile"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        applicationId = "mn.mineraproof.mineraproof_mobile"
        // You can update the following values to match your application needs.
        // For more information, see: https://flutter.dev/to/review-gradle-config.
        minSdk = 28
        targetSdk = flutter.targetSdkVersion
        // Uses the version code from pubspec.yaml. When using split APKs, 1000 * ABI_VERSION
        // is added automatically by Flutter. (https://developer.android.com/studio/build/configure-apk-splits#configure-APK-versions)
        // You can force using the value of versionCode by specifying the `-P force-version-code-ignoring-abi=true`
        // flag during build.
        versionCode = flutter.versionCode
        versionName = flutter.versionName
    }

    signingConfigs {
        if (hasReleaseCredentials) {
            create("mineraRelease") {
                storeFile = file(releaseCredentials.getValue("ANDROID_RELEASE_STORE_FILE")!!)
                storePassword = releaseCredentials.getValue("ANDROID_RELEASE_STORE_PASSWORD")
                keyAlias = releaseCredentials.getValue("ANDROID_RELEASE_KEY_ALIAS")
                keyPassword = releaseCredentials.getValue("ANDROID_RELEASE_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            if (hasReleaseCredentials) {
                signingConfig = signingConfigs.getByName("mineraRelease")
            }
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

flutter {
    source = "../.."
}



val validateMineraReleaseConfig by tasks.registering {
    doLast {
        check(hasReleaseCredentials) {
            "Release signing requires ANDROID_RELEASE_STORE_FILE, ANDROID_RELEASE_STORE_PASSWORD, " +
                "ANDROID_RELEASE_KEY_ALIAS and ANDROID_RELEASE_KEY_PASSWORD. Use a debug build for local testing."
        }
        check(file(releaseCredentials.getValue("ANDROID_RELEASE_STORE_FILE")!!).isFile) {
            "Release keystore file does not exist"
        }
        validateReleaseApiOrigin()
    }
}

tasks.matching { it.name == "preReleaseBuild" }.configureEach {
    dependsOn(validateMineraReleaseConfig)
}
