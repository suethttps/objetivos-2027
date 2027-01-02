// Dados, sincronização, agenda e leitura de textos, sem depender do Android.
plugins {
    alias(libs.plugins.kotlin.jvm)
    alias(libs.plugins.serialization)
}

kotlin {
    compilerOptions { allWarningsAsErrors = true }
}

dependencies {
    implementation(libs.serialization.json)
    implementation(libs.sqlite.bundled)
    testImplementation(kotlin("test-junit5"))
}

tasks.test {
    useJUnitPlatform()
    val casos = rootDir.resolve("../../contracts/casos")
    inputs.dir(casos)
    systemProperty("casos", casos.path)
    // o teste com a API real não pode reaproveitar um resultado antigo
    if (System.getenv("OBJETIVOS_API_TESTE") != null) outputs.upToDateWhen { false }
}
