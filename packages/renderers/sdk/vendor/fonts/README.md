# Projections Sans and Projections Mono

The fonts the renderer SDK's `fonts.css` declares, so pictures look the same on
every machine, including one with no fonts installed. Both are Modified
Versions, under the SIL Open Font License 1.1, of fonts by GitHub:

- `projections-sans.woff2`, **Projections Sans**, is Mona Sans from
  https://github.com/github/mona-sans at
  `4bc6ba8b354c36b4fb66d32cd67b4c1f2beb0a06`
  (`fonts/variable/MonaSansVF[wdth,opsz,wght].ttf`, SHA-256
  `9d96bf1303b964cc9101ea2419de780204cb6ace16375b017b66d1fe98a3a435`). Licence:
  `LICENSE-Projections-Sans.txt`, the upstream `OFL.txt`. Axes: wdth pinned at
  100, opsz pinned at 20, wght 400-700.
- `projections-mono.woff2`, **Projections Mono**, is Monaspace Neon from
  https://github.com/githubnext/monaspace at
  `f31794b6e9e65698a062262e2f826f679dcb7070`
  (`fonts/Variable Fonts/Monaspace Neon/Monaspace Neon Var.ttf`, SHA-256
  `e3cc8bf1c4a0384309d584c0dce9291166535066c538e60e2d5ac444b76fec4c`). Licence:
  `LICENSE-Projections-Mono.txt`, the upstream `LICENSE`. Axes: wdth pinned at
  100, slnt pinned at 0, wght 400-700.

Each was instanced (every axis but weight pinned, weight limited to the 400-700
the product uses), subset to the Latin, punctuation and symbols the product
draws (box drawing too in the monospace face) and to the OpenType features it
uses, stripped of hinting, given a one-instruction `prep` program (so FreeType
draws them with its TrueType interpreter, which keeps their advances, rather
than its autohinter), renamed and written as WOFF2. They are renamed because the
licence reserves the upstream names ("Mona"; "Monaspace" and its subfamilies)
for the original versions: these are not Mona Sans or Monaspace, and are not
endorsed by their authors.

`scripts/fonts.py` writes this directory from the pinned upstream files; with
the fontTools and Brotli versions `scripts/fonts-requirements.txt` pins, it
writes the same bytes. See its docstring for how to run it.
