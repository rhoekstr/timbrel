#!/bin/sh
# Takes the picture that other sites show beside a link, and the icon for a phone's home screen.
# Run it when the look of the console changes, after build-web.sh. It needs Chrome:
#   CHROME=/path/to/chrome ./scripts/take-pictures.sh
set -eu
cd "$(dirname "$0")/.."
python3 -m http.server 8790 --bind 127.0.0.1 --directory web 2>/dev/null &
trap 'kill $!' EXIT
curl --silent --fail --retry 20 --retry-connrefused --retry-delay 1 --output /dev/null http://127.0.0.1:8790/icon.svg

take() {
  rm -f "web/$2"
  "$CHROME" --headless --hide-scrollbars --virtual-time-budget=5000 \
    --window-size="$1" --screenshot="$PWD/web/$2" "http://127.0.0.1:8790/$3"
  [ -s "web/$2" ] # Chrome does not say when it fails.
}
take 1200,630 share.jpg share/picture.html
take 180,180 icon.png icon.svg
