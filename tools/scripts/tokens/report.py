"""The report: each family's error per class on the held-out documents, written into the design document."""

import subprocess
from collections import Counter, defaultdict

from settings import ROOT, REPORT_DOC, REPORT_START, REPORT_END, MEASURED, TYPICAL_OF, FAMILY_ORDER, CHUNK_CHARS, RANGE_QUANTILES, CLASSES, CLAUDE_MODEL
from fit import estimate, quantile

# A class's documents grouped further, by programming language or by script.
SUBGROUPS = {
    "code": "Code, by language",
    "multilingual": "Languages in other scripts, by script (`mixed` is synthetic text in several)",
}


def errors(pairs):
    """Signed relative errors of (estimate, actual) pairs."""
    return [(e - a) / a for e, a in pairs if a]


def stats(columns, family, docs):
    """A family's error on documents: median signed, median and 90th-percentile absolute, and the share in range."""
    pairs, within = [], []
    for d in docs:
        value, low, high = estimate(columns[family], d, columns)
        actual = d["actual"][family]
        pairs.append((value, actual))
        within.append(low <= actual <= high)
    signed = errors(pairs)
    absolute = [abs(e) for e in signed]
    return {
        "documents": len(signed),
        "median": round(100 * quantile(signed, 0.5), 1),
        "medianAbsolute": round(100 * quantile(absolute, 0.5), 1),
        "p90Absolute": round(100 * quantile(absolute, 0.9), 1),
        "withinRange": round(100 * sum(within) / len(within), 1),
    }


def baseline(docs, family):
    """`characters / 4`'s median absolute error, for comparison."""
    absolute = [abs(e) for e in errors([(max(1, round(len(d["text"]) / 4)), d["actual"][family]) for d in docs])]
    return round(100 * quantile(absolute, 0.5), 1)


def evaluate(columns, test, documents):
    groups = defaultdict(list)
    for d in test:
        groups[d["class"]].append(d)
    groups["all"] = test
    report = {
        "model": CLAUDE_MODEL,
        "corpus": dict(Counter(d["class"] for d in documents)),
        "families": {f: {cls: stats(columns, f, groups[cls]) for cls in CLASSES + ["all"]} for f in MEASURED},
        "baseline": {cls: baseline(groups[cls], "o200k") for cls in CLASSES},
        "subgroups": {},
        "typical": {},
        "ranges": {f: columns[f]["range"] for f in FAMILY_ORDER if "range" in columns[f]},
    }
    for cls in SUBGROUPS:
        by = defaultdict(list)
        for d in groups[cls]:
            by[d["language"]].append(d)
        report["subgroups"][cls] = {k: {f: stats(columns, f, docs) for f in MEASURED} for k, docs in sorted(by.items())}
    for cls in CLASSES + ["all"]:
        covered = []
        for d in groups[cls]:
            _, low, high = estimate(columns["typical"], d, columns)
            covered.append(all(low <= d["actual"][f] <= high for f in TYPICAL_OF))
        report["typical"][cls] = round(100 * sum(covered) / len(covered), 1)
    report["summary"] = {
        f: {cls: [s["medianAbsolute"], s["p90Absolute"]] for cls, s in report["families"][f].items()} for f in MEASURED
    }
    return report


def cell(s):
    return f"{s['medianAbsolute']:.1f}% · {s['p90Absolute']:.1f}%"


def write_report(report, version):
    lines = [REPORT_START, "", f"Estimator {version}, on held-out documents.", ""]
    lines.append(
        "Each cell is the median and the 90th-percentile absolute error of the estimate on documents of that class "
        f"(chunks of up to {CHUNK_CHARS:,} characters, and of the Universal Declaration of Human Rights by paragraphs). "
        "The class's row gives the number of documents; `chars / 4` is the median error of dividing characters by four "
        "on o200k, for comparison."
    )
    lines += ["", "| Class | " + " | ".join(MEASURED) + " | `chars / 4` |", "|---|" + "---|" * (len(MEASURED) + 1)]
    for cls in CLASSES + ["all"]:
        families = report["families"]
        cells = [cell(families[f][cls]) for f in MEASURED] + [f"{report['baseline'].get(cls, 0):.1f}%" if cls != "all" else ""]
        lines.append(f"| {cls} ({families['o200k'][cls]['documents']}) | " + " | ".join(cells) + " |")
    for cls, title in SUBGROUPS.items():
        lines += ["", f"{title}:", "", "| | " + " | ".join(MEASURED) + " |", "|---|" + "---|" * len(MEASURED)]
        for key, families in report["subgroups"][cls].items():
            lines.append(f"| {key} ({families['o200k']['documents']}) | " + " | ".join(cell(families[f]) for f in MEASURED) + " |")
    lines += [
        "",
        f"Each measured family's range holds {int(round((RANGE_QUANTILES[1] - RANGE_QUANTILES[0]) * 100))}% of the "
        "training documents' counts. On the held-out documents, real counts fell within it:",
        "",
        "| Family | `low` | `high` | Held-out counts in range |",
        "|---|---|---|---|",
    ]
    for family, rng in report["ranges"].items():
        share = report["families"][family]["all"]["withinRange"]
        lines.append(f"| {family} | {rng['low'] / 10:.1f}% | {rng['high'] / 10:.1f}% | {share:.0f}% |")
    spanned = ", ".join(TYPICAL_OF)
    lines += [
        "",
        f"`typical` averages {spanned}, and its range runs from the lowest to the highest end of theirs. It held all "
        "three families' real counts for:",
        "",
        "| Class | Documents in range |",
        "|---|---|",
    ]
    for cls, share in report["typical"].items():
        lines.append(f"| {cls} | {share:.0f}% |")
    lines += ["", f"`claude` was counted with `{report['model']}`.", "", REPORT_END]
    doc = REPORT_DOC.read_text()
    start, end = doc.index(REPORT_START), doc.index(REPORT_END) + len(REPORT_END)
    REPORT_DOC.write_text(doc[:start] + "\n".join(lines) + doc[end:])
    # The repository's formatter aligns the tables.
    subprocess.run(["npm", "exec", "--", "oxfmt", str(REPORT_DOC)], cwd=ROOT, check=True)
