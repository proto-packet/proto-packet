plugins {
    java
}

repositories {
    mavenCentral()
}

// The formatter of the code, which `build.sh` runs.
val googleJavaFormat: Configuration = configurations.create("googleJavaFormat")

dependencies {
    implementation("io.github.protopacket:proto-packet:0.2.0")
    testImplementation("io.github.protopacket:proto-packet-jetty:0.2.0")
    testImplementation(platform("org.junit:junit-bom:6.1.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
    googleJavaFormat("com.google.googlejavaformat:google-java-format:1.28.0")
}

// The generated code of the Java renames, in a package of its own.
sourceSets.main {
    java.srcDir("src/renames/java")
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

// The tests read the vectors of every language.
tasks.test {
    useJUnitPlatform()
    systemProperty("vectors", file("../vectors/encodings.jsonl").absolutePath)
    systemProperty("invalidVectors", file("../vectors/invalid.jsonl").absolutePath)
    systemProperty("serviceVectors", file("../vectors/services.jsonl").absolutePath)
}

// Formats the generated code & the tests in the AOSP style, like the runtime.
tasks.register<JavaExec>("format") {
    classpath = googleJavaFormat
    mainClass = "com.google.googlejavaformat.java.Main"
    jvmArgs(
        listOf("api", "code", "file", "parser", "tree", "util").map { name: String ->
            "--add-exports=jdk.compiler/com.sun.tools.javac.$name=ALL-UNNAMED"
        },
    )
    val files: FileTree = fileTree("src") { include("**/*.java") }
    inputs.files(files)
    argumentProviders.add(
        CommandLineArgumentProvider {
            listOf("--aosp", "--skip-javadoc-formatting", "--replace") +
                files.files.map { file: File -> file.absolutePath }.sorted()
        },
    )
}
