plugins {
    id("com.android.application")
}

android {
    namespace = "io.github.simparkport"
    compileSdk = 34

    defaultConfig {
        applicationId = "io.github.simparkport"
        minSdk = 26
        targetSdk = 34
        versionCode = 3
        versionName = "0.2.1"

        ndk {
            abiFilters += listOf("arm64-v8a")
        }
    }

    signingConfigs {
        getByName("debug") {
            enableV1Signing = true
            enableV2Signing = true
            enableV3Signing = true
        }
        val ksPath = System.getenv("SIMPARK_KEYSTORE_PATH")
        if (!ksPath.isNullOrBlank()) {
            create("release") {
                storeFile = file(ksPath)
                storePassword = System.getenv("SIMPARK_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("SIMPARK_KEY_ALIAS")
                keyPassword = System.getenv("SIMPARK_KEY_PASSWORD")
                enableV1Signing = true
                enableV2Signing = true
                enableV3Signing = true
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            // Use an explicit release keystore when provided, else fall back to debug signing so
            // CI builds can be sideloaded directly.
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    sourceSets {
        getByName("main") {
            jniLibs.srcDirs("src/main/jniLibs")
        }
    }
}
