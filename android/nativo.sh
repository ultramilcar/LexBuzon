#!/usr/bin/env bash
# Compila el motor de correo para las arquitecturas pedidas: android/nativo.sh arm64-v8a x86_64
set -euo pipefail
cd "$(dirname "$0")"
ndk=${ANDROID_NDK_LATEST_HOME:-${ANDROID_NDK_HOME:?falta el NDK}}; bin="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin"
for abi in "$@"; do
  case $abi in arm64-v8a) t=aarch64-linux-android ;; armeabi-v7a) t=armv7-linux-androideabi; c=armv7a-linux-androideabi ;; x86_64) t=x86_64-linux-android ;; *) exit 1 ;; esac
  # La de x86_64 solo se usa en el teléfono virtual, con un Google simulado (pruebas/google.py).
  if [ "$abi" = x86_64 ]; then export LEXBUZON_GOOGLE=http://127.0.0.1:8098; else unset LEXBUZON_GOOGLE; fi
  cc="$bin/${c:-$t}30-clang"; v=${t//-/_}
  env "CARGO_TARGET_$(echo $v | tr a-z A-Z)_LINKER=$cc" "CC_$v=$cc" "AR_$v=$bin/llvm-ar" \
    RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-soname,liblexbuzon.so" \
    cargo build --locked --manifest-path nativo/Cargo.toml --release --target $t
  mkdir -p "obra/lib/$abi"; cp "../target/$t/release/liblexbuzon.so" "obra/lib/$abi/"; unset c
done
ls -la obra/lib/*
