# syntax=docker/dockerfile:1.7

FROM node:26-slim AS web
RUN npm install --global pnpm@12.23.0 && pnpm config set store-dir /pnpm-store
WORKDIR /src/web
COPY web/package.json web/pnpm-lock.yaml ./
RUN --mount=type=cache,target=/pnpm-store pnpm install --frozen-lockfile
COPY web/ ./
RUN pnpm build

FROM rust:1.97-slim-trixie AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY broker broker
COPY shim shim
# The broker embeds the UI at compile time.
COPY --from=web /src/web/dist web/dist
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked \
    && mkdir -p /out/state \
    && cp target/release/git-signer-broker target/release/git-signer-shim /out/

# `docker build --target shim --output type=local,dest=dist .` exports a Linux shim binary.
FROM scratch AS shim
COPY --from=build /out/git-signer-shim /

FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=build /out/git-signer-broker /usr/local/bin/git-signer-broker
COPY --from=build --chown=nonroot:nonroot /out/state /var/lib/git-signer
VOLUME /var/lib/git-signer
EXPOSE 7443
ENTRYPOINT ["/usr/local/bin/git-signer-broker"]
CMD ["/var/lib/git-signer/broker.toml"]
