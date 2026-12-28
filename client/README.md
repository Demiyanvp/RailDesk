# RailDesk

Source publication for RailDesk.

License: AGPL-3.0, see [LICENCE](LICENCE).

This repository is provided to satisfy source distribution requirements. It is
not a support channel and does not include project CI, internal automation, or
development process documentation.

## Build-time server config

Official builds may inject server configuration at compile time. Public builds
use placeholder server values.

Supported build environment variables:

```sh
RS_PUB_KEY="<input_yours_public_key_here>"
RENDEZVOUS_SERVER="server1.example.com"
RENDEZVOUS_SERVERS="server1.example.com,server2.example.com"
API_SERVER="https://server3.example.com"
```

The variables can be exported in the shell before running the build, or placed
in a local `.env` file used by `build.py`. The `.env` file is intentionally not
tracked.

## Linux deb build

The maintained Linux package path is the Flutter desktop client packaged as a
Debian package.

Tested baseline: Debian 13 x86_64.

Install build dependencies:

```sh
sudo apt update
sudo apt install -y --no-install-recommends \
  bash ca-certificates clang cmake curl gcc g++ git \
  libasound2-dev libclang-dev libgstreamer-plugins-base1.0-dev \
  libgstreamer1.0-dev libgtk-3-dev libpam0g-dev libpulse-dev \
  libxcb-randr0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libxdo-dev libxfixes-dev make nasm ninja-build pkg-config \
  python3 python3-pip tar unzip wget xz-utils yasm zip
```

Install Rust:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. "$HOME/.cargo/env"
rustup default 1.75.0
rustup component add rustfmt
```

Install vcpkg:

```sh
git clone --branch 2023.10.19 --depth=1 https://github.com/microsoft/vcpkg "$HOME/vcpkg"
"$HOME/vcpkg/bootstrap-vcpkg.sh" -disableMetrics
export VCPKG_ROOT="$HOME/vcpkg"
"$VCPKG_ROOT/vcpkg" --disable-metrics install libvpx libyuv opus aom
```

Install Flutter and code generator:

```sh
curl -fsSL https://fvm.app/install.sh | bash
export PATH="$HOME/fvm/bin:$PATH"
fvm global 3.29.0
export PATH="$HOME/fvm/default/bin:$PATH"
flutter config --enable-linux-desktop
flutter precache --linux
cargo install flutter_rust_bridge_codegen --version 1.80.1 --features uuid
```

Build:

```sh
git submodule update --init --recursive
cd flutter
flutter pub get
cd ..
flutter_rust_bridge_codegen \
  --rust-input ./src/flutter_ffi.rs \
  --dart-output ./flutter/lib/generated_bridge.dart \
  --rust-output ./src/bridge_generated.rs \
  --c-output ./flutter/macos/Runner/bridge_generated.h
python3 build.py --flutter
```

The package is written to the repository root as:

```text
raildesk-<version>.deb
```

## Docker build

The included Dockerfile uses the same Linux `.deb` build path.

```sh
docker build -t raildesk-builder .
docker run --rm -it \
  -v "$PWD:/home/user/raildesk" \
  -v raildesk-git-cache:/home/user/.cargo/git \
  -v raildesk-registry-cache:/home/user/.cargo/registry \
  raildesk-builder
```

## Legacy Sciter deb build

The Sciter UI is legacy. The build script still contains a Linux package path
for it.

Additional input:

```sh
wget https://raw.githubusercontent.com/c-smile/sciter-sdk/master/bin.lnx/x64/libsciter-gtk.so
```

Then use the non-Flutter build path:

```sh
git submodule update --init --recursive
python3 res/inline-sciter.py
python3 build.py
```

The script expects `libsciter-gtk.so` in the repository root when packaging the
Sciter Debian package.
