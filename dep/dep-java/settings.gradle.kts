rootProject.name = "proto-packet"

// The adapters of HTTP servers, each its own artifact, so the runtime has no dependencies.
include("proto-packet-jetty", "proto-packet-ktor")
project(":proto-packet-jetty").projectDir = file("jetty")
project(":proto-packet-ktor").projectDir = file("ktor")
