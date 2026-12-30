# Upstream license texts

The [drizzle-schema helper](../scripts/helper.mjs) bundles third-party packages and writes each one's license at its
top, read from the installed package. A package that ships no license file gets its upstream file from here instead:

| Directory     | Package                    | Files     | Source                                                                    | Notes                                                                                                                                                                                       |
| ------------- | -------------------------- | --------- | ------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `drizzle-kit/` | `drizzle-kit` 1.0.0-rc.6 | `LICENSE` | https://github.com/drizzle-team/drizzle-orm at `v1.0.0-rc.6` | The npm package declares MIT but ships no license file. Its repository's `LICENSE`, Apache-2.0, is the only license text upstream, so the helper includes it with the declared license. |

To move to a new version, fetch the file from the upstream repository at the matching tag and update this table.
