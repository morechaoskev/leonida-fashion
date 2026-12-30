#!/bin/bash
# Makes the zip for the players out of the finished files. Usage: pack.sh <folder with the .asi and the DLL> <zip>
set -e
from=$(cd "$1" && pwd); zip=$(realpath -m "$2"); here=$(cd "$(dirname "$0")" && pwd)
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
mkdir -p "$t/files"
cp "$from/LeonidaFashion.asi" "$from/viper_wardrobe_fashion.dll" "$t/"
for f in Install.bat Check.bat Update.bat README.txt files/setup.ps1; do cp "$here/zip/$f" "$t/$f"; done
# Windows' own line ends, everywhere.
for f in Install.bat Check.bat Update.bat README.txt files/setup.ps1; do sed -i 's/\r$//; s/$/\r/' "$t/$f"; done
chmod 644 "$t"/*.* "$t"/files/*
rm -f "$zip"; (cd "$t" && zip -q -X -r "$zip" LeonidaFashion.asi viper_wardrobe_fashion.dll Install.bat Check.bat Update.bat README.txt files)
unzip -l "$zip"
