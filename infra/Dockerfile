FROM rust:1.94.1-bookworm@sha256:6ae102bdbf528294bc79ad6e1fae682f6f7c2a6e6621506ba959f9685b308a55 AS build
WORKDIR /build
# The image pins the compiler. Do not request optional host-toolchain components in the build stage.
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps/api ./apps/api
COPY tests/fixtures/legacy-web/dashboard ./tests/fixtures/legacy-web/dashboard
COPY apps/worker ./apps/worker
COPY apps/simulator ./apps/simulator
COPY apps/lab ./apps/lab
COPY apps/indexer ./apps/indexer
COPY apps/signer-fixture ./apps/signer-fixture
COPY migrations ./migrations
COPY docs/contracts ./docs/contracts
COPY sdk/typescript ./sdk/typescript
COPY tests/fixtures/legacy-web/website ./tests/fixtures/legacy-web/website
COPY tests/fixtures/legacy-web/developer ./tests/fixtures/legacy-web/developer
RUN cargo build --locked --release --workspace

FROM debian:bookworm-slim@sha256:99c0b25c46d0214d5a2091092e7908907dcaecd6a962cde0ac700acee222b6f3 AS runtime
RUN useradd --uid 10001 --create-home azums
COPY --from=build /build/target/release/azums-api /usr/local/bin/azums-api
COPY --from=build /build/target/release/azums-worker /usr/local/bin/azums-worker
COPY --from=build /build/target/release/azums-simulator /usr/local/bin/azums-simulator
COPY --from=build /build/target/release/azums-lab /usr/local/bin/azums-lab
COPY --from=build /build/target/release/azums-indexer /usr/local/bin/azums-indexer
COPY --from=build /build/target/release/azums-signer-fixture /usr/local/bin/azums-signer-fixture
RUN mkdir -p /var/lib/azums-signer && chown 10001:10001 /var/lib/azums-signer
USER 10001
EXPOSE 8080
CMD ["azums-api"]
