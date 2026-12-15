#!/usr/bin/env python3
"""Builds the SDK's bundled fonts, vendor/fonts/: Projector Sans and Projector Mono.

Projector Sans is a modified Mona Sans and Projector Mono a modified Monaspace Neon, both under the SIL Open Font
License 1.1. Both are fetched at a pinned commit and checked against a pinned SHA-256, then:

- given its chosen default glyphs: the stylistic sets in DEFAULT_ALTERNATES frozen in, their alternates drawn for
  the characters they cover, in every context (canvas measurement too), with no CSS;
- instanced: every axis but weight pinned (Mona Sans at width 100 and optical size 20, its text "Regular"; Monaspace
  Neon at width 100 and slant 0), and weight limited to 400-700, the weights the product's tokens use;
- subset to the Latin, punctuation and symbols the product's interfaces and renderers draw (and box drawing for the
  monospace face), with the OpenType features they use, and without hinting;
- given a one-instruction control value program (`prep`), so FreeType runs them through its TrueType interpreter,
  which leaves advances as designed, rather than its autohinter, which with full hinting and no subpixel positioning
  (headless Chromium on Linux) widens text by up to a tenth and gives each glyph of the monospace face its own width;
- renamed, because the licence's Reserved Font Names ("Mona"; "Monaspace" and its subfamilies) may not be used
  by modified versions;
- written as WOFF2, with the upstream licence texts beside them.

vendor/fonts/README.md, kept by hand, says the same for the fonts' users: keep it in step with FONTS below.

Same inputs and the pinned fontTools, Brotli and uharfbuzz (scripts/fonts-requirements.txt), same bytes. fontTools lays
out GSUB and GPOS with HarfBuzz's repacker, which uharfbuzz provides, and lays them out differently without it, so the
script requires it rather than falling back:

    python3 -m venv /tmp/fonts && /tmp/fonts/bin/pip install -r packages/renderers/sdk/scripts/fonts-requirements.txt
    /tmp/fonts/bin/python packages/renderers/sdk/scripts/fonts.py            # fetches the pinned files from GitHub
    /tmp/fonts/bin/python packages/renderers/sdk/scripts/fonts.py --check    # fails if vendor/fonts would change
"""

import argparse
import copy
import hashlib
import io
import json
import sys
import urllib.parse
import urllib.request
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont, newTable
from fontTools.ttLib.tables import ttProgram
from fontTools.varLib import instancer

OUTPUT = Path(__file__).resolve().parent.parent / 'vendor' / 'fonts'

# The product draws Latin text, so both faces keep Basic Latin, Latin-1 and Latin Extended-A, then the punctuation
# and symbols its interfaces and renderers use: dashes, quotes, ellipses, bullets, arrows, math signs, the keyboard
# modifier keys, check marks and a few Greek letters used as symbols. A code point a face doesn't have is skipped.
TEXT = [
    (0x0020, 0x007E),
    (0x00A0, 0x017F),
    (0x0192, 0x0192),
    (0x02C6, 0x02C7),
    (0x02D8, 0x02DD),
    (0x0394, 0x0394),
    (0x03A9, 0x03A9),
    (0x03BC, 0x03BC),
    (0x03C0, 0x03C0),
    (0x2002, 0x200B),
    (0x2010, 0x2027),
    (0x2030, 0x2033),
    (0x2039, 0x203A),
    (0x2044, 0x2044),
    (0x20AC, 0x20AC),
    (0x2116, 0x2116),
    (0x2122, 0x2122),
    (0x2190, 0x21FF),
    (0x2202, 0x2202),
    (0x2206, 0x2206),
    (0x220F, 0x2219),
    (0x221A, 0x221E),
    (0x222B, 0x222B),
    (0x2248, 0x2248),
    (0x2260, 0x2265),
    (0x2298, 0x2298),
    (0x22C5, 0x22C5),
    (0x22EF, 0x22EF),
    (0x2318, 0x2318),
    (0x2325, 0x2325),
    (0x25A0, 0x25FF),
    (0x2713, 0x2718),
    (0x27F3, 0x27F3),
]
# Monospace text also draws trees and tables: box drawing and block elements.
BOXES = [(0x2500, 0x259F)]
# Kerning and marks, ligatures and contextual alternates (Monaspace's texture healing), localized forms, case-sensitive
# punctuation and the tabular figures of `font-variant-numeric: tabular-nums`.
FEATURES = ['kern', 'mark', 'mkmk', 'ccmp', 'locl', 'liga', 'calt', 'rlig', 'case', 'tnum', 'pnum']

# Each font's default glyphs, chosen for the product's pictures: the upstream stylistic sets whose alternates replace
# the default forms (see `freeze`). Projector Sans takes Mona Sans's wider, serifed capital I (ss02), lowercase l with
# a tail (ss03), double-storey a (ss05) and double-storey g (ss06); Projector Mono keeps Monaspace Neon's. A later
# choice is a change here.
DEFAULT_ALTERNATES = {
    'Projector Sans': ['ss02', 'ss03', 'ss05', 'ss06'],
    'Projector Mono': [],
}

FONTS = [
    {
        'name': 'Projector Sans',
        'file': 'projector-sans.woff2',
        'license': 'LICENSE-Projector-Sans.txt',
        'upstream': 'Mona Sans',
        'repository': 'github/mona-sans',
        'commit': '4bc6ba8b354c36b4fb66d32cd67b4c1f2beb0a06',
        'path': 'fonts/variable/MonaSansVF[wdth,opsz,wght].ttf',
        'sha256': '9d96bf1303b964cc9101ea2419de780204cb6ace16375b017b66d1fe98a3a435',
        'license_path': 'OFL.txt',
        'license_sha256': '9261dcb61fb5e3c587d50d7a9fdae12bc7422d8822d7ac06b8f34550479575de',
        'axes': {'wdth': 100, 'opsz': 20, 'wght': (400, 400, 700)},
        'unicodes': TEXT,
    },
    {
        'name': 'Projector Mono',
        'file': 'projector-mono.woff2',
        'license': 'LICENSE-Projector-Mono.txt',
        'upstream': 'Monaspace Neon',
        'repository': 'githubnext/monaspace',
        'commit': 'f31794b6e9e65698a062262e2f826f679dcb7070',
        'path': 'fonts/Variable Fonts/Monaspace Neon/Monaspace Neon Var.ttf',
        'sha256': 'e3cc8bf1c4a0384309d584c0dce9291166535066c538e60e2d5ac444b76fec4c',
        'license_path': 'LICENSE',
        'license_sha256': '0e84e5f7dd6f05e74a00f2fb828ca43e489d954f5509ff0fa439ea18c0d35fe9',
        'axes': {'wdth': 100, 'slnt': 0, 'wght': (400, 400, 700)},
        'unicodes': TEXT + BOXES,
    },
]

# Lay out GSUB and GPOS with HarfBuzz's repacker, failing without uharfbuzz rather than writing other bytes.
CONFIG = {'fontTools.ttLib.tables.otBase:USE_HARFBUZZ_REPACKER': True}

# Names that must not survive in a modified font: the Reserved Font Names, and the upstream's own family names.
RESERVED = ['Mona', 'Monaspace', 'Neon', 'Argon', 'Xenon', 'Radon', 'Krypton']


def fetch(font, path, sha256, source):
    """The pinned upstream file, from a local checkout at the pinned commit (`--source`) or from GitHub."""
    if source:
        data = (Path(source[font['repository']]) / path).read_bytes()
    else:
        url = f"https://raw.githubusercontent.com/{font['repository']}/{font['commit']}/{urllib.parse.quote(path)}"
        with urllib.request.urlopen(url, timeout=60) as response:
            data = response.read()
    digest = hashlib.sha256(data).hexdigest()
    if digest != sha256:
        sys.exit(f"{font['repository']}/{path} at {font['commit'][:8]}: expected SHA-256 {sha256}, got {digest}")
    return data


def rename(ttfont, family):
    """Names the font `family` (Regular), with no trace of the upstream family names in the name table."""
    postscript = family.replace(' ', '')
    names = ttfont['name']
    for record in list(names.names):
        # Preferred family and subfamily, the sample text, the variations PostScript name prefix and the named
        # instances' names: the instanced font has no named instances or STAT names left to keep.
        if record.nameID in (16, 17, 19, 21, 22, 25) or record.nameID > 255:
            names.removeNames(nameID=record.nameID)
    revision = f"{ttfont['head'].fontRevision:.3f}"
    regular = f'{postscript}-Regular'
    for name_id, value in {1: family, 2: 'Regular', 3: f'{revision};{regular}', 4: family, 5: f'Version {revision}', 6: regular}.items():
        names.setName(value, name_id, 3, 1, 0x409)
        names.removeNames(nameID=name_id, platformID=1)
    if 'STAT' in ttfont:
        del ttfont['STAT']
    if 'fvar' in ttfont:
        for instance in ttfont['fvar'].instances:
            instance.subfamilyNameID = 2
            instance.postscriptNameID = 0xFFFF
        ttfont['fvar'].instances = []
        for axis in ttfont['fvar'].axes:
            axis.axisNameID = names.addMultilingualName({'en': {'wght': 'Weight'}.get(axis.axisTag, axis.axisTag)}, ttfont, minNameID=256, mac=False)
    for record in names.names:
        text = record.toUnicode()
        # The copyright (0), trademark (7), manufacturer, designer, URLs and licence (8-14) name the upstream, as
        # attribution must; every other name may not.
        if record.nameID not in (0, 7, 8, 9, 10, 11, 12, 13, 14):
            for reserved in RESERVED:
                if reserved.lower() in text.lower():
                    sys.exit(f'{family}: name {record.nameID} still says {reserved!r}: {text!r}')


def lookup_subtables(table, index):
    """The subtables of lookup `index` with their lookup type, extension subtables unwrapped."""
    lookup = table.LookupList.Lookup[index]
    for subtable in lookup.SubTable:
        if lookup.LookupType == 7:
            yield subtable.ExtensionLookupType, subtable.ExtSubTable
        else:
            yield lookup.LookupType, subtable


def freeze(ttfont, features):
    """
    Makes the single substitutions of the GSUB `features` (stylistic sets) the font's defaults, as pyftfeatfreeze does
    and further: the cmap maps each character a set covers to its alternate, and every GSUB lookup that reads one of the
    replaced glyphs reads its alternate too (a coverage or class gains it, a substitution or ligature starting from it
    gains one starting from the alternate), and writes the alternate where it wrote the replaced glyph (`ﬂ` decomposes
    to `f` and the tailed `l`; `f` `l` ligates to the tailed `ﬂ`). The alternates keep their own kerning and mark
    anchors. Nothing reaches the replaced glyphs afterwards, so subsetting drops them.
    """
    if not features:
        return
    table = ttfont['GSUB'].table
    chosen = {}
    for record in table.FeatureList.FeatureRecord:
        if record.FeatureTag in features:
            for index in record.Feature.LookupListIndex:
                for kind, subtable in lookup_subtables(table, index):
                    if kind != 1:
                        sys.exit(f'{record.FeatureTag} has a lookup of type {kind}; freeze() reads single substitutions only')
                    chosen.update(subtable.mapping)
    missing = [tag for tag in features if not any(r.FeatureTag == tag for r in table.FeatureList.FeatureRecord)]
    if missing or not chosen:
        sys.exit(f'No stylistic set {missing or features} to freeze')
    alternate = lambda glyph: chosen.get(glyph, glyph)
    for cmap in ttfont['cmap'].tables:
        cmap.cmap = {code: alternate(glyph) for code, glyph in cmap.cmap.items()}

    def widen(glyphs):
        return glyphs + [chosen[glyph] for glyph in glyphs if glyph in chosen and chosen[glyph] not in glyphs]

    def widen_classes(class_def):
        if class_def is not None:
            for glyph, value in list(class_def.classDefs.items()):
                if glyph in chosen:
                    class_def.classDefs.setdefault(chosen[glyph], value)

    for index in range(len(table.LookupList.Lookup)):
        for kind, subtable in lookup_subtables(table, index):
            if kind in (1, 2, 3):
                entries = subtable.mapping if kind in (1, 2) else subtable.alternates
                written = {
                    source: (alternate(target) if kind == 1 else [alternate(glyph) for glyph in target])
                    for source, target in entries.items()
                }
                for source, target in list(written.items()):
                    if source in chosen and chosen[source] not in written and target not in (chosen[source], [chosen[source]]):
                        written[chosen[source]] = target
                entries.clear()
                entries.update(written)
            elif kind == 4:
                ligatures = subtable.ligatures
                for first, entries in list(ligatures.items()):
                    for ligature in entries:
                        ligature.LigGlyph = alternate(ligature.LigGlyph)
                    for ligature in list(entries):
                        components = [alternate(glyph) for glyph in ligature.Component]
                        if alternate(first) == first and components == ligature.Component:
                            continue
                        added = type(ligature)()
                        added.LigGlyph, added.Component, added.CompCount = ligature.LigGlyph, components, len(components) + 1
                        ligatures.setdefault(alternate(first), [])
                        if not any(other.Component == components for other in ligatures[alternate(first)]):
                            ligatures[alternate(first)].append(added)
            elif kind in (5, 6):
                if subtable.Format == 1:
                    # A rule that reads a replaced glyph (Catalan `l·l`: `l`, a middle dot, `l`) gains a twin reading
                    # the alternates, for the same first glyph.
                    if set(subtable.Coverage.glyphs) & chosen.keys():
                        sys.exit(f'GSUB lookup {index}, a glyph-sequence context, starts from a replaced glyph; freeze() does not handle it')
                    for rules in getattr(subtable, 'ChainSubRuleSet', None) or getattr(subtable, 'SubRuleSet', None) or []:
                        listed = rules.ChainSubRule if hasattr(rules, 'ChainSubRule') else rules.SubRule
                        for rule in list(listed):
                            fields = [name for name in ('Backtrack', 'Input', 'LookAhead') if hasattr(rule, name)]
                            if not any(glyph in chosen for name in fields for glyph in getattr(rule, name)):
                                continue
                            twin = copy.deepcopy(rule)
                            for name in fields:
                                setattr(twin, name, [alternate(glyph) for glyph in getattr(rule, name)])
                            listed.append(twin)
                for name in ('Coverage', 'InputCoverage', 'BacktrackCoverage', 'LookAheadCoverage'):
                    for coverage in (lambda value: value if isinstance(value, list) else [value] if value else [])(getattr(subtable, name, None)):
                        coverage.glyphs = widen(coverage.glyphs)
                for name in ('ClassDef', 'InputClassDef', 'BacktrackClassDef', 'LookAheadClassDef'):
                    widen_classes(getattr(subtable, name, None))
            elif kind == 8:
                glyphs = set(subtable.Coverage.glyphs).union(*(c.glyphs for c in subtable.BacktrackCoverage + subtable.LookAheadCoverage))
                if glyphs & chosen.keys():
                    sys.exit(f'GSUB lookup {index}, a reverse chaining substitution, reads replaced glyphs; freeze() does not handle it')


def build(font, source):
    data = fetch(font, font['path'], font['sha256'], source)
    ttfont = TTFont(io.BytesIO(data), recalcTimestamp=False, cfg=CONFIG)
    ttfont = instancer.instantiateVariableFont(ttfont, font['axes'], updateFontNames=False)
    ttfont.recalcTimestamp = False
    instanced = io.BytesIO()
    ttfont.save(instanced)
    ttfont = TTFont(instanced, recalcTimestamp=False, cfg=CONFIG)
    freeze(ttfont, DEFAULT_ALTERNATES[font['name']])
    options = subset.Options()
    options.layout_features = FEATURES
    options.hinting = False
    options.name_IDs = ['*']
    options.name_languages = [0x409]
    options.name_legacy = False
    options.notdef_outline = True
    options.recalc_timestamp = False
    options.flavor = 'woff2'
    subsetter = subset.Subsetter(options)
    subsetter.populate(unicodes=[code for first, last in font['unicodes'] for code in range(first, last + 1)])
    subsetter.subset(ttfont)
    rename(ttfont, font['name'])
    program = ttProgram.Program()
    program.fromAssembly(['SVTCA[0]'])
    ttfont['prep'] = newTable('prep')
    ttfont['prep'].program = program
    ttfont.flavor = 'woff2'
    ttfont.recalcTimestamp = False
    output = io.BytesIO()
    ttfont.save(output, reorderTables=True)
    license_text = fetch(font, font['license_path'], font['license_sha256'], source)
    return {font['file']: output.getvalue(), font['license']: license_text}


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n', 1)[0])
    parser.add_argument('--check', action='store_true', help='fail if vendor/fonts differs from what the script writes')
    parser.add_argument('--mona-sans', help='a local checkout of github/mona-sans at the pinned commit')
    parser.add_argument('--monaspace', help='a local checkout of githubnext/monaspace at the pinned commit')
    arguments = parser.parse_args()
    source = None
    if arguments.mona_sans or arguments.monaspace:
        if not (arguments.mona_sans and arguments.monaspace):
            parser.error('--mona-sans and --monaspace go together')
        source = {'github/mona-sans': arguments.mona_sans, 'githubnext/monaspace': arguments.monaspace}
    files = {}
    for font in FONTS:
        files.update(build(font, source))
    files['vendor.json'] = (
        json.dumps(
            {
                'name': 'Projector Sans and Projector Mono (modified Mona Sans and Monaspace Neon)',
                'version': f"{FONTS[0]['commit'][:8]}+{FONTS[1]['commit'][:8]}",
                'license': 'OFL-1.1',
                'source': [f"https://github.com/{font['repository']}/tree/{font['commit']}" for font in FONTS],
            },
            indent=2,
        )
        + '\n'
    ).encode()
    if arguments.check:
        stale = [name for name, data in files.items() if not (OUTPUT / name).exists() or (OUTPUT / name).read_bytes() != data]
        if stale:
            sys.exit(f"vendor/fonts is out of date: {', '.join(stale)}; run scripts/fonts.py")
        print('vendor/fonts is current')
        return
    OUTPUT.mkdir(parents=True, exist_ok=True)
    for name, data in files.items():
        (OUTPUT / name).write_bytes(data)
    for font in FONTS:
        print(f"{font['file']}: {len(files[font['file']]):,} bytes")


if __name__ == '__main__':
    main()
