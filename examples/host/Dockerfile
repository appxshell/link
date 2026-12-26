# Built from the root of the repository: docker build -f examples/host/Dockerfile -t sample-host .
FROM rust:1-slim-trixie AS build
WORKDIR /link
COPY . .
RUN cargo build --release --locked -p sample-host

FROM debian:trixie-slim
RUN useradd --system --create-home --home-dir /var/lib/sample-host sample-host
COPY --from=build /link/target/release/sample-host /usr/local/bin/
USER sample-host
# A folder inside the volume, whose own root Docker can open to others, which the host refuses.
VOLUME /var/lib/sample-host
ENTRYPOINT ["sample-host", "--state-folder", "/var/lib/sample-host/link"]
