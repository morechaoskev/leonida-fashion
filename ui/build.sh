#!/usr/bin/env sh
# Rebuilds ../src/wardrobe.gfx from Wardrobe.hx (needs Haxe 4, Python 3 and Pillow). The result is committed,
# so building the mod doesn't need either.
#
# The way of building a movie for this game is VIper's (crates/viper/menu, GPL-3.0-or-later).
set -eu
cd "$(dirname "$0")"
"${HAXE:-haxe}" -cp . -main Wardrobe -swf wardrobe.swf -swf-version 10 -D swf-header=1920:1080:30:000000 \
  -D no-swf-compress -D swf-script-timeout=5 \
  --macro 'addGlobalMetadata("flash.Boot", "@:build(WardrobeBuild.rootFields())", false)' "$@"
python3 -I pictures.py wardrobe.swf glass
python3 -I swf2gfx.py wardrobe.swf ../src/wardrobe.gfx
rm wardrobe.swf
