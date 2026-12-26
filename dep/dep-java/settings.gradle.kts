rootProject.name = "proto-packet"

// The Kotlin library, the coroutines and the adapters of HTTP servers, each its own artifact, so the
// runtime has no dependencies.
include("proto-packet-coroutines", "proto-packet-jetty", "proto-packet-kotlin", "proto-packet-ktor")
project(":proto-packet-coroutines").projectDir = file("coroutines")
project(":proto-packet-jetty").projectDir = file("jetty")
project(":proto-packet-kotlin").projectDir = file("kotlin")
project(":proto-packet-ktor").projectDir = file("ktor")
