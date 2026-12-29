FROM docker.io/library/rust:1.101.0-slim-trixie@sha256:dd77d35fe86fff5409f650e7af7a216f5d9aa7b13ce1f28d2c964335b6aacb4c AS build
# The Discord gateway uses native TLS, which links against OpenSSL.
RUN apt-get update && apt-get install -y --no-install-recommends libssl-dev pkg-config
WORKDIR /app
COPY . .
RUN cargo build --release --locked && mkdir logs

FROM gcr.io/distroless/cc-debian13:nonroot@sha256:147226966a55b5d45e282d5c504872f2b0abcc2ef2a3a7eba44f8e175f872bdd
WORKDIR /app
COPY --from=build /app/target/release/steward /usr/local/bin/steward
COPY --from=build --chown=nonroot:nonroot /app/logs logs
ENTRYPOINT ["/usr/local/bin/steward"]
