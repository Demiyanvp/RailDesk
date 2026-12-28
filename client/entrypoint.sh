#!/bin/sh
set -eu

cd "$HOME/raildesk" || exit 1

# shellcheck source=/dev/null
. "$HOME/.cargo/env"

export VCPKG_ROOT="${VCPKG_ROOT:-/vcpkg}"
export PATH="$HOME/fvm/default/bin:$HOME/fvm/bin:$PATH"

if [ "$#" -eq 0 ]; then
  set -- --flutter
fi

cd flutter
flutter pub get
cd ..

"$HOME/.cargo/bin/flutter_rust_bridge_codegen" \
  --rust-input ./src/flutter_ffi.rs \
  --dart-output ./flutter/lib/generated_bridge.dart \
  --rust-output ./src/bridge_generated.rs \
  --c-output ./flutter/macos/Runner/bridge_generated.h

exec python3 build.py "$@"
