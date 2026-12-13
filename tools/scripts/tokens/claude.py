"""Claude's token counts, from Anthropic's free count_tokens endpoint, cached under target/.

The API key is read from ANTHROPIC_ENV_FILE (or the file the environment variable of that name gives) when the first
uncached count is needed, kept in this process only, and never printed, logged or written: errors name the HTTP status
and Anthropic's error type, nothing of the request.
"""

import hashlib
import json
import os
import sys
import threading
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from settings import (
    ANTHROPIC_ENV_FILE,
    CLAUDE_API,
    CLAUDE_API_VERSION,
    CLAUDE_CACHE,
    CLAUDE_CONCURRENCY,
    CLAUDE_MODEL,
    CLAUDE_PER_SECOND,
    CLAUDE_PROBE,
    CLAUDE_RETRIES,
)


def read_key():
    path = Path(os.environ.get("ANTHROPIC_ENV_FILE", ANTHROPIC_ENV_FILE))
    if not path.exists():
        raise SystemExit(f"Claude counts need an Anthropic API key: put ANTHROPIC_API_KEY=… in {path}")
    for line in path.read_text().splitlines():
        name, _, value = line.strip().partition("=")
        if name.removeprefix("export ").strip() == "ANTHROPIC_API_KEY" and value.strip():
            return value.strip().strip("'\"")
    raise SystemExit(f"{path} has no ANTHROPIC_API_KEY")


class Claude:
    """Counts texts with CLAUDE_MODEL, less the request's own overhead; each text is asked about once, ever."""

    def __init__(self):
        self.cache = json.loads(CLAUDE_CACHE.read_text()) if CLAUDE_CACHE.exists() else {}
        self.key = None
        self.lock = threading.Lock()
        self.next_slot = 0.0
        self.overhead = self.raw(CLAUDE_PROBE) - 1

    def digest(self, text):
        return hashlib.sha256(f"{CLAUDE_MODEL}\0{text}".encode()).hexdigest()

    def raw(self, text):
        """The endpoint's count for one user message holding the text."""
        cached = self.cache.get(self.digest(text))
        if cached is not None:
            return cached
        count = self.request(text)
        with self.lock:
            self.cache[self.digest(text)] = count
        return count

    def count(self, text):
        return self.raw(text) - self.overhead

    def count_all(self, texts):
        """Counts many texts, CLAUDE_CONCURRENCY at a time and at most CLAUDE_PER_SECOND, saving the cache as it goes."""
        missing = sorted({t for t in texts if self.digest(t) not in self.cache})
        if missing:
            print(f"claude: counting {len(missing)} texts ({len(texts) - len(missing)} cached)", file=sys.stderr)
        done = 0
        with ThreadPoolExecutor(CLAUDE_CONCURRENCY) as pool:
            for _ in pool.map(self.raw, missing):
                done += 1
                if done % 200 == 0:
                    self.save()
                    print(f"claude: {done}/{len(missing)}", file=sys.stderr)
        self.save()
        return {t: self.count(t) for t in texts}

    def count_pieces(self, pieces):
        """Counts pieces as they occur in text: alone, the endpoint's message template counts a leading space as a token
        of its own. Each piece follows a context it can't merge with, and the context's own count is taken away."""
        contexts = {piece: piece_context(piece) for piece in pieces}
        raw = self.count_all(sorted({c + p for p, c in contexts.items()} | set(contexts.values())))
        return {piece: raw[context + piece] - raw[context] for piece, context in contexts.items()}

    def save(self):
        with self.lock:
            CLAUDE_CACHE.write_text(json.dumps(self.cache, sort_keys=True))

    def wait_turn(self):
        with self.lock:
            now = time.monotonic()
            slot = max(now, self.next_slot)
            self.next_slot = slot + 1 / CLAUDE_PER_SECOND
        time.sleep(max(0.0, slot - now))

    def request(self, text):
        if self.key is None:
            self.key = read_key()
        body = json.dumps({"model": CLAUDE_MODEL, "messages": [{"role": "user", "content": text}]}).encode()
        headers = {"x-api-key": self.key, "anthropic-version": CLAUDE_API_VERSION, "content-type": "application/json"}
        for attempt in range(CLAUDE_RETRIES):
            self.wait_turn()
            try:
                with urllib.request.urlopen(urllib.request.Request(CLAUDE_API, body, headers)) as response:
                    return json.load(response)["input_tokens"]
            except urllib.error.HTTPError as error:
                if error.code not in (429, 500, 502, 503, 529) or attempt == CLAUDE_RETRIES - 1:
                    raise SystemExit(f"count_tokens failed: HTTP {error.code} {error_type(error)}") from None
                time.sleep(float(error.headers.get("retry-after") or 2**attempt))
            except urllib.error.URLError as error:
                if attempt == CLAUDE_RETRIES - 1:
                    raise SystemExit(f"count_tokens failed: {error.reason}") from None
                time.sleep(2**attempt)
        raise SystemExit("count_tokens failed")


def piece_context(piece):
    """What a piece is counted after: a word, which a leading space joins as it would in text; else a word and a full
    stop, which a word or a number starts after; else a word and a line break, after which punctuation starts."""
    if piece[0] == " ":
        return "a"
    if piece[0].isalnum() or not piece[0].isascii():
        return "a."
    return "a\n"


def error_type(error):
    """Anthropic's error type and message, such as `rate_limit_error`; never the request."""
    try:
        detail = json.loads(error.read())["error"]
        return f"{detail['type']}: {detail.get('message', '')}"
    except (ValueError, KeyError, TypeError):
        return ""
