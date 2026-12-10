FROM docker.io/library/rust:1.100.1-slim-trixie@sha256:391b75c3f92c9be38199a8c5b93a4e05394f1b33e288aac99f327706f918a578 AS build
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
