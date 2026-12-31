ARG DAGNET_SOURCE=release
FROM python:3.12-slim-trixie AS base
RUN python -m pip install --no-cache-dir uv==0.12.9 \
    && useradd --uid 10001 --create-home dagnet \
    && install -d -o dagnet -g dagnet /project /control /objects

FROM base AS install-release
ARG DAGNET_VERSION
RUN test -n "$DAGNET_VERSION" && python -m pip install --no-cache-dir --only-binary=:all: "dagnet==$DAGNET_VERSION"

FROM base AS install-wheels
COPY dist/test/dagnet-*.whl /wheels/
RUN python -m pip install --no-cache-dir /wheels/*.whl && rm -rf /wheels

FROM install-${DAGNET_SOURCE} AS runtime
WORKDIR /project
USER 10001:10001
ENTRYPOINT ["dgn"]

FROM runtime AS server
COPY deploy/server.toml /etc/dagnet/server.toml
CMD ["server", "--config", "/etc/dagnet/server.toml"]

FROM runtime AS location
COPY --chown=10001:10001 crates/dagnet-cli/tests/dispatch/orders/ /project/
CMD ["location-worker", "serve", "--target", "local"]
