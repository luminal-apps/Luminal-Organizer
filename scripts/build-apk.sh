#!/bin/bash
# Builds a signed APK without Gradle: build/luminal-organizer.apk
#
#   scripts/build-apk.sh                 all supported processors
#   scripts/build-apk.sh x86_64          only these (arm64-v8a, armeabi-v7a, x86_64)
#
# Needs: Rust with the Android targets, a JDK, ANDROID_HOME (build-tools, platforms) and
# ANDROID_NDK_HOME. Signs with KEYSTORE / KEYSTORE_PASS / KEY_ALIAS, or Android's debug key.
set -euo pipefail
cd "$(dirname "$0")/.."

MIN_SDK=26
TARGET_SDK=36
: "${ANDROID_HOME:?set it to the Android SDK folder}"
: "${ANDROID_NDK_HOME:?set it to the Android NDK folder}"
TOOLS=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
PLATFORM="$ANDROID_HOME/platforms/android-$TARGET_SDK/android.jar"
CLANG="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
KEYSTORE=${KEYSTORE:-$HOME/.android/debug.keystore}
KEYSTORE_PASS=${KEYSTORE_PASS:-android}
KEY_ALIAS=${KEY_ALIAS:-androiddebugkey}

export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CLANG/aarch64-linux-android$MIN_SDK-clang"
export CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER="$CLANG/armv7a-linux-androideabi$MIN_SDK-clang"
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$CLANG/x86_64-linux-android$MIN_SDK-clang"

declare -A TRIPLES=([arm64-v8a]=aarch64-linux-android [armeabi-v7a]=armv7-linux-androideabi [x86_64]=x86_64-linux-android)
ABIS=("$@")
[ ${#ABIS[@]} -gt 0 ] || ABIS=(arm64-v8a armeabi-v7a x86_64)
targets=()
for abi in "${ABIS[@]}"; do targets+=(--target "${TRIPLES[$abi]:?unknown processor $abi}"); done
cargo build --locked --release -p organizer-app --lib "${targets[@]}"

# A new work folder each time, so nothing stale ends up in the APK.
mkdir -p build
work=$(mktemp -d "$PWD/build/work.XXXXXX")
mkdir -p "$work/classes" "$work/apk"
for abi in "${ABIS[@]}"; do
    install -D "target/${TRIPLES[$abi]}/release/liborganizer.so" "$work/apk/lib/$abi/liborganizer.so"
done
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
IFS=. read -r major minor patch <<<"$version"
"$TOOLS/aapt2" compile --dir android/res -o "$work/res.zip"
mkdir "$work/assets" "$work/gen"
cp app/assets/fonts/Inter-{Regular,SemiBold}.ttf app/assets/fonts/OFL-Inter.txt "$work/assets/"
"$TOOLS/aapt2" link -o "$work/base.apk" -A "$work/assets" --java "$work/gen" -I "$PLATFORM" --manifest android/AndroidManifest.xml \
    --min-sdk-version $MIN_SDK --target-sdk-version $TARGET_SDK \
    --version-code $((major * 10000 + minor * 100 + patch)) --version-name "$version" "$work/res.zip"
javac -nowarn --release 11 -Xlint:-options -cp "$PLATFORM" -d "$work/classes" $(find android/java "$work/gen" -name '*.java') 2>&1 | grep -v '^Note:' || true
"$TOOLS/d8" --release --min-api $MIN_SDK --lib "$PLATFORM" --output "$work/apk" $(find "$work/classes" -name '*.class')
# Libraries stay uncompressed and page-aligned, so Android maps them straight from the APK.
(cd "$work/apk" && zip -q -X "$work/base.apk" classes.dex && zip -q -X -0 -r "$work/base.apk" lib)
"$TOOLS/zipalign" -P 16 -f 4 "$work/base.apk" "$work/aligned.apk"
"$TOOLS/apksigner" sign --ks "$KEYSTORE" --ks-pass "pass:$KEYSTORE_PASS" --ks-key-alias "$KEY_ALIAS" \
    --out build/luminal-organizer.apk "$work/aligned.apk"
case "$work" in
    "$PWD"/build/work.??????) rm -r -- "$work" ;;
    *) echo "unexpected work folder: $work" >&2; exit 1 ;;
esac
ls -lh build/luminal-organizer.apk
