# Static binary in an empty image.
FROM rust:1.97-alpine AS build
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY benches ./benches
COPY prices ./prices
COPY site/ink.css site/ink.js site/thrift.css ./site/
RUN cargo build --release --locked --bin prompt-cache-lint

FROM scratch
COPY --from=build /src/target/release/prompt-cache-lint /prompt-cache-lint
WORKDIR /work
ENTRYPOINT ["/prompt-cache-lint"]
CMD ["--help"]
