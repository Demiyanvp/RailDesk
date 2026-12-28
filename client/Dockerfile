FROM debian:trixie-slim

WORKDIR /
ARG DEBIAN_FRONTEND=noninteractive

ENV VCPKG_FORCE_SYSTEM_BINARIES=1
ENV VCPKG_ROOT=/vcpkg
ENV HOME=/home/user
ENV PATH=/home/user/fvm/default/bin:/home/user/fvm/bin:/home/user/.cargo/bin:$PATH

RUN apt update -y && \
    apt install --yes --no-install-recommends \
        bash \
        ca-certificates \
        clang \
        cmake \
        curl \
        gcc \
        g++ \
        git \
        libasound2-dev \
        libclang-dev \
        libgstreamer-plugins-base1.0-dev \
        libgstreamer1.0-dev \
        libgtk-3-dev \
        libpam0g-dev \
        libpulse-dev \
        libxcb-randr0-dev \
        libxcb-shape0-dev \
        libxcb-xfixes0-dev \
        libxdo-dev \
        libxfixes-dev \
        make \
        nasm \
        ninja-build \
        pkg-config \
        python3 \
        python3-pip \
        sudo \
        tar \
        unzip \
        wget \
        xz-utils \
        yasm \
        zip && \
        rm -rf /var/lib/apt/lists/*

RUN git clone --branch 2023.10.19 --depth=1 https://github.com/microsoft/vcpkg /vcpkg && \
    /vcpkg/bootstrap-vcpkg.sh -disableMetrics && \
    /vcpkg/vcpkg --disable-metrics install libvpx libyuv opus aom

RUN groupadd -r user && \
    useradd -r -g user user --home /home/user && \
    mkdir -p /home/user/raildesk && \
    chown -R user: /home/user && \
    echo "user ALL=(ALL) NOPASSWD:ALL" | tee /etc/sudoers.d/user >/dev/null

WORKDIR /home/user

USER user

RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs > rustup.sh && \
    chmod +x rustup.sh && \
    ./rustup.sh -y && \
    rm rustup.sh && \
    . "$HOME/.cargo/env" && \
    rustup default 1.75.0 && \
    rustup component add rustfmt

RUN curl -fsSL https://fvm.app/install.sh | bash && \
    fvm global 3.29.0 && \
    flutter config --enable-linux-desktop && \
    flutter precache --linux

RUN . "$HOME/.cargo/env" && \
    cargo install flutter_rust_bridge_codegen --version 1.80.1 --features uuid

USER root

COPY ./entrypoint.sh /entrypoint.sh
RUN chmod +x /entrypoint.sh

ENTRYPOINT ["/entrypoint.sh"]
