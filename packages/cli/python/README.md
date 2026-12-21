---
description: The Python extractor SDK, githubnext-projections, which the CLI also bundles
---

# Python extractor SDK

`githubnext-projections` is the Python library for writing a Projections
[extractor](../../../docs/contracts/extractors.md): a process that reads one
extractor request on stdin and writes one extraction on stdout. Its
`projections` module does what
[`@githubnext/projections-sdk/extractor`](../../sdk/README.md) does for
TypeScript: it reads the request, with accessors for what extractors usually
read, and writes the extraction with the protocol's fields filled in and its
items in the Engine's order, so an extractor handles none of the protocol's
JSON. It needs Python 3.9 or later and uses only the standard library. No SDK is
required: an extractor can be written in any language.

```python
from projections import request, result

entities = {
    f"file:{path}": {"kind": "file", "label": path}
    for path in request.files()
    if path.endswith(".toml")
}
result(entities=entities)
```

Start with [your first extractor](../../../docs/guides/first-extractor.md),
which writes one in Python.

## Pin it

Install the SDK in the environment your extractor runs in, at the release of the
Projections that runs it (see [Versions](#versions)). It isn't on PyPI yet; pip
and uv install it from the release's tag, `vX.Y.Z` for the version
`projections --version` prints:

```sh
pip install "githubnext-projections @ git+https://github.com/githubnext/projections@vX.Y.Z#subdirectory=packages/cli/python"
```

Without one, the extractor still runs: the CLI bundles the same module and falls
back to it when nothing installed provides `projections`, so a Python extractor
needs nothing installed to start. The SDK the extractor's environment installed,
the version it pins, always comes first. An extraction made with the bundled
copy says so among its limitations ("No githubnext-projections is installed for
this extractor…"), and its stderr ends with the same warning. To run an
extractor by hand with the bundled copy, put its directory on `PYTHONPATH`:
`PYTHONPATH="$(projections __python-path)" python3 extract.py`.

## Versions

The package is released with Projections and has its version. Use the version of
the Projections that runs your extractor; a request from another protocol
version fails with a message saying so.

## Development

`python3 -m unittest discover -s packages/cli/python/tests` runs its tests. The
cases every SDK shares run through its conformance driver (`conformance/`) with
`npm run tools -- test sdk-conformance`; see
[conformance](../../../docs/contracts/extractors.md#conformance). Its constants,
shared messages, token weights and protocol types (`_contract.py`,
`_token_weights.py`, `schema.py`) are generated from the SDK contract and the
schemas by `tools/sdkgen`. `runner/sitecustomize.py` isn't part of the package:
it is the CLI's fallback, which serves the bundled copy only when nothing
installed provides `projections` (`packages/cli/src/python.rs`).

The SDKs in every language share their concepts and names, differing only where
a language's idioms require it; a change to one is checked against the others in
[SDK consistency](../../../docs/contracts/extractors.md#sdk-consistency).
