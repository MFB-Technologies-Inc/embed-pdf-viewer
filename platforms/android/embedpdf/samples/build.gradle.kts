// The documentation samples, never published: the code the API reference
// shows through `@sample` and the guides copy from their `// region` blocks,
// in package `com.embedpdf.samples`. They compile against the published
// modules, so a sample that drifts from the API fails the build
// (`platforms/android/docs.sh` compiles them before Dokka reads them).
// Nothing runs them.
plugins {
    alias(libs.plugins.android.library)
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "com.embedpdf.samples"
    compileSdk = 36

    defaultConfig {
        minSdk = 24
    }

    buildFeatures {
        compose = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

dependencies {
    implementation(project(":embedpdf"))
    implementation(project(":models"))
    implementation(project(":compose"))
    implementation(project(":javascript"))
    implementation(platform(libs.compose.bom))
    // `viewModel()`, `ComponentActivity`, `viewModels` and `lifecycleScope`,
    // which the guides' app code uses and an app adds itself.
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.activity)
    // `setContent`, for the activity in the getting started guide.
    implementation(libs.androidx.activity.compose)
    // The app's own theme and buttons. `:compose` keeps Material 3 out of its API.
    implementation(libs.compose.material3)
}
