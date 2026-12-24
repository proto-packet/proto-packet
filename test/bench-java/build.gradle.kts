plugins {
    application
}

repositories {
    mavenCentral()
}

// The formatter of the code, which `test-java/build.sh` runs.
val googleJavaFormat: Configuration = configurations.create("googleJavaFormat")

dependencies {
    implementation("io.github.protopacket:proto-packet:0.4.0")
    implementation("org.openjdk.jmh:jmh-core:1.37")
    annotationProcessor("org.openjdk.jmh:jmh-generator-annprocess:1.37")
    googleJavaFormat("com.google.googlejavaformat:google-java-format:1.28.0")
}

// The generated code of the schema of the Rust benchmarks, in a folder that holds only it.
sourceSets.main {
    java.srcDir("src/generated/java")
}

application {
    mainClass = "io.github.protopacket.bench.Main"
}

// The code is compiled by the Java that runs Gradle, for Java 21.
tasks.withType<JavaCompile>().configureEach {
    options.release = 21
    options.compilerArgs.addAll(listOf("-Xlint:all", "-Werror"))
}

// Registers the task with the `name` that runs the formatter in the AOSP style, like the runtime.
// - The `mode` is the option that says what it does with the files of the `folder`.
fun registerFormat(name: String, mode: List<String>, folder: String) {
    tasks.register<JavaExec>(name) {
        classpath = googleJavaFormat
        mainClass = "com.google.googlejavaformat.java.Main"
        jvmArgs(
            listOf("api", "code", "file", "parser", "tree", "util").map { module: String ->
                "--add-exports=jdk.compiler/com.sun.tools.javac.$module=ALL-UNNAMED"
            },
        )
        val files: FileTree = fileTree(folder) { include("**/*.java") }
        inputs.files(files)
        argumentProviders.add(
            CommandLineArgumentProvider {
                listOf("--aosp", "--skip-javadoc-formatting") + mode +
                    files.files.map { file: File -> file.absolutePath }.sorted()
            },
        )
    }
}

// Formats the benchmarks.
registerFormat("format", listOf("--replace"), "src/main/java")

// Checks that the formatter leaves the generated code as it is, and names each file it would
// change.
registerFormat("checkFormat", listOf("--dry-run", "--set-exit-if-changed"), "src/generated/java")
