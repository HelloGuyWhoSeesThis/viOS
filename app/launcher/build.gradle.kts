import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// Optional project debug keystore, passed by CI as -Pvios.keystore=... so every build is
// signed with the same key and updates install in place (the runner's own debug key is
// regenerated per run and cannot update an installed build).
val viosKeystore = providers.gradleProperty("vios.keystore").orNull
val viosKeystorePassword = providers.gradleProperty("vios.keystorePassword").orNull
val viosKeyAlias = providers.gradleProperty("vios.keyAlias").orNull ?: "vios"

android {
    namespace = "com.vios.launcher"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.vios.launcher"
        minSdk = 29
        targetSdk = 36
        versionCode = 11
        versionName = "0.6.3-a8"

        ndk {
            abiFilters += "arm64-v8a"
        }
    }

    buildFeatures {
        buildConfig = true
    }

    signingConfigs {
        if (viosKeystore != null) {
            create("viosDebug") {
                storeFile = file(viosKeystore)
                storePassword = viosKeystorePassword
                keyAlias = viosKeyAlias
                keyPassword = viosKeystorePassword
            }
        }
    }

    buildTypes {
        debug {
            if (viosKeystore != null) {
                signingConfig = signingConfigs.getByName("viosDebug")
            }
        }
        release {
            isMinifyEnabled = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    packaging {
        jniLibs {
            // libviosd.so is an executable, not a shared library the loader opens:
            // it has to be extracted to nativeLibraryDir as a real file to be exec'd.
            useLegacyPackaging = true
            keepDebugSymbols += "**/libviosd.so"
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}
