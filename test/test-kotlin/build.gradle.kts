import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import org.jetbrains.kotlin.gradle.dsl.KotlinJvmProjectExtension

plugins {
    kotlin("jvm") version "2.5.0"
    id("org.jetbrains.dokka") version "2.2.0"
}

allprojects {
    apply(plugin = "java-library")
    apply(plugin = "org.jetbrains.kotlin.jvm")
    apply(plugin = "org.jetbrains.dokka")

    repositories {
        mavenCentral()
    }

    dependencies {
        "api"("io.github.protopacket:proto-packet-kotlin:0.4.0")
        "testImplementation"(platform("org.junit:junit-bom:6.1.3"))
        "testImplementation"("org.junit.jupiter:junit-jupiter")
        "testRuntimeOnly"("org.junit.platform:junit-platform-launcher")
    }

    // The code is compiled by the Java that runs Gradle, for Java 21, with every warning as an error.
    // - The names of the parameters are kept, for the tests of the builders.
    extensions.configure<JavaPluginExtension> {
        targetCompatibility = JavaVersion.VERSION_21
    }

    extensions.configure<KotlinJvmProjectExtension> {
        compilerOptions {
            jvmTarget = JvmTarget.JVM_21
            allWarningsAsErrors = true
            javaParameters = true
        }
    }

    // The docs of the generated code are checked, with every warning as an error.
    // - Undocumented members aren't reported, since an override can't inherit the runtime's docs.
    extensions.configure<org.jetbrains.dokka.gradle.DokkaExtension> {
        dokkaPublications.named("html") {
            failOnWarning = true
        }
    }

    tasks.withType<Test>().configureEach {
        useJUnitPlatform()
    }
}

// The formatter of the code, which `build.sh` runs.
val ktfmt: Configuration = configurations.create("ktfmt")

dependencies {
    implementation("io.github.protopacket:proto-packet-coroutines:0.4.0")
    testImplementation("io.github.protopacket:proto-packet-ktor:0.4.0")
    testImplementation("io.ktor:ktor-server-cio:3.6.2")
    ktfmt("com.facebook:ktfmt:0.64")
}

// The generated code of the Kotlin renames and of the `suspend` calls, each in a package of its own.
sourceSets.main {
    kotlin.srcDir("src/renames/kotlin")
    kotlin.srcDir("src/coroutines/kotlin")
}

// The tests read the vectors of every language.
tasks.test {
    systemProperty("vectors", file("../vectors/encodings.jsonl").absolutePath)
    systemProperty("invalidVectors", file("../vectors/invalid.jsonl").absolutePath)
    systemProperty("jsonVectors", file("../vectors/json.jsonl").absolutePath)
    systemProperty("serviceVectors", file("../vectors/services.jsonl").absolutePath)
}

// Formats the generated code and the tests in the Kotlin coding conventions style.
tasks.register<JavaExec>("format") {
    classpath = ktfmt
    mainClass = "com.facebook.ktfmt.cli.Main"
    if (JavaVersion.current() >= JavaVersion.VERSION_24) {
        jvmArgs("--sun-misc-unsafe-memory-access=allow")
    }
    val files: FileTree =
        fileTree(".") { include("src/**/*.kt", "dependencies/*/src/**/*.kt") }
    inputs.files(files)
    argumentProviders.add(
        CommandLineArgumentProvider {
            listOf("--kotlinlang-style", "--quiet") +
                files.files.map { file: File -> file.absolutePath }.sorted()
        },
    )
}
