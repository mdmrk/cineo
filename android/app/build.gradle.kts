import javax.inject.Inject
import org.gradle.process.ExecOperations

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

val cargoWorkspace: Directory = rootProject.layout.projectDirectory.dir("..")
val minApi = rootProject.extra["minApi"] as Int
val targetAbis = providers.gradleProperty("cineo.abi").getOrElse("arm64-v8a").split(",")
val play = providers.gradleProperty("cineo.play").isPresent

fun libmpvOut(abi: String) = if (abi == "arm64-v8a") "out" else "out-$abi"

fun cargoLockVersion(crate: String): String {
    val lines = cargoWorkspace.file("Cargo.lock").asFile.readLines()
    val at = lines.indexOfFirst { it.trim() == "name = \"$crate\"" }
    require(at >= 0) { "$crate is not in Cargo.lock" }
    return lines.drop(at + 1).first { it.startsWith("version = ") }
        .substringAfter('"').substringBefore('"')
}

fun cargoTomlValue(section: String, key: String): String {
    val lines = cargoWorkspace.file("Cargo.toml").asFile.readLines()
    val at = lines.indexOfFirst { it.trim() == "[$section]" }
    require(at >= 0) { "Cargo.toml has no [$section]" }
    val line = lines.drop(at + 1).takeWhile { !it.startsWith("[") }.firstOrNull { it.startsWith("$key = ") }
    return requireNotNull(line) { "Cargo.toml [$section] has no $key" }.substringAfter("= ").trim().trim('"')
}

abstract class CargoNdk : DefaultTask() {
    @get:Inject abstract val exec: ExecOperations
    @get:Internal abstract val workspace: DirectoryProperty
    @get:Internal abstract val ndk: DirectoryProperty
    @get:Input abstract val abis: ListProperty<String>
    @get:Input abstract val features: ListProperty<String>
    @get:Input abstract val api: Property<Int>
    @get:Input abstract val profile: Property<String>
    @get:OutputDirectory abstract val jniLibs: DirectoryProperty

    @TaskAction
    fun build() {
        exec.exec {
            workingDir = workspace.get().asFile
            environment("ANDROID_NDK_HOME", ndk.get().asFile.path)
            val settings = "CARGO_PROFILE_${profile.get().uppercase()}"
            environment("${settings}_STRIP", "debuginfo")
            environment("${settings}_PANIC", "unwind")
            val home = System.getProperty("user.home")
            val remaps = listOf(
                (System.getenv("CARGO_HOME") ?: "$home/.cargo") to "/cargo",
                (System.getenv("RUSTUP_HOME") ?: "$home/.rustup") to "/rustup",
                workspace.get().asFile.path to "/cineo",
            ).map { (from, to) -> "--remap-path-prefix=${File(from).canonicalPath}=$to" }
            environment("CARGO_ENCODED_RUSTFLAGS", remaps.joinToString("\u001f"))
            commandLine(
                listOf("cargo", "ndk") + abis.get().flatMap { listOf("-t", it) } +
                    listOf("-P", api.get().toString(), "-o", jniLibs.get().asFile.path) +
                    listOf("build", "-p", "cineo-android", "--profile", profile.get(), "--locked") +
                    features.get().flatMap { listOf("--features", it) },
            )
        }
    }
}

abstract class UniffiBindgen : DefaultTask() {
    @get:Inject abstract val exec: ExecOperations
    @get:Internal abstract val workspace: DirectoryProperty
    @get:Input abstract val abi: Property<String>
    @get:InputFiles abstract val jniLibs: DirectoryProperty
    @get:OutputDirectory abstract val kotlin: DirectoryProperty

    @TaskAction
    fun generate() {
        val library = jniLibs.get().file("${abi.get()}/libcineo_android.so").asFile
        exec.exec {
            workingDir = workspace.get().asFile
            commandLine(
                "cargo", "run", "-p", "cineo-uniffi-bindgen", "--bin", "uniffi-bindgen", "--locked", "--",
                "generate", "--library", library.path, "--language", "kotlin",
                "--no-format", "--out-dir", kotlin.get().asFile.path,
            )
        }
    }
}

val cargoNdk = tasks.register<CargoNdk>("cargoNdk") {
    workspace.set(cargoWorkspace)
    ndk.set(androidComponents.sdkComponents.ndkDirectory)
    abis.set(targetAbis)
    features.set(if (play) listOf("play") else emptyList())
    api.set(minApi)
    profile.set(env("CINEO_CARGO_PROFILE") ?: "release")
    jniLibs.set(layout.buildDirectory.dir("generated/rust/${targetAbis.joinToString("+")}/jniLibs"))
    outputs.upToDateWhen { false }
}

abstract class Libmpv : DefaultTask() {
    @get:Input abstract val abis: ListProperty<String>
    @get:InputFiles @get:PathSensitive(PathSensitivity.RELATIVE) abstract val built: ConfigurableFileCollection
    @get:Input abstract val required: Property<Boolean>
    @get:OutputDirectory abstract val jniLibs: DirectoryProperty
    @get:OutputDirectory abstract val assets: DirectoryProperty

    @TaskAction
    fun copy() {
        val licenses = assets.get().dir("licenses").asFile
        licenses.deleteRecursively()
        abis.get().zip(built.files.toList()).forEach { (abi, out) -> copy(abi, out, licenses) }
    }

    private fun copy(abi: String, out: File, licenses: File) {
        val libDir = jniLibs.get().dir(abi).asFile
        libDir.deleteRecursively()
        listOf(libDir, licenses).forEach { it.mkdirs() }
        val libs = out.resolve("lib").listFiles { file -> file.name.endsWith(".so") }.orEmpty()
        val notice = out.resolve("libmpv.md")
        val name = if (abis.get().size == 1) notice.name else "libmpv-$abi.md"
        libs.forEach { it.copyTo(libDir.resolve(it.name)) }
        out.resolve("licenses").listFiles().orEmpty().forEach { it.copyTo(licenses.resolve(it.name), overwrite = true) }
        if (notice.isFile) notice.copyTo(licenses.resolve(name))
        if (libs.none { it.name == "libmpv.so" } || !notice.isFile) {
            val message = "No libmpv build at $out. Run scripts/build-libmpv-android.sh $abi."
            if (required.get()) throw GradleException(message)
            logger.warn("$message The app will build, but cannot play.")
        }
    }
}

fun versionCode(version: String): Int {
    val parts = Regex("""(\d+)\.(\d+)\.(\d+)""").matchEntire(version)?.destructured?.toList()?.map { it.toInt() }
    requireNotNull(parts) { "the workspace version $version is not MAJOR.MINOR.PATCH" }
    val (major, minor, patch) = parts
    require(minor < 100 && patch < 100) { "the versionCode needs MINOR and PATCH below 100, not $version" }
    val expected = major * 10000 + minor * 100 + patch
    val declared = requireNotNull(cargoTomlValue("workspace.metadata.android", "version-code").toIntOrNull()) {
        "Cargo.toml [workspace.metadata.android] version-code is not an integer"
    }
    require(declared == expected) {
        "Cargo.toml [workspace.metadata.android] version-code is $declared, but version $version needs $expected"
    }
    return declared
}

fun env(name: String): String? = providers.environmentVariable(name).orNull?.takeIf { it.isNotEmpty() }

val werror = providers.gradleProperty("cineo.werror").isPresent

kotlin {
    compilerOptions {
        allWarningsAsErrors.set(werror)
    }
}

val uniffiBindgen = tasks.register<UniffiBindgen>("uniffiBindgen") {
    workspace.set(cargoWorkspace)
    abi.set(targetAbis.first())
    jniLibs.set(cargoNdk.flatMap { it.jniLibs })
    kotlin.set(layout.buildDirectory.dir("generated/rust/kotlin"))
}

android {
    namespace = "io.github.mdmrk.cineo"
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }
    ndkVersion = rootProject.extra["ndkVersion"] as String

    lint {
        disable += listOf("ChromeOsAbiSupport", "AndroidGradlePluginVersion")
        warningsAsErrors = werror
    }

    defaultConfig {
        applicationId = "io.github.mdmrk.cineo"
        minSdk = minApi
        targetSdk = 37
        versionName = cargoTomlValue("workspace.package", "version")
        versionCode = versionCode(cargoTomlValue("workspace.package", "version"))
        ndk { abiFilters += targetAbis }
    }

    signingConfigs {
        create("release") {
            env("CINEO_KEYSTORE")?.let { storeFile = file(it) }
            storePassword = env("CINEO_KEYSTORE_PASSWORD")
            keyAlias = env("CINEO_KEY_ALIAS")
            keyPassword = env("CINEO_KEY_PASSWORD")
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            if (env("CINEO_KEYSTORE") != null) signingConfig = signingConfigs.getByName("release")
        }
    }

    packaging {
        jniLibs {
            useLegacyPackaging = true
            keepDebugSymbols += listOf("**/libmpv.so", "**/libav*.so", "**/libsw*.so")
        }
    }

    buildFeatures {
        compose = true
    }

    androidResources {
        generateLocaleConfig = true
    }

    testOptions {
        unitTests.isIncludeAndroidResources = true
    }

    dependenciesInfo {
        includeInApk = false
    }
}

composeCompiler {
    stabilityConfigurationFiles.add(layout.projectDirectory.file("compose-stability.conf"))
}

androidComponents {
    onVariants { variant ->
        val libmpv = tasks.register<Libmpv>("libmpv${variant.name.replaceFirstChar { it.uppercase() }}") {
            abis.set(targetAbis)
            built.from(targetAbis.map { cargoWorkspace.dir("target/libmpv-android/${libmpvOut(it)}") })
            required.set(variant.buildType == "release")
            jniLibs.set(layout.buildDirectory.dir("generated/libmpv/${targetAbis.joinToString("+")}/${variant.name}/jniLibs"))
            assets.set(layout.buildDirectory.dir("generated/libmpv/${targetAbis.joinToString("+")}/${variant.name}/assets"))
        }
        variant.sources.jniLibs?.addGeneratedSourceDirectory(cargoNdk, CargoNdk::jniLibs)
        variant.sources.jniLibs?.addGeneratedSourceDirectory(libmpv, Libmpv::jniLibs)
        variant.sources.assets?.addGeneratedSourceDirectory(libmpv, Libmpv::assets)
        variant.sources.kotlin?.addGeneratedSourceDirectory(uniffiBindgen, UniffiBindgen::kotlin)
    }
}

run {
    val vendored = rootProject.layout.projectDirectory.file("rustls-platform-verifier/UPSTREAM").asFile
        .readLines().first().substringAfterLast(' ')
    val locked = cargoLockVersion("rustls-platform-verifier-android")
    require(vendored == locked) {
        "Cargo.lock has rustls-platform-verifier-android $locked, but android/rustls-platform-verifier is $vendored"
    }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.activity:activity-compose:1.13.0")
    implementation("androidx.camera:camera-camera2:1.7.0")
    implementation("androidx.camera:camera-lifecycle:1.7.0")
    implementation("androidx.camera:camera-view:1.7.0")
    implementation("com.google.zxing:core:3.5.4")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.11.1")
    implementation("net.java.dev.jna:jna:5.19.1@aar")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
    implementation(project(":rustls-platform-verifier"))
    testImplementation("junit:junit:4.13.2")
    testImplementation(platform("androidx.compose:compose-bom:2026.12.00"))
    testImplementation("androidx.compose.ui:ui-test-junit4")
    testImplementation("org.robolectric:robolectric:4.18.1")
}

tasks.withType<Test>().configureEach {
    inputs.dir("src/main/res")
    inputs.file("src/main/AndroidManifest.xml")
}
