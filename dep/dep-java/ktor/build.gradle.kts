import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    kotlin("jvm") version "2.5.0"
}

// The version of the runtime, which the adapter is released with.
group = rootProject.group
version = rootProject.version

repositories {
    mavenCentral()
}

// The formatter of the code, which `test/test-kotlin/build.sh` runs.
val ktfmt: Configuration = configurations.create("ktfmt")

dependencies {
    api(project(":"))
    api(project(":proto-packet-coroutines"))
    api("io.ktor:ktor-server-core:3.6.2")
    ktfmt("com.facebook:ktfmt:0.64")
}

// The code is compiled by the Java that runs Gradle, for Java 21, with every warning as an error.
// - Each declaration says if it is public, since it is a library.
java {
    targetCompatibility = JavaVersion.VERSION_21
}

kotlin {
    explicitApi()
    compilerOptions {
        jvmTarget = JvmTarget.JVM_21
        allWarningsAsErrors = true
    }
}

// Formats the code in the Kotlin coding conventions style, like the Kotlin tests.
tasks.register<JavaExec>("format") {
    classpath = ktfmt
    mainClass = "com.facebook.ktfmt.cli.Main"
    if (JavaVersion.current() >= JavaVersion.VERSION_24) {
        jvmArgs("--sun-misc-unsafe-memory-access=allow")
    }
    val files: FileTree = fileTree("src") { include("**/*.kt") }
    inputs.files(files)
    argumentProviders.add(
        CommandLineArgumentProvider {
            listOf("--kotlinlang-style", "--quiet") +
                files.files.map { file: File -> file.absolutePath }.sorted()
        },
    )
}
