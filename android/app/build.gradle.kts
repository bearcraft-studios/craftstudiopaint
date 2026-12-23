import javax.inject.Inject
import org.gradle.process.ExecOperations

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

// The Rust half of the app: the `craftstudiopaint-core` crate (crates/core) in the cargo
// workspace, one folder up.
val cargoWorkspaceDir: File = rootDir.parentFile
val rustAbis: List<String> =
    providers.gradleProperty("craftstudiopaint.abis").getOrElse("arm64-v8a,x86_64").split(',').map { it.trim() }.filter { it.isNotEmpty() }
val minApi = 28

// The app's version: gradle.properties' craftstudiopaint.version, or the name the release workflow
// builds under ("0.0.1, test release 2", a nightly's). The version code: the version's number
// (0.0.1-beta → 101, 0.0.1-beta.2 → 102, 0.0.1 → 199, 0.1.0-beta → 10001), times 100 plus the build
// (craftstudiopaint.build: a test release's number 1 to 98, 0 for the workflow's test builds, else
// 99), so each test release installs over the one before and under the version's real release; then
// times ten plus the ABI of a one-ABI build (armeabi-v7a 1, arm64-v8a 2, x86_64 3; 0 for several).
val appVersion: String = providers.gradleProperty("craftstudiopaint.version").get()
val appVersionCode: Int = run {
    val released = appVersion.replace(Regex("""(-nightly\.\d{8}\.[1-9]\d*|, test release \d+)$"""), "")
    val m = requireNotNull(Regex("""(\d+)\.(\d+)\.(\d+)(-[0-9A-Za-z-]+?(\.(\d+))?)?""").matchEntire(released)) {
        "craftstudiopaint.version $appVersion is not a version like 1.2.3, 1.2.3-beta or 1.2.3-beta.4"
    }
    val (major, minor, patch) = m.groupValues.subList(1, 4).map { it.toInt() }
    val pre = if (m.groupValues[4].isEmpty()) null else m.groupValues[6].toIntOrNull() ?: 1
    require(minor < 100 && patch < 100 && (pre ?: 1) in 1..98) {
        "craftstudiopaint.version $appVersion: minor and patch must be under 100, and a pre-release's number 1 to 98"
    }
    val base = ((major * 100 + minor) * 100 + patch) * 100 + (pre ?: 99)
    providers.gradleProperty("craftstudiopaint.versionCode").orNull?.let { listed ->
        require(listed.trim().toIntOrNull() == base) {
            "gradle.properties: craftstudiopaint.versionCode=$listed, but version $appVersion's is $base (set both before tagging)"
        }
    }
    val abi = when (rustAbis.singleOrNull()) {
        "armeabi-v7a" -> 1
        "arm64-v8a" -> 2
        "x86_64" -> 3
        else -> 0
    }
    val build = providers.gradleProperty("craftstudiopaint.build").orNull?.toInt() ?: 99
    require(build in 0..99) { "craftstudiopaint.build=$build: 0 to 99" }
    (base * 100 + build) * 10 + abi
}

// The release key, when the build is given one (the release workflow passes it from the
// repository's secrets). Without one a release build is signed with the debug key: it installs,
// but it can't update a published release; or, with -Pcraftstudiopaint.unsigned=true, not signed at all.
val releaseKeystore: String? = providers.environmentVariable("CRAFTSTUDIOPAINT_KEYSTORE").orNull
val unsignedRelease: Boolean = providers.gradleProperty("craftstudiopaint.unsigned").orNull == "true"

/** rustup's `cargo` (Android Studio may not see rustup's PATH), else `cargo` from PATH; `CARGO` overrides. */
val cargoExecutable: String = run {
    val exe = if (System.getProperty("os.name").lowercase().startsWith("windows")) "cargo.exe" else "cargo"
    val rustup = File(System.getProperty("user.home"), ".cargo/bin/$exe")
    providers.environmentVariable("CARGO").orNull ?: if (rustup.isFile) rustup.absolutePath else exe
}

/** Builds `libcraftstudiopaint_core.so` (release profile) for each ABI with cargo-ndk. */
abstract class CargoNdkBuild : DefaultTask() {
    @get:Inject abstract val execOperations: ExecOperations
    @get:Input abstract val cargo: Property<String>
    @get:Input abstract val workspaceDir: Property<String>
    @get:Input abstract val ndkDir: Property<String>
    @get:Input abstract val abis: ListProperty<String>
    @get:Input abstract val apiLevel: Property<Int>
    @get:Input abstract val appVersion: Property<String>
    @get:OutputDirectory abstract val outputDir: DirectoryProperty

    @TaskAction
    fun build() {
        val targets = abis.get().flatMap { listOf("-t", it) }
        val out = outputDir.get().asFile.absolutePath
        // the library mustn't hold the paths it was built in (panic locations name source files)
        val cargoHome = System.getenv("CARGO_HOME")?.takeIf { it.isNotBlank() } ?: File(System.getProperty("user.home"), ".cargo").absolutePath
        val remap = listOf(
            "--remap-path-prefix=${File(workspaceDir.get()).absolutePath}=/craftstudiopaint",
            "--remap-path-prefix=$cargoHome=/cargo",
        )
        execOperations.exec {
            workingDir(workspaceDir.get())
            environment("ANDROID_NDK_HOME", ndkDir.get())
            environment("CARGO_ENCODED_RUSTFLAGS", remap.joinToString("\u001f"))
            environment("CRAFTSTUDIOPAINT_APP_VERSION", appVersion.get())
            commandLine(
                listOf(cargo.get(), "ndk") + targets +
                    listOf("--platform", apiLevel.get().toString(), "-o", out, "build", "--release", "-p", "craftstudiopaint-core", "--lib"),
            )
        }
        // only the app's library ships (cargo-ndk copies any other shared library cargo left)
        File(out).walk().filter { it.isFile && it.name != "libcraftstudiopaint_core.so" }.forEach { it.delete() }
    }
}

/** Generates the Kotlin bindings from the library cargo built (UniFFI library mode). */
abstract class UniffiBindgen : DefaultTask() {
    @get:Inject abstract val execOperations: ExecOperations
    @get:Input abstract val cargo: Property<String>
    @get:Input abstract val workspaceDir: Property<String>
    @get:InputFile @get:PathSensitive(PathSensitivity.NONE) abstract val library: RegularFileProperty
    @get:OutputDirectory abstract val outputDir: DirectoryProperty

    @TaskAction
    fun generate() {
        val out = outputDir.get().asFile
        out.deleteRecursively()
        out.mkdirs()
        execOperations.exec {
            workingDir(workspaceDir.get())
            commandLine(
                cargo.get(), "run", "--quiet", "-p", "craftstudiopaint-bindgen", "--",
                "generate", library.get().asFile.absolutePath, "--language", "kotlin", "--out-dir", out.absolutePath, "--no-format",
            )
        }
    }
}

android {
    namespace = "io.github.artcraftandroid.craftstudiopaint"
    compileSdk = 37
    ndkVersion = "29.0.14206865"

    defaultConfig {
        applicationId = "io.github.artcraftandroid.craftstudiopaint"
        minSdk = minApi
        targetSdk = 36
        versionCode = appVersionCode
        versionName = appVersion
        ndk { abiFilters.addAll(rustAbis) }
    }

    signingConfigs {
        if (releaseKeystore != null) {
            create("release") {
                storeFile = file(releaseKeystore)
                storePassword = providers.environmentVariable("CRAFTSTUDIOPAINT_KEYSTORE_PASSWORD").orNull
                keyAlias = providers.environmentVariable("CRAFTSTUDIOPAINT_KEY_ALIAS").orNull
                keyPassword = providers.environmentVariable("CRAFTSTUDIOPAINT_KEY_PASSWORD").orNull
            }
        }
    }

    buildTypes {
        debug {
            applicationIdSuffix = ".debug"
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = if (unsignedRelease) null else signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
            vcsInfo { include = false }
        }
    }
    dependenciesInfo {
        includeInApk = false
        includeInBundle = false
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures {
        compose = true
    }
}

androidComponents {
    onVariants { variant ->
        val name = variant.name.replaceFirstChar { it.uppercase() }
        val cargoBuild = tasks.register<CargoNdkBuild>("cargoBuild$name") {
            group = "rust"
            description = "Builds libcraftstudiopaint_core.so for $rustAbis"
            cargo.set(cargoExecutable)
            workspaceDir.set(cargoWorkspaceDir.absolutePath)
            ndkDir.set(androidComponents.sdkComponents.ndkDirectory.map { it.asFile.absolutePath })
            abis.set(rustAbis)
            apiLevel.set(minApi)
            this.appVersion.set(rootProject.providers.gradleProperty("craftstudiopaint.version"))
            // cargo knows what changed
            outputs.upToDateWhen { false }
        }
        val bindgen = tasks.register<UniffiBindgen>("uniffiBindgen$name") {
            group = "rust"
            description = "Generates the Kotlin bindings of libcraftstudiopaint_core.so"
            cargo.set(cargoExecutable)
            workspaceDir.set(cargoWorkspaceDir.absolutePath)
            library.set(cargoBuild.flatMap { it.outputDir.file("${rustAbis.first()}/libcraftstudiopaint_core.so") })
        }
        variant.sources.jniLibs?.addGeneratedSourceDirectory(cargoBuild, CargoNdkBuild::outputDir)
        variant.sources.java?.addGeneratedSourceDirectory(bindgen, UniffiBindgen::outputDir)
        // the interface's font (the core measures its text with the same one), with its licence
        variant.sources.assets?.addStaticSourceDirectory(cargoWorkspaceDir.resolve("assets/fonts").absolutePath)
        // the open icon sets some interface icons are redrawn from, each folder with its licence
        variant.sources.assets?.addStaticSourceDirectory(cargoWorkspaceDir.resolve("assets/icons/third_party").absolutePath)
    }
}

tasks.configureEach {
    if (name.contains("ArtProfile")) enabled = false
}

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.foundation)
    implementation(libs.androidx.compose.material3)
    implementation(libs.jna) { artifact { type = "aar" } }
    testImplementation(libs.junit)
}
