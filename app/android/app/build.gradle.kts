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
        // 1.2.3 vira 10203: o Android só atualiza para um número maior
        versionName = providers.gradleProperty("versaoApp").getOrElse("0.1.0")
        versionCode = versionName!!.split(".").fold(0) { n, parte -> n * 100 + parte.toInt() }
        testInstrumentationRunner = "objetivos.app.Executor"
    }
    // a chave que assina o APK para baixar só existe no GitHub e com o dono do projeto
    val chave = providers.environmentVariable("ANDROID_CHAVE")
    if (chave.isPresent) {
        signingConfigs.create("publicacao") {
            storeFile = file(chave.get())
            storePassword = providers.environmentVariable("ANDROID_CHAVE_SENHA").get()
            keyAlias = "objetivos2027"
            keyPassword = storePassword
        }
    }
    buildTypes {
        debug {
            // no emulador, 10.0.2.2 é o computador
            val api = providers.environmentVariable("OBJETIVOS_API").getOrElse("http://10.0.2.2:8080")
            buildConfigField("String", "API", "\"$api\"")
        }
        release {
            buildConfigField("String", "API", "\"https://api-objetivos.customshop.com.br\"")
            // sem a chave, serve só para conferir se compila
            signingConfig = signingConfigs.findByName("publicacao") ?: signingConfigs["debug"]
        }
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
