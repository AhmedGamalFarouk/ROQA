#!/bin/sh
# Renders each still: sh render.sh name width height
C="/c/Program Files/Google/Chrome/Application/chrome.exe"
"$C" --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=2 --window-size=$2,$3 --screenshot="$(cygpath -w "$PWD/$1.png")" "file:///$(cygpath -m "$PWD/$1.html")" 2>/dev/null
