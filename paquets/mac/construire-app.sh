#!/bin/sh
# Assemble SKEMZ.app (universelle : Apple Silicon + Intel) à partir de deux
# binaires, puis la signe « ad hoc ».
#
# - Sur un Mac (Actions GitHub ou à la main) : binaires faits par cargo,
#   outils d'Apple (lipo, codesign).
# - Depuis Linux (construire-paquets.sh) : binaires faits par zig, outils
#   llvm-lipo (paquet llvm), rcodesign (cargo install apple-codesign), python3.
#
# Usage : construire-app.sh BIN_ARM64 BIN_X86_64 VERSION DOSSIER_SORTIE
set -eu
ARM=$1; X86=$2; VERSION=$3; OUT=$4
ICI=$(cd "$(dirname "$0")" && pwd)
RACINE=$(cd "$ICI/../.." && pwd)
SUR_MAC=false
if [ "$(uname)" = Darwin ]; then SUR_MAC=true; fi
LIPO=${LIPO:-$(command -v llvm-lipo || command -v llvm-lipo-18 || command -v lipo)}
TMP=$(mktemp -d)
cp "$ARM" "$TMP/arm64"; cp "$X86" "$TMP/x86_64"

# L'éditeur de liens de zig répète certaines bibliothèques système : on
# nettoie chaque architecture avant de les réunir. (Inutile sur un Mac :
# l'éditeur de liens d'Apple ne le fait pas.)
if [ "$SUR_MAC" = false ]; then
  OBJDUMP=${OBJDUMP:-$(command -v llvm-objdump || command -v llvm-objdump-18)}
  for A in arm64 x86_64; do
    "$OBJDUMP" --macho --bind --lazy-bind --weak-bind "$TMP/$A" | tail -n +2 > "$TMP/$A.avant"
    python3 "$ICI/dedoublonner_dylibs.py" "$TMP/$A"
    "$OBJDUMP" --macho --bind --lazy-bind --weak-bind "$TMP/$A" | tail -n +2 > "$TMP/$A.apres"
    # Garde-fou : chaque symbole doit venir de la même bibliothèque qu'avant.
    if ! cmp -s "$TMP/$A.avant" "$TMP/$A.apres"; then
      echo "ERREUR : le nettoyage a changé les liaisons de $A" >&2
      exit 1
    fi
  done
fi

APP="$OUT/SKEMZ.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
"$LIPO" -create -output "$APP/Contents/MacOS/skemz" "$TMP/arm64" "$TMP/x86_64"
chmod 755 "$APP/Contents/MacOS/skemz"
cp "$RACINE/assets/icon/SKEMZ.icns" "$APP/Contents/Resources/SKEMZ.icns"
BUILD=$(echo "$VERSION" | tr -d '.')
sed -e "s/@VERSION@/$VERSION/" -e "s/@BUILD@/$BUILD/" "$ICI/Info.plist" > "$APP/Contents/Info.plist"
printf 'APPL????' > "$APP/Contents/PkgInfo"

# Signature ad hoc : indispensable pour qu'un Mac Apple Silicon lance l'app.
if [ "$SUR_MAC" = true ]; then
  codesign --force --sign - "$APP"
  if ! codesign -dv "$APP" 2>&1 | grep -q "Signature=adhoc"; then
    echo "ERREUR : signature ad hoc absente" >&2
    exit 1
  fi
else
  rcodesign sign "$APP" >/dev/null
  # (« rcodesign verify » se trompe sur les signatures ad hoc : on lit la signature.)
  if ! rcodesign print-signature-info "$APP/Contents/MacOS/skemz" | grep -q "ADHOC"; then
    echo "ERREUR : signature ad hoc absente" >&2
    exit 1
  fi
fi
echo "Signature ad hoc : OK"
rm -rf "$TMP"
echo "OK : $APP"
