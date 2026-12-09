"""The calibration corpus: this repository's own files, public-domain books and synthetic text, in chunks."""

import hashlib
import html
import json
import random
import re
import subprocess
import sys
import urllib.request

from settings import HERE, ROOT, WORK, GUTENBERG, UDHR, UDHR_URL, UDHR_CHUNK_CHARS, RUN_CHARACTERS, RUN_DOCUMENTS, RUN_SEGMENTS, RUN_LENGTHS, SEED, CHUNK_CHARS, MIN_DOCUMENT_CHARS, MAX_DOCUMENTS, MAX_CODE_DOCUMENTS, SYNTHETIC_DOCUMENTS, SYNTHETIC_PARAGRAPHS, TEST_SHARE, MAX_FILE_BYTES, CODE


def download(url, path, sha256=None):
    if not path.exists():
        print(f"downloading {url}", file=sys.stderr)
        with urllib.request.urlopen(url) as response:
            data = response.read()
        path.write_bytes(data)
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    if sha256 and digest != sha256:
        path.unlink()
        raise SystemExit(f"{url}: SHA-256 {digest}, expected {sha256}")
    return digest



def git_files(patterns):
    out = subprocess.run(["git", "ls-files", "-z", "--", *patterns], cwd=ROOT, check=True, capture_output=True).stdout
    paths = [p for p in out.decode().split("\0") if p]
    return [p for p in paths if (ROOT / p).stat().st_size <= MAX_FILE_BYTES]


def read(path):
    try:
        return (ROOT / path).read_text(encoding="utf-8")
    except (UnicodeDecodeError, FileNotFoundError):
        return None


def chunks(text):
    """A text in chunks of at most CHUNK_CHARS, split after a line break."""
    out, current = [], []
    size = 0
    for line in text.splitlines(keepends=True):
        if size + len(line) > CHUNK_CHARS and current:
            out.append("".join(current))
            current, size = [], 0
        current.append(line)
        size += len(line)
    if current:
        out.append("".join(current))
    return [c for c in out if len(c.strip()) >= MIN_DOCUMENT_CHARS]


FENCE = re.compile(r"^(```|~~~).*?^\1[^\n]*$", re.M | re.S)
FRONT_MATTER = re.compile(r"\A---\n.*?\n---\n", re.S)
COMMENT = re.compile(r"<!--.*?-->", re.S)


def prose_of(markdown):
    """A Markdown file's paragraphs of prose: no front matter, code blocks, tables, headings or comments."""
    text = COMMENT.sub("", FENCE.sub("", FRONT_MATTER.sub("", markdown)))
    paragraphs = []
    for block in re.split(r"\n\s*\n", text):
        lines = block.strip().splitlines()
        if not lines or lines[0].startswith(("#", "|", "<", "    ")):
            continue
        paragraphs.append(" ".join(line.strip() for line in lines))
    return "\n\n".join(paragraphs)


def gutenberg_prose():
    texts = {}
    for name, url in GUTENBERG.items():
        path = WORK / f"{name}.txt"
        digest = download(url, path)
        text = path.read_text(encoding="utf-8-sig")
        start = text.find("*** START OF")
        end = text.find("*** END OF")
        body = text[text.find("\n", start) + 1 : end] if start >= 0 and end > start else text
        texts[f"gutenberg/{name}@sha256:{digest[:12]}"] = body.replace("\r\n", "\n")
    return texts


def sample(rng, items, limit):
    items = sorted(items, key=lambda d: d["id"])
    rng.shuffle(items)
    return items[:limit]


def is_test(identifier):
    return int(hashlib.sha256(identifier.encode()).hexdigest(), 16) % TEST_SHARE == 0


def documents_of(cls, texts, limit, rng, language=None):
    out = []
    for name, text in texts.items():
        if not text:
            continue
        for index, chunk in enumerate(chunks(text)):
            identifier = f"{cls}:{name}#{index}"
            out.append({"id": identifier, "class": cls, "language": language, "text": chunk, "test": is_test(name)})
    return sample(rng, out, limit)


def synthetic_documents(cls, paragraphs, rng):
    """Documents of one to SYNTHETIC_PARAGRAPHS paragraphs; the test documents use paragraphs no training one does."""
    pools = {False: [p for i, p in enumerate(paragraphs) if i % TEST_SHARE], True: paragraphs[::TEST_SHARE]}
    joiner = " " if cls == "emoji" else "\n\n"
    out = []
    for index in range(SYNTHETIC_DOCUMENTS):
        test = index % TEST_SHARE == 0
        pool = pools[test]
        count = rng.randint(1, min(SYNTHETIC_PARAGRAPHS, len(pool)))
        text = joiner.join(rng.sample(pool, count))
        language = "mixed" if cls == "multilingual" else None
        out.append({"id": f"{cls}:synthetic#{index}", "class": cls, "language": language, "text": text, "test": test})
    return out


PARAGRAPH = re.compile(r"<(?:p|h1|h2|li)[^>]*>(.*?)</(?:p|h1|h2|li)>", re.S)
TAG = re.compile(r"<[^>]+>")


def udhr_documents():
    """Each translation's paragraphs in documents of about UDHR_CHUNK_CHARS; one document in TEST_SHARE is held out.
    The class is cjk for Chinese, Japanese and Korean, latin-script for languages written in it, and multilingual
    otherwise, with the script as its language."""
    out = []
    for code, script in UDHR.items():
        page = WORK / "udhr" / f"{code}.html"
        page.parent.mkdir(parents=True, exist_ok=True)
        download(UDHR_URL.format(code=code), page)
        paragraphs = [html.unescape(TAG.sub("", p)).strip() for p in PARAGRAPH.findall(page.read_text(encoding="utf-8"))]
        current, index = [], 0
        for paragraph in [p for p in paragraphs if p]:
            current.append(paragraph)
            if sum(len(p) for p in current) >= UDHR_CHUNK_CHARS:
                out.append(udhr_document(code, script, index, current))
                current, index = [], index + 1
        if current:
            out.append(udhr_document(code, script, index, current))
    return out


def udhr_document(code, script, index, paragraphs):
    identifier = f"udhr/{code}#{index}"
    cls = {"cjk": "cjk", "latin": "latin-script"}.get(script, "multilingual")
    language = None if script == "cjk" else script
    return {"id": identifier, "class": cls, "language": language, "text": "\n\n".join(paragraphs), "test": is_test(identifier)}


def run_documents(rng):
    """Runs of one blank or punctuation character, separated by a word, for what long runs cost."""
    out = []
    for index in range(RUN_DOCUMENTS):
        segments = []
        for _ in range(rng.randint(*RUN_SEGMENTS)):
            character = rng.choice(RUN_CHARACTERS)
            length = rng.randint(*RUN_LENGTHS)
            segments.append(character * length)
        text = " word ".join(["Runs:", *segments])
        out.append({"id": f"runs:synthetic#{index}", "class": "runs", "language": None, "text": text, "test": index % TEST_SHARE == 0})
    return out


def corpus():
    rng = random.Random(SEED)
    docs = []
    markdown = {p: read(p) for p in git_files(["*.md"]) if not p.startswith(("CHANGELOG", "changelog.d/"))}
    markdown = {p: t for p, t in markdown.items() if t}
    prose = {p: prose_of(t) for p, t in markdown.items()}
    prose.update(gutenberg_prose())
    docs += documents_of("prose", prose, MAX_DOCUMENTS, rng)
    docs += documents_of("markdown", markdown, MAX_DOCUMENTS, rng)
    for language, patterns in CODE.items():
        texts = {p: read(p) for p in git_files(patterns)}
        docs += documents_of("code", {p: t for p, t in texts.items() if t}, MAX_CODE_DOCUMENTS, rng, language)
    schemas = {p: read(p) for p in git_files(["packages/schemas/schemas/*.json"])}
    other_json = {p: read(p) for p in git_files(["*.json"]) if p not in schemas and not p.endswith("package-lock.json")}
    docs += documents_of("json-schema", {p: t for p, t in schemas.items() if t}, MAX_DOCUMENTS, rng)
    docs += documents_of("json", {p: t for p, t in other_json.items() if t}, MAX_DOCUMENTS, rng)
    docs += documents_of("yaml", {p: read(p) for p in git_files(["*.yaml", "*.yml"])}, MAX_DOCUMENTS, rng)
    synthetic = json.loads((HERE / "synthetic.json").read_text())
    for cls in ["cjk", "multilingual", "emoji"]:
        docs += synthetic_documents(cls, synthetic[cls], rng)
    docs += udhr_documents()
    docs += run_documents(rng)
    return docs
