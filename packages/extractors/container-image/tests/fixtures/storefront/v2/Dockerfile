# The storefront's web image: built in one stage, served from another.
ARG NODE_TAG=22-bookworm-slim
FROM node:${NODE_TAG}@sha256:dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd AS build
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY . .
RUN npm run build

FROM debian:12-slim AS runtime
ARG CADDY_VERSION=2.9.1
ARG CADDY_SHA256=eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates=20230311 curl jq \
    && rm -rf /var/lib/apt/lists/*
RUN curl -fsSLo caddy.tar.gz "https://downloads.example.com/caddy/v${CADDY_VERSION}/caddy_${CADDY_VERSION}_linux_amd64.tar.gz" \
    && echo "${CADDY_SHA256}  caddy.tar.gz" | sha256sum -c - \
    && tar -xzf caddy.tar.gz -C /usr/local/bin caddy \
    && rm caddy.tar.gz
ADD --checksum=sha256:ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff https://downloads.example.com/healthcheck/1.0.0/healthcheck /usr/local/bin/healthcheck
COPY --from=build /app/dist /srv
CMD ["caddy", "file-server", "--root", "/srv"]
