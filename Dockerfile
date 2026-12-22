FROM rust@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d

ARG UID=1000
ARG GID=1000

ENV DEBIAN_FRONTEND=noninteractive \
    LANG=C.UTF-8 \
    LC_ALL=C.UTF-8 \
    TERM=xterm-256color \
    PYTHONDONTWRITEBYTECODE=1 \
    CARGO_HOME=/tmp/cargo

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        python3 \
        python3-pil \
        fonts-dejavu-core \
        procps \
        ncurses-bin \
        make \
        curl \
        ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && curl -fsSL -o /tmp/nf.zip https://github.com/ryanoasis/nerd-fonts/releases/download/v3.4.0/NerdFontsSymbolsOnly.zip \
    && echo "8e617904b980fe3648a4b116808788fe50c99d2d495376cb7c0badbd8a564c47  /tmp/nf.zip" | sha256sum -c - \
    && mkdir -p /usr/share/fonts/truetype/nerd-fonts \
    && python3 -c "import zipfile; z=zipfile.ZipFile('/tmp/nf.zip'); open('/usr/share/fonts/truetype/nerd-fonts/SymbolsNerdFontMono-Regular.ttf','wb').write(z.read('SymbolsNerdFontMono-Regular.ttf'))" \
    && rm -f /tmp/nf.zip \
    && rustup component add rustfmt clippy \
    && groupadd -g "${GID}" builder \
    && useradd -m -u "${UID}" -g "${GID}" -s /bin/bash builder \
    && mkdir -p /work /tmp/cargo \
    && chown -R "${UID}:${GID}" /work /tmp/cargo

USER ${UID}:${GID}
WORKDIR /work

CMD ["bash"]
