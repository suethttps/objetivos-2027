plugins {
    alias(libs.plugins.android)
    alias(libs.plugins.compose)
}

android {
    namespace = "objetivos.app"
    compileSdk { version = release(37) { minorApiLevel = 2 } }
    buildToolsVersion = "36.1.0"

    defaultConfig {
        applicationId = "app.objetivos2027"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
        testInstrumentationRunner = "objetivos.app.Executor"
        // no emulador, 10.0.2.2 é o computador
        val api = providers.environmentVariable("OBJETIVOS_API").getOrElse("http://10.0.2.2:8080")
        buildConfigField("String", "API", "\"$api\"")
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    testOptions { animationsDisabled = true }
    lint {
        warningsAsErrors = true
        // versões novas são assunto de uma atualização, não de cada mudança
        disable += setOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion", "OldTargetApi")
    }
}

/** Leva os desenhos dos meses, comuns aos apps, para dentro do app. */
abstract class CopiarFolhas : DefaultTask() {
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val origem: RegularFileProperty

    @get:OutputDirectory
    abstract val destino: DirectoryProperty

    @TaskAction
    fun copiar() {
        origem.get().asFile.copyTo(destino.get().file("folhas.json").asFile, overwrite = true)
    }
}

val copiarFolhas = tasks.register<CopiarFolhas>("copiarFolhas") {
    origem = rootDir.resolve("../../contracts/folhas.json")
}
androidComponents.onVariants { v ->
    v.sources.assets?.addGeneratedSourceDirectory(copiarFolhas, CopiarFolhas::destino)
}

dependencies {
    implementation(project(":nucleo"))
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.material3)
    implementation(libs.activity.compose)
    implementation(libs.lifecycle.compose)
    implementation(libs.lifecycle.viewmodel)
    implementation(libs.core.ktx)
    implementation(libs.coroutines.android)
    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.ui.test)
    androidTestImplementation(libs.test.runner)
    debugImplementation(libs.compose.ui.test.manifest)
}
