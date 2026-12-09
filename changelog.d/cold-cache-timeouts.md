---
section: behaviour-changes
---

- **`go-public-api` and `nuget-dependencies` default to timeouts sized for a cold cache** (#PR). A first run is cold, on a fresh CI runner, clone or sweep, and large Go root modules timed out at the 4-minute default with an empty Go build cache on 2 vCPUs (traefik 414 s, consul 399 s, dagger 326 s), while jellyfin's NuGet restore took 179 s of 180. `go-public-api` now defaults to 10 minutes and `nuget-dependencies` to 7, about 1.5× the slowest cold run seen. Warm runs don't change; only an extraction that really hangs takes longer to fail. A definition's `execution.timeoutMs` still overrides either.
