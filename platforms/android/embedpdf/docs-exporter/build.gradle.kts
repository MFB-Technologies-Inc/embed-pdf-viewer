plugins {
    alias(libs.plugins.kotlin.jvm)
}

dependencies {
    compileOnly("org.jetbrains.dokka:dokka-core:" + libs.versions.dokka.get())
    compileOnly("org.jetbrains.dokka:dokka-base:" + libs.versions.dokka.get())
    compileOnly("org.jetbrains.dokka:analysis-kotlin-symbols:" + libs.versions.dokka.get())
    implementation(libs.kotlinx.serialization.json)
}
