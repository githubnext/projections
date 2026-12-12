#!/usr/bin/env python3
"""Fits a version of the token estimator's weight table, packages/tokens/weights/<version>.json, against real tokenizers.

Run it from anywhere: `python3 tools/scripts/tokens/calibrate.py --estimator <version>`. A version that main already
has is shipped and never changes, so it refuses one; a recalibration is a new version. It needs network access, and
never in the product: it makes a virtual environment under target/tokens-calibration/ with the pinned packages in
requirements.txt (pip honours PIP_INDEX_URL), downloads OpenAI's o200k and cl100k encodings (through tiktoken) and
Gemma 3's SentencePiece model, the tokenizer Gemini shares (pinned by commit and SHA-256), counts Claude's tokens with
Anthropic's free count_tokens endpoint (claude.py: it needs an API key, and caches every count), and assembles a corpus
from this repository's own files (MIT), public-domain books from Project Gutenberg, translations of the Universal
Declaration of Human Rights and the synthetic text in synthetic.json. Nothing it downloads or counts is committed.

It splits every document with the crate's own pre-tokenizer (the `pieces` example), first to find the common words
(one token in every local tokenizer), then with them; counts every piece and every document with each tokenizer; and
fits each family's costs: per piece first, by non-negative least squares, then per document, toward those piece costs,
so that what tokenizers merge across pieces is accounted for. Claude counts only its CLAUDE_PIECES most frequent pieces
one by one; the rest take o200k's counts, scaled. The `typical` column averages the current families. Each family's
range is where 90% of its training documents' real counts fell.

It writes the table, the error per class and family into the calibration section of docs/design/token-estimates.md, a
summary to target/tokens-calibration/report.json, and the shared cases' answers
(packages/schemas/fixtures/token-estimates.json) through the crate's `conformance` example.
"""

import json
import os
import subprocess
import sys
from collections import Counter
from pathlib import Path

from settings import HERE, ROOT, WORK, VENV, WEIGHTS_DIR, GEMMA_URL, GEMMA_SHA256, MEASURED, TYPICAL_OF, FAMILY_ORDER, DESCRIPTIONS, PRETOKENIZER, SCRIPTS, CLASS_RANGES, MIN_COMMON, MAX_COMMON, MIN_COMMON_LENGTH, CLAUDE_PIECES, CLAUDE_PIECES_PER_TABLE
from corpus import download, corpus
from fit import table_lengths, fit_family, average_columns, measured_range
from report import evaluate, write_report
from claude import Claude


def main():
    version = estimator_argument()
    ensure_environment()
    WORK.mkdir(parents=True, exist_ok=True)
    refuse_shipped(version)
    tokenizers = load_tokenizers()
    documents = corpus()
    train = [d for d in documents if not d["test"]]
    print(f"corpus: {len(documents)} documents", file=sys.stderr)
    table = {"estimator": version, "pretokenizer": PRETOKENIZER, "default": "typical", "scripts": SCRIPTS, "classes": [list(r) for r in CLASS_RANGES], "common": []}
    split_pieces(documents, table)
    table["common"] = common_words(train, tokenizers)
    split_pieces(documents, table)
    counts = count_tokens(documents, tokenizers)
    count_claude(documents, train, counts)
    lengths = table_lengths(train)
    columns = {family: fit_family(family, documents, counts, lengths) for family in MEASURED}
    columns["typical"] = average_columns([columns[f] for f in TYPICAL_OF], lengths)
    for family in MEASURED:
        columns[family]["range"] = measured_range(columns[family], train, family)
    columns["typical"]["spans"] = TYPICAL_OF
    write_weights(version, table, columns)
    report = evaluate(columns, [d for d in documents if d["test"]], documents)
    (WORK / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    write_report(report, version)
    refresh_conformance(version)
    print(json.dumps(report["summary"], indent=2))


def estimator_argument():
    if len(sys.argv) != 3 or sys.argv[1] != "--estimator" or not sys.argv[2].isdigit():
        raise SystemExit("usage: calibrate.py --estimator <version>")
    return sys.argv[2]


def refuse_shipped(version):
    """A version on main has shipped, and a shipped version never changes. Without origin/main to look in, whether it
    has can't be told, so that fails too."""
    git = lambda *args: subprocess.run(["git", *args], cwd=ROOT, capture_output=True).returncode == 0  # noqa: E731
    if not git("rev-parse", "--verify", "--quiet", "origin/main^{commit}"):
        raise SystemExit("can't tell whether this version has shipped without origin/main: run `git fetch origin main`")
    if git("cat-file", "-e", f"origin/main:packages/tokens/weights/{version}.json"):
        raise SystemExit(f"estimator {version} has shipped and never changes; calibrate a new version instead")


# The environment.


def ensure_environment():
    """Re-runs this script in its own virtual environment, made on first use."""
    if Path(sys.prefix).resolve() == VENV.resolve():
        return
    python = VENV / "bin" / "python"
    if not python.exists():
        WORK.mkdir(parents=True, exist_ok=True)
        subprocess.run([sys.executable, "-m", "venv", str(VENV)], check=True)
        subprocess.run([str(python), "-m", "pip", "install", "-q", "-r", str(HERE / "requirements.txt")], check=True)
    os.execv(str(python), [str(python), __file__, *sys.argv[1:]])



def load_tokenizers():
    """Each measured family's counting function."""
    os.environ.setdefault("TIKTOKEN_CACHE_DIR", str(WORK / "tiktoken"))
    import sentencepiece
    import tiktoken

    gemma = WORK / "gemma3.spiece.model"
    download(GEMMA_URL, gemma, GEMMA_SHA256)
    o200k = tiktoken.get_encoding("o200k_base")
    cl100k = tiktoken.get_encoding("cl100k_base")
    sp = sentencepiece.SentencePieceProcessor(model_file=str(gemma))
    return {
        "o200k": lambda text: len(o200k.encode_ordinary(text)),
        "cl100k": lambda text: len(cl100k.encode_ordinary(text)),
        "gemini": lambda text: len(sp.encode(text)),
    }



# Pieces and counts.


def split_pieces(documents, table):
    """Each document's pieces, from the crate's own pre-tokenizer with the candidate table: [(text, [(table, length), …])]."""
    candidate = WORK / "candidate.json"
    candidate.write_text(json.dumps(serialized(table)))
    subprocess.run(["cargo", "build", "-q", "-p", "projections-tokens", "--example", "pieces"], cwd=ROOT, check=True)
    binary = ROOT / "target" / "debug" / "examples" / "pieces"
    lines = "".join(json.dumps({"id": i, "text": d["text"]}) + "\n" for i, d in enumerate(documents))
    out = subprocess.run([str(binary), "--weights", str(candidate)], input=lines.encode(), check=True, capture_output=True).stdout
    for line in out.decode().split("\n")[:-1]:
        record = json.loads(line)
        documents[record["id"]]["pieces"] = [(text, [tuple(t) for t in terms]) for text, terms in record["pieces"]]


WORD_TABLES = {"lower", "capitalized", "upper"}


def common_words(train, tokenizers):
    """The words of ASCII letters the training pieces hold most often that are one token, with a leading space and
    without, in every local tokenizer."""
    frequency = Counter()
    for d in train:
        for text, terms in d["pieces"]:
            tables = [table for table, _ in terms]
            prefixed = tables[0] == "prefix"
            if set(tables[prefixed:]) <= WORD_TABLES and tables[prefixed:]:
                frequency[text[1:] if prefixed else text.lstrip(" ")] += 1
    single = lambda word: all(count(word) == 1 and count(" " + word) == 1 for count in tokenizers.values())
    candidates = [w for w, n in frequency.items() if n >= MIN_COMMON and len(w) >= MIN_COMMON_LENGTH and single(w)]
    candidates.sort(key=lambda w: (-frequency[w], w))
    return sorted(candidates[:MAX_COMMON])


def count_tokens(documents, tokenizers):
    """Every unique piece's and every document's count per local family."""
    unique = sorted({text for d in documents for text, _ in d["pieces"]})
    print(f"counting {len(unique)} unique pieces", file=sys.stderr)
    pieces = {family: {text: count(text) for text in unique} for family, count in tokenizers.items()}
    for d in documents:
        d["actual"] = {family: count(d["text"]) for family, count in tokenizers.items()}
    return pieces


def count_claude(documents, train, counts):
    """Claude's count of every document, and of the training pieces with anything but whitespace in them (the endpoint
    refuses blank text) that are among the CLAUDE_PIECES most frequent or the CLAUDE_PIECES_PER_TABLE most frequent of
    their first table. Every other piece takes o200k's count, scaled by how Claude's counts of its table's counted pieces
    compare (or all counted pieces', for a table with none)."""
    claude = Claude()
    totals = claude.count_all([d["text"] for d in documents])
    for d in documents:
        d["actual"]["claude"] = totals[d["text"]]
    frequency = Counter()
    table_of = {}
    for d in train:
        for text, terms in d["pieces"]:
            if text.strip():
                frequency[text] += 1
                table_of[text] = terms[-1][0]
    chosen = {text for text, _ in frequency.most_common(CLAUDE_PIECES)}
    by_table = {}
    for text, _ in frequency.most_common():
        by_table.setdefault(table_of[text], []).append(text)
    for texts in by_table.values():
        chosen.update(texts[:CLAUDE_PIECES_PER_TABLE])
    counted = claude.count_pieces(sorted(chosen))
    o200k = counts["o200k"]
    def ratio(texts):
        return sum(counted[t] for t in texts) / max(1, sum(o200k[t] for t in texts))
    overall = ratio(list(counted))
    ratios = {table: ratio([t for t in texts if t in counted]) for table, texts in by_table.items()}
    scale = lambda text: ratios.get(table_of.get(text), overall) or overall
    counts["claude"] = {text: counted.get(text, o200k[text] * scale(text)) for text in o200k}


def write_weights(version, table, columns):
    families = {}
    for family in FAMILY_ORDER:
        column = columns[family]
        bounds = {"spans": column["spans"]} if "spans" in column else {"range": column["range"]}
        families[family] = {"description": DESCRIPTIONS[family], **bounds, "tables": column["tables"]}
    (WEIGHTS_DIR / f"{version}.json").write_text(compact_json({**serialized(table), "families": families}) + "\n")


def serialized(table):
    """The table as weights.json holds it: the common words in one string, a space between each."""
    return {**table, "common": " ".join(table["common"])}


def compact_json(value, indent=0):
    """JSON with each object on its own lines and each array of numbers or strings on one."""
    pad = " " * indent
    if isinstance(value, dict):
        items = [f'{pad}  {json.dumps(k)}: {compact_json(v, indent + 2).lstrip()}' for k, v in value.items()]
        return pad + "{\n" + ",\n".join(items) + "\n" + pad + "}"
    if isinstance(value, list) and all(not isinstance(v, (dict, list)) or all(not isinstance(x, (dict, list)) for x in v) for v in value):
        if any(isinstance(v, list) for v in value):
            return pad + "[\n" + ",\n".join(pad + "  " + json.dumps(v, ensure_ascii=False) for v in value) + "\n" + pad + "]"
        return pad + json.dumps(value, ensure_ascii=False)
    return pad + json.dumps(value, ensure_ascii=False)



def refresh_conformance(version):
    """Rewrites the shared cases' answers, when the crate ships the version (lib.rs, VERSIONS)."""
    shipped = subprocess.run(["cargo", "run", "-q", "-p", "projections-tokens", "--example", "conformance", "--", "--versions"], cwd=ROOT, check=True, capture_output=True)
    if version not in shipped.stdout.decode().split():
        print(f"add estimator {version} to VERSIONS in packages/tokens/src/lib.rs and tests/versions.rs, then run the conformance example with --write", file=sys.stderr)
        return
    subprocess.run(["cargo", "run", "-q", "-p", "projections-tokens", "--example", "conformance", "--", "--write"], cwd=ROOT, check=True)


if __name__ == "__main__":
    main()
