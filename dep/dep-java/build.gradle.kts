plugins {
    `java-library`
}

group = "io.github.protopacket"
version = "0.4.0"

repositories {
    mavenCentral()
}

// The formatter of the code, which `test/test-java/build.sh` runs.
val googleJavaFormat: Configuration = configurations.create("googleJavaFormat")

dependencies {
    testImplementation(platform("org.junit:junit-bom:6.1.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
    googleJavaFormat("com.google.googlejavaformat:google-java-format:1.28.0")
}

// The code is compiled by the Java that runs Gradle, for Java 21.
tasks.withType<JavaCompile>().configureEach {
    options.release = 21
    options.compilerArgs.addAll(listOf("-Xlint:all", "-Werror"))
}

tasks.withType<Javadoc>().configureEach {
    val doclet: StandardJavadocDocletOptions = options as StandardJavadocDocletOptions
    doclet.addBooleanOption("Xdoclint:all", true)
    doclet.addBooleanOption("Werror", true)
}

tasks.test {
    useJUnitPlatform()
}

// Formats the code and the code of the Jetty adapter in the AOSP style, which indents by 4 spaces.
tasks.register<JavaExec>("format") {
    classpath = googleJavaFormat
    mainClass = "com.google.googlejavaformat.java.Main"
    jvmArgs(
        listOf("api", "code", "file", "parser", "tree", "util").map { name: String ->
            "--add-exports=jdk.compiler/com.sun.tools.javac.$name=ALL-UNNAMED"
        },
    )
    val files: FileTree = fileTree(".") { include("src/**/*.java", "jetty/src/**/*.java") }
    inputs.files(files)
    argumentProviders.add(
        CommandLineArgumentProvider {
            listOf("--aosp", "--skip-javadoc-formatting", "--replace") +
                files.files.map { file: File -> file.absolutePath }.sorted()
        },
    )
}
