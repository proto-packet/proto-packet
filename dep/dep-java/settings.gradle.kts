rootProject.name = "proto-packet"

// The adapters of HTTP servers and the coroutines, each its own artifact, so the runtime has no
// dependencies.
include("proto-packet-coroutines", "proto-packet-jetty", "proto-packet-ktor")
project(":proto-packet-coroutines").projectDir = file("coroutines")
project(":proto-packet-jetty").projectDir = file("jetty")
project(":proto-packet-ktor").projectDir = file("ktor")
