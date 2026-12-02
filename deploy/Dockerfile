FROM rust:1.85-bookworm AS builder
WORKDIR /src
COPY . .
RUN cargo build --release -p tetra-server

FROM debian:trixie-slim
RUN useradd --system --home /var/lib/tetra --create-home tetra
COPY --from=builder /src/target/release/tetra-server /usr/local/bin/tetra-server
COPY deploy/tetra-server.toml /etc/tetra/tetra-server.toml
USER tetra
WORKDIR /var/lib/tetra
EXPOSE 8080
ENV TETRA_BIND=0.0.0.0:8080
ENV TETRA_DB=/var/lib/tetra/tetra.db
CMD ["/usr/local/bin/tetra-server"]
