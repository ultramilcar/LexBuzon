#!/usr/bin/env bash
# Construye LexBuzon para Android con el SDK, sin Gradle.
# Uso: android/construir.sh "arm64-v8a" salida.apk        (VERSION, VERSIONES y DEPURABLE solo se cambian en las pruebas)
# La biblioteca de cada arquitectura se deja antes en android/obra/lib (android/nativo.sh).
set -euo pipefail
ABIS=$1; SALIDA=$(realpath -m "$2")
cd "$(dirname "$0")"
SDK=${ANDROID_HOME:?}; BT=$SDK/build-tools/35.0.0; JAR=$SDK/platforms/android-35/android.jar
V=${VERSION:-$(tr -d '[:space:]' < version.txt)}; IFS=. read -r a b c <<< "$V"; CODIGO=$((a * 10000 + b * 100 + c))
O=$PWD/obra; rm -rf "$O"/{res,gen,clases,dex,assets,apk}; mkdir -p "$O"/{res,gen,clases,dex,assets/ui,apk/lib}
cp -r app/res/. "$O/res"
[ -z "${VERSIONES:-}" ] || sed -i "s#https://api.github.com[^<]*#$VERSIONES#; s#https://raw.githubusercontent.com[^<]*#${VERSIONES%/*}/android.json#" "$O/res/values/estilos.xml"
cp app/AndroidManifest.xml "$O/"
[ -z "${VERSIONES:-}" ] || sed -i 's/usesCleartextTraffic="false"/usesCleartextTraffic="true"/' "$O/AndroidManifest.xml"
# Solo lo que usa el teléfono.
for f in base.css tema.js nucleo.js iconos.js depurar.js correo.js drive.js drive.css fonts img movil; do cp -r "../ui/$f" "$O/assets/ui/"; done
rm -f "$O/assets/ui/img/icono-nombre.png"
"$BT/aapt2" compile --dir "$O/res" -o "$O/res.zip"
"$BT/aapt2" link -o "$O/base.apk" -I "$JAR" --manifest "$O/AndroidManifest.xml" -A "$O/assets" --java "$O/gen" \
  --min-sdk-version 30 --target-sdk-version 35 --version-code $CODIGO --version-name "$V" ${DEPURABLE:+--debug-mode} "$O/res.zip"
find app/java "$O/gen" -name '*.java' > "$O/fuentes.txt"
javac -encoding UTF-8 --release 17 -classpath "$JAR" -d "$O/clases" -Xlint:-options -nowarn @"$O/fuentes.txt" 2>&1 | grep -vE '^Note:|Picked up' || true
test -f "$O/clases/com/bernardofunes/lexbuzon/Principal.class"
"$BT/d8" --release --lib "$JAR" --min-api 30 --output "$O/dex" $(find "$O/clases" -name '*.class') 2>&1 | grep -v 'Picked up' || true
for x in $ABIS; do mkdir -p "$O/apk/lib/$x"; cp "$O/lib/$x/liblexbuzon.so" "$O/apk/lib/$x/"; done
cp "$O/base.apk" "$O/sin.apk"
(cd "$O/dex" && zip -q "$O/sin.apk" classes.dex); (cd "$O/apk" && zip -q -0 -r "$O/sin.apk" lib)
mkdir -p "$(dirname "$SALIDA")"
"$BT/zipalign" -f -P 16 4 "$O/sin.apk" "$SALIDA"
echo "Listo: $SALIDA ($(stat -c%s "$SALIDA") bytes), versión $V ($CODIGO)"
