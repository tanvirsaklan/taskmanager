// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "TaskBridge",
    platforms: [.iOS(.v15)],
    products: [
        .library(name: "TaskBridge", type: .static, targets: ["TaskBridge"])
    ],
    targets: [
        .target(
            name: "TaskBridge",
            path: "Sources",
            linkerSettings: [
                .linkedFramework("Foundation"),
                .linkedFramework("UIKit"),
                .linkedFramework("UserNotifications"),
                .linkedFramework("UniformTypeIdentifiers"),
            ]
        )
    ]
)
