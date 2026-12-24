plugins {
    java
}

allprojects {
    apply(plugin = "java-library")

    repositories {
        mavenCentral()
    }

    dependencies {
        "api"("io.github.protopacket:proto-packet:0.4.0")
        "testImplementation"(platform("org.junit:junit-bom:6.1.3"))
        "testImplementation"("org.junit.jupiter:junit-jupiter")
        "testRuntimeOnly"("org.junit.platform:junit-platform-launcher")
    }

    // The code is compiled by the Java that runs Gradle, for Java 21.
    // - The names of the parameters are kept, for the tests of the builders.
    tasks.withType<JavaCompile>().configureEach {
        options.release = 21
        options.compilerArgs.addAll(listOf("-Xlint:all", "-Werror", "-parameters"))
    }

    // The docs of the generated code are checked.
    tasks.withType<Javadoc>().configureEach {
        val doclet: StandardJavadocDocletOptions = options as StandardJavadocDocletOptions
        doclet.addBooleanOption("Xdoclint:all", true)
        doclet.addBooleanOption("Werror", true)
    }

    tasks.withType<Test>().configureEach {
        useJUnitPlatform()
    }
}

// The formatter of the tests and the check of the generated code, which `build.sh` runs.
val googleJavaFormat: Configuration = configurations.create("googleJavaFormat")

dependencies {
    testImplementation("io.github.protopacket:proto-packet-jetty:0.4.0")
    googleJavaFormat("com.google.googlejavaformat:google-java-format:1.28.0")
}

// The generated code of the Java renames, in a package of its own.
sourceSets.main {
    java.srcDir("src/renames/java")
}

// The tests read the vectors of every language.
tasks.test {
    systemProperty("vectors", file("../vectors/encodings.jsonl").absolutePath)
    systemProperty("invalidVectors", file("../vectors/invalid.jsonl").absolutePath)
    systemProperty("jsonVectors", file("../vectors/json.jsonl").absolutePath)
    systemProperty("serviceVectors", file("../vectors/services.jsonl").absolutePath)
}

// Registers the task with the `name` that runs the formatter in the AOSP style, like the runtime.
// - The `mode` is the option that says what it does with the `files`.
fun registerFormat(name: String, mode: List<String>, files: FileTree) {
    tasks.register<JavaExec>(name) {
        classpath = googleJavaFormat
        mainClass = "com.google.googlejavaformat.java.Main"
        jvmArgs(
            listOf("api", "code", "file", "parser", "tree", "util").map { module: String ->
                "--add-exports=jdk.compiler/com.sun.tools.javac.$module=ALL-UNNAMED"
            },
        )
        inputs.files(files)
        argumentProviders.add(
            CommandLineArgumentProvider {
                listOf("--aosp", "--skip-javadoc-formatting") + mode +
                    files.files.map { file: File -> file.absolutePath }.sorted()
            },
        )
    }
}

// Formats the tests.
registerFormat(
    "format",
    listOf("--replace"),
    fileTree(".") { include("src/test/**/*.java", "dependencies/*/src/test/**/*.java") },
)

// Checks that the formatter leaves the generated code as it is, and names each file it would
// change.
registerFormat(
    "checkFormat",
    listOf("--dry-run", "--set-exit-if-changed"),
    fileTree(".") {
        include("src/main/**/*.java", "src/renames/**/*.java", "dependencies/*/src/main/**/*.java")
        include("build/wide/**/*.java")
    },
)
