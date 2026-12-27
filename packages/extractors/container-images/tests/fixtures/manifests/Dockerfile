# Synthetic: each digest is the sha256 of the manifest saved under .container-manifests/sha256.
FROM registry.example.test/team/base@sha256:07c76fffd09ab1d415a37f5f74fd89b95ac355cde950b4136e36bfe42132491d AS single
FROM --platform=linux/arm64 registry.example.test/team/multi:1.0@sha256:ba475165b1d35b75db789f9b40ec52c5f56db805b250f06828b6894249bb3ff9 AS picked
FROM registry.example.test/team/multi@sha256:ba475165b1d35b75db789f9b40ec52c5f56db805b250f06828b6894249bb3ff9 AS unpicked
FROM --platform=linux/s390x registry.example.test/team/multi@sha256:ba475165b1d35b75db789f9b40ec52c5f56db805b250f06828b6894249bb3ff9 AS unlisted
FROM registry.example.test/team/tampered@sha256:abababababababababababababababababababababababababababababababab AS mismatch
FROM registry.example.test/team/absent@sha256:cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd AS absent
FROM alpine:3.20 AS tagged
FROM scratch
COPY --from=single / /
