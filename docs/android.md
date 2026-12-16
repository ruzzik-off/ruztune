# RuzTune for Android

## Install

On an ARM64 Android 7.0+ device with a current Android System WebView, download
the **RuzTune-android-arm64** artifact from a successful **Build Android** run.
Extract the ZIP and open `RuzTune-android-arm64.apk`. Allow installation from
the file manager if prompted. With USB debugging enabled you can instead run
`adb install -r RuzTune-android-arm64.apk`.

For updates, configure all four Actions secrets before the first build.
`ANDROID_KEYSTORE_BASE64` contains the base64-encoded release keystore.
Set `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` and `ANDROID_KEY_PASSWORD`
for its signing key. If any value is missing, the workflow generates a fresh
key for that run. **Switching keys requires uninstalling the previous build,
which deletes local music, settings and account data.**

## Build from the repository root on Linux

Use stable Rust, JDK 17, Android SDK command-line tools and Bash.
Set `JAVA_HOME` and `ANDROID_HOME` and put `sdkmanager` on PATH.

```sh
sdkmanager 'platforms;android-37.0' 'build-tools;37.0.0' 'ndk;28.2.13676358'
export NDK_HOME="$ANDROID_HOME/ndk/28.2.13676358"
rustup target add aarch64-linux-android
cargo install tauri-cli --version '=2.13.0' --locked
cargo tauri android init --ci --skip-targets-install
bash src-tauri/android/apply.sh
cargo tauri android build --apk --target aarch64
```

Reapply the overlay after regenerating the project or editing the Kotlin
sources. Release output under `src-tauri/gen/android/app/build/outputs/apk/`
needs alignment and signing as in the [workflow](../.github/workflows/build-android.yml).
For local testing add `--debug` to the build command for a debug-signed APK.

## Device checks

Start a track, go Home, then lock the screen. Check title, artist, pause,
resume, previous, next and seek. Radio has no seek. The WebView owns the audio,
so removing the task or killing the process ends playback. Test VK sign-in via the VK app or QR code. Local session data is stored in app-private storage.
