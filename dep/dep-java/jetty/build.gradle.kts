plugins {
    `java-library`
}

// The version of the runtime, which the adapter is released with.
group = rootProject.group
version = rootProject.version

repositories {
    mavenCentral()
}

dependencies {
    api(project(":"))
    api("org.eclipse.jetty:jetty-server:12.1.16")
}

// The code is compiled by the Java that runs Gradle, for Java 21, and formatted by the runtime.
tasks.withType<JavaCompile>().configureEach {
    options.release = 21
    options.compilerArgs.addAll(listOf("-Xlint:all", "-Werror"))
}

tasks.withType<Javadoc>().configureEach {
    val doclet: StandardJavadocDocletOptions = options as StandardJavadocDocletOptions
    doclet.addBooleanOption("Xdoclint:all", true)
    doclet.addBooleanOption("Werror", true)
}
