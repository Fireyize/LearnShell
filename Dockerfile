# The LearnShell server. The desktop app isn't part of the image.
FROM rust:1.100.1-slim-bookworm AS build
# Use the image's toolchain as is, without the extra components rust-toolchain.toml asks for.
ENV RUSTUP_TOOLCHAIN=1.100.1
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p learnshell-server && mkdir /data

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /src/target/release/learnshell /usr/local/bin/learnshell
# The data folder belongs to the image's non-root user (65532), so a fresh volume is writable.
COPY --from=build --chown=65532:65532 /data /data
ENV LEARNSHELL_ADDR=0.0.0.0:4580 \
    LEARNSHELL_DATA=/data
EXPOSE 4580
VOLUME /data
ENTRYPOINT ["/usr/local/bin/learnshell"]
