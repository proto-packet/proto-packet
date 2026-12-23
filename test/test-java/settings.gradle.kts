rootProject.name = "proto-packet-test"

// The runtime and its Jetty adapter, built from their folder.
includeBuild("../../dep/dep-java")

// The code of the projects of `test-dependencies`, each in a project of its own.
// - The code of `changed` is the code of `core` from another version of its schema.
for (name in listOf("core", "cards", "game", "changed")) {
    include(name)
    project(":$name").projectDir = file("dependencies/$name")
}
