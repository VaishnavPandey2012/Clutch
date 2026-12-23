#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
cargo build --release --locked -p clutch
bundle=target/Clutch.app
mkdir -p "$bundle/Contents/MacOS"
cp target/release/clutch "$bundle/Contents/MacOS/Clutch"
python3 packaging/notices.py "$(rustc -vV | sed -n 's/^host: //p')"
mkdir -p "$bundle/Contents/Resources"
cp LICENSE target/ThirdParty.txt "$bundle/Contents/Resources/"
cp packaging/macos/Info.plist "$bundle/Contents/Info.plist"
plutil -lint "$bundle/Contents/Info.plist"
codesign --force --sign - "$bundle"
codesign --verify --strict "$bundle"
