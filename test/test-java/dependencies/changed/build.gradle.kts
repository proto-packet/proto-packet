// The code that `build.sh` generates, which has the same packages as the code of `core`.
the<SourceSetContainer>()["main"].java.setSrcDirs(listOf("build/changed"))

// The code of the others, without the code of `core` it was generated for.
dependencies {
    for (name in listOf("cards", "game")) {
        "testImplementation"(project(":$name")) { isTransitive = false }
    }
}
