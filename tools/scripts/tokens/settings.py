"""The calibration's settings: where it reads and writes, what it downloads, and the fit's constants."""

from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = ROOT / "target" / "tokens-calibration"
VENV = WORK / "venv"
WEIGHTS_DIR = ROOT / "packages" / "tokens" / "weights"
REPORT_DOC = ROOT / "docs" / "design" / "token-estimates.md"
REPORT_START = "<!-- calibration:start (written by tools/scripts/tokens/calibrate.py) -->"
REPORT_END = "<!-- calibration:end -->"

# Gemma 3's tokenizer, which Google's google-genai SDK downloads for counting Gemini tokens locally (Apache-2.0).
GEMMA_URL = (
    "https://raw.githubusercontent.com/google/gemma_pytorch/cb7c0152a369e43908e769eb09e1ce6043afe084/"
    "tokenizer/gemma3_cleaned_262144_v2.spiece.model"
)
GEMMA_SHA256 = "1299c11d7cf632ef3b4e11937501358ada021bbdf7c47638d13c0ee982f2e79c"

# Public-domain books from Project Gutenberg, for prose beyond technical documentation. Gutenberg revises its files'
# headers, so the report records the SHA-256 each run read rather than pinning one.
GUTENBERG = {
    "pride-and-prejudice": "https://www.gutenberg.org/cache/epub/1342/pg1342.txt",
    "sherlock-holmes": "https://www.gutenberg.org/cache/epub/1661/pg1661.txt",
    "frankenstein": "https://www.gutenberg.org/cache/epub/84/pg84.txt",
}

# Universal Declaration of Human Rights translations (from OHCHR, collected by wooorm/udhr), for text in many scripts.
UDHR_URL = "https://raw.githubusercontent.com/wooorm/udhr/d3d38276c91668df9ac4e33e5dac7cd3a14c12b2/declaration/{code}.html"
# Each translation's code and the script its letters are in. Latin-script ones are the latin-script class, `cjk` ones
# join the CJK class, and the rest are the multilingual class.
UDHR = {
    "spa": "latin", "fra": "latin", "deu_1996": "latin", "por_BR": "latin", "ita": "latin", "nld": "latin",
    "pol": "latin", "ces": "latin", "tur": "latin", "vie": "latin", "ron_2006": "latin", "hun": "latin", "swe": "latin",
    "fin": "latin", "ind": "latin",
    "ell_monotonic": "greek",
    "rus": "cyrillic", "ukr": "cyrillic", "bul": "cyrillic", "srp_cyrl": "cyrillic",
    "heb": "hebrew",
    "arb": "arabic", "pes_1": "arabic", "urd": "arabic",
    "hin": "devanagari", "mar": "devanagari", "ben": "bengali", "tam": "tamil", "tel": "telugu", "guj": "gujarati", "kan": "kannada",
    "mal": "malayalam", "pan": "gurmukhi", "sin": "sinhala",
    "tha": "thai",
    "amh": "ethiopic", "kat": "georgian", "bod": "tibetan", "iii": "yi", "tzm_tfng": "tifinagh", "div": "thaana",
    "ike": "canadian-syllabics", "hye": "armenian", "khm": "khmer", "mya": "myanmar", "lao": "lao",
    "cmn_hans": "cjk", "cmn_hant": "cjk", "jpn": "cjk", "kor": "cjk",
}
# A translation is cut into documents of about this many characters, whole paragraphs each.
UDHR_CHUNK_CHARS = 600

# Claude counts with Anthropic's free count_tokens endpoint. The key is read from this file (`ANTHROPIC_API_KEY=…`),
# or the file ANTHROPIC_ENV_FILE names, at run time only; it is never printed, logged or written anywhere. Counts are
# cached in CLAUDE_CACHE (under target/, never committed), keyed by the model and a hash of the text, so a rerun asks
# only for what it hasn't counted.
ANTHROPIC_ENV_FILE = Path.home() / ".config" / "projections-dev" / "anthropic.env"
CLAUDE_MODEL = "claude-opus-5-5"
CLAUDE_API = "https://api.anthropic.com/v1/messages/count_tokens"
CLAUDE_API_VERSION = "2023-06-01"
CLAUDE_CACHE = WORK / "claude-counts.json"
# What a one-message request adds to its text's count, measured as the count of "a" less one.
CLAUDE_PROBE = "a"
# Requests at a time, and the most per second, well inside the endpoint's rate limits.
CLAUDE_CONCURRENCY = 4
CLAUDE_PER_SECOND = 6
CLAUDE_RETRIES = 6
# The pieces Claude counts one by one, for its per-piece fit: the CLAUDE_PIECES most frequent, and the
# CLAUDE_PIECES_PER_TABLE most frequent of each table's. The rest take o200k's counts, scaled by table.
CLAUDE_PIECES = 2500
CLAUDE_PIECES_PER_TABLE = 120

# The families real tokenizers measure: o200k, cl100k and gemini here, claude through its API.
MEASURED = ["o200k", "cl100k", "claude", "gemini"]
# The families `typical` averages: the current ones, not cl100k.
TYPICAL_OF = ["o200k", "claude", "gemini"]
FAMILY_ORDER = ["typical", "o200k", "cl100k", "claude", "gemini"]
DESCRIPTIONS = {
    "typical": "A current model, whichever: the average of the o200k, claude and gemini columns, its range spanning theirs.",
    "o200k": "OpenAI's o200k_base encoding (GPT-4o, GPT-4.1, o-series, GPT-5), measured with tiktoken.",
    "cl100k": "OpenAI's cl100k_base encoding (GPT-4, GPT-3.5 Turbo, text-embedding-3), measured with tiktoken.",
    "claude": "Claude 4.7 and later (every Claude 5 model), measured with Anthropic's count_tokens endpoint.",
    "gemini": "Gemini, measured with the Gemma 3 SentencePiece tokenizer Google's SDK counts Gemini tokens with locally.",
}

# The scripts whose letters cost by tables of their own, each named in CLASS_RANGES; `other` is any letter no range
# names. Every Indic script has its own: vocabularies cover them very unevenly. Western European accents are `latin`
# and every other Latin letter `latin-extended`, Russian's letters `cyrillic` and other Cyrillic ones
# `cyrillic-extended`: a word of several scripts costs by the one listed last.
SCRIPTS = [
    "latin", "latin-extended", "greek", "cyrillic", "cyrillic-extended", "armenian", "hebrew", "arabic", "devanagari", "bengali", "gurmukhi", "gujarati",
    "oriya", "tamil", "telugu", "kannada", "malayalam", "sinhala", "thai", "lao", "myanmar", "georgian", "ethiopic",
    "khmer", "thaana", "tibetan", "canadian-syllabics", "tifinagh", "yi", "other",
]
TABLES = [
    "spaces", "newlines", "lower", "capitalized", "upper", "common", "prefix", "digits", "punct", "breaks", "cjk", "emoji",
] + SCRIPTS
# The pre-tokenizer the tables are fitted for (packages/tokens/src/weights.rs, PRETOKENIZERS).
PRETOKENIZER = 1
# How the pre-tokenizer classes non-ASCII characters: inclusive ranges of code points and their class, a script's name
# for letters. Anything not listed is a letter of the `other` script.
CLASS_RANGES = [
    ("0080", "009F", "punct"), ("00A0", "00A0", "blank"), ("00A1", "00BF", "punct"), ("00C0", "00D6", "latin"),
    ("00D7", "00D7", "punct"), ("00D8", "00F6", "latin"), ("00F7", "00F7", "punct"), ("00F8", "00FF", "latin"),
    ("0100", "036F", "latin-extended"), ("0370", "03FF", "greek"), ("0400", "0400", "cyrillic-extended"),
    ("0401", "0401", "cyrillic"), ("0402", "040F", "cyrillic-extended"), ("0410", "044F", "cyrillic"),
    ("0450", "0450", "cyrillic-extended"), ("0451", "0451", "cyrillic"), ("0452", "052F", "cyrillic-extended"), ("0530", "058F", "armenian"), ("0590", "05FF", "hebrew"),
    ("0600", "06FF", "arabic"), ("0750", "077F", "arabic"), ("0780", "07BF", "thaana"), ("08A0", "08FF", "arabic"), ("0900", "097F", "devanagari"),
    ("0980", "09FF", "bengali"), ("0A00", "0A7F", "gurmukhi"), ("0A80", "0AFF", "gujarati"), ("0B00", "0B7F", "oriya"),
    ("0B80", "0BFF", "tamil"), ("0C00", "0C7F", "telugu"), ("0C80", "0CFF", "kannada"), ("0D00", "0D7F", "malayalam"),
    ("0D80", "0DFF", "sinhala"), ("0E00", "0E7F", "thai"), ("0E80", "0EFF", "lao"), ("0F00", "0FFF", "tibetan"), ("1000", "109F", "myanmar"),
    ("10A0", "10FF", "georgian"), ("1100", "11FF", "cjk"), ("1200", "139F", "ethiopic"), ("1400", "167F", "canadian-syllabics"), ("1780", "17FF", "khmer"),
    ("18B0", "18FF", "canadian-syllabics"), ("19E0", "19FF", "khmer"), ("1C80", "1C8F", "cyrillic-extended"), ("1C90", "1CBF", "georgian"), ("1E00", "1EFF", "latin-extended"),
    ("1F00", "1FFF", "greek"), ("2000", "200A", "blank"), ("200B", "200C", "punct"), ("200D", "200D", "emoji"),
    ("200E", "2027", "punct"), ("2028", "2029", "newline"), ("202A", "202E", "punct"), ("202F", "202F", "blank"),
    ("2030", "205E", "punct"), ("205F", "205F", "blank"), ("2060", "20E2", "punct"), ("20E3", "20E3", "emoji"),
    ("20E4", "25FF", "punct"), ("2600", "27BF", "emoji"), ("27C0", "2AFF", "punct"), ("2B00", "2BFF", "emoji"),
    ("2C60", "2C7F", "latin-extended"), ("2D00", "2D2F", "georgian"), ("2D30", "2D7F", "tifinagh"), ("2D80", "2DDF", "ethiopic"), ("2DE0", "2DFF", "cyrillic-extended"),
    ("2E00", "2E7F", "punct"), ("2E80", "2FFF", "cjk"), ("3000", "3000", "blank"), ("3001", "33FF", "cjk"),
    ("3400", "4DBF", "cjk"), ("4DC0", "4DFF", "punct"), ("4E00", "9FFF", "cjk"), ("A000", "A4CF", "yi"), ("A640", "A69F", "cyrillic-extended"),
    ("A720", "A7FF", "latin-extended"), ("A960", "A97F", "cjk"), ("AB00", "AB2F", "ethiopic"), ("AB30", "AB6F", "latin-extended"),
    ("AC00", "D7FF", "cjk"), ("D800", "F8FF", "punct"), ("F900", "FAFF", "cjk"), ("FB1D", "FB4F", "hebrew"),
    ("FB50", "FDFF", "arabic"), ("FE00", "FE0F", "emoji"), ("FE10", "FE1F", "cjk"), ("FE20", "FE2F", "latin"),
    ("FE30", "FE4F", "cjk"), ("FE50", "FE6F", "punct"), ("FE70", "FEFE", "arabic"), ("FEFF", "FEFF", "punct"),
    ("FF00", "FFEF", "cjk"), ("FFF0", "FFFF", "punct"), ("1D000", "1D24F", "punct"), ("1F000", "1FAFF", "emoji"),
    ("1FB00", "1FBFF", "punct"), ("20000", "3FFFF", "cjk"), ("E0000", "E007F", "emoji"), ("E0100", "E01EF", "emoji"),
    ("F0000", "10FFFF", "punct"),
]
# Common words: those the training pieces hold at least MIN_COMMON times that are one token, with a leading space and
# without, in every local tokenizer; the MAX_COMMON most frequent, at least MIN_COMMON_LENGTH letters long.
MIN_COMMON = 6
MAX_COMMON = 3000
MIN_COMMON_LENGTH = 3
# A table gets an entry for each length up to the longest that at least this many training pieces have (and every
# shorter one has), at most MAX_LENGTHS; longer pieces cost the last entry plus a fitted cost per character.
MIN_SAMPLES = 80
# Scripts' tables, fitted on far fewer pieces, take a length with at least this many.
MIN_SCRIPT_SAMPLES = 20
MAX_LENGTHS = 24
# The least a whole piece costs at any length, in tokens, so an estimate always grows with its text: without it, a fit
# can leave a piece class nearly free. It's below one token, the least a piece costs in a byte-pair tokenizer, because
# a higher bound for words cost accuracy on real text. The prefix and line-break tables only add to a piece and may cost
# nothing.
MIN_PIECE_COST = 0.5
ADD_ON_TABLES = ["prefix", "breaks"]
# The least each character past a table's last length adds: tokenizers' longest whitespace tokens are about 128
# characters, so even a run of spaces grows by that much.
MIN_BEYOND = 1 / 128
# A script's table with fewer training pieces than this is unmeasured, as `other` (any script no range names) always
# is, and Odia, which the corpus has no text in: each of its letters costs what a letter of the measured scripts
# tokenizers cover least costs on average, rather than whatever an unconstrained fit leaves it. The well-covered
# scripts don't count toward that average.
MIN_TABLE_PIECES = 40
WELL_COVERED_SCRIPTS = ["latin", "latin-extended", "greek", "cyrillic", "cyrillic-extended"]
UNMEASURED_LENGTHS = 8
# Synthetic runs of one blank or punctuation character, for how long runs grow (tokenizers have whole tokens for long
# runs of them): each document is RUN_SEGMENTS runs of RUN_LENGTHS.
RUN_CHARACTERS = ["\n", " ", "\t", "=", "-", "#", "*", "_", ".", "~"]
RUN_DOCUMENTS = 120
# How much a class weighs in the per-document fit, besides 1: synthetic runs say what long pieces cost, but no prompt
# is made of them, so they weigh less than real text.
CLASS_WEIGHTS = {"runs": 0.25}
RUN_SEGMENTS = (1, 4)
RUN_LENGTHS = (8, 600)
# How strongly the per-document fit is held to the per-piece costs, per column.
REGULARIZATION = 0.03
# Tables whose long pieces a tokenizer has to spell out, ASCII words, digits and emoji: a character past the table's
# longest entry costs at least what each character of that entry costs on average. Long runs of blanks or of one
# punctuation character are different (tokenizers have whole tokens for them), and so are words of other scripts,
# whose costs per character vary too much from one language to the next to bound.
SPELLED_TABLES = ["lower", "capitalized", "upper", "digits", "emoji"]

SEED = 20261208
# Documents are chunks of files, split at line breaks.
CHUNK_CHARS = 6000
MIN_DOCUMENT_CHARS = 120
# The most documents a class (or a programming language) contributes, sampled with SEED.
MAX_DOCUMENTS = 360
MAX_CODE_DOCUMENTS = 90
# Synthetic documents per class, each one to SYNTHETIC_PARAGRAPHS paragraphs.
SYNTHETIC_DOCUMENTS = 140
SYNTHETIC_PARAGRAPHS = 6
# One document in TEST_SHARE is held out from fitting and reported on.
TEST_SHARE = 4
# Files larger than this are data, not text anyone prompts with.
MAX_FILE_BYTES = 400_000
RANGE_QUANTILES = (0.05, 0.95)

CODE = {
    "rust": ["*.rs"],
    "typescript": ["*.ts", "*.tsx", "*.mts"],
    "javascript": ["*.mjs", "*.cjs", "*.js"],
    "python": ["*.py"],
    "go": ["*.go"],
    "csharp": ["*.cs"],
    "java": ["*.java"],
    "swift": ["*.swift"],
    "ruby": ["*.rb"],
    "elixir": ["*.ex", "*.exs"],
    "css": ["*.css"],
    "terraform": ["*.tf"],
}
CLASSES = [
    "prose", "markdown", "code", "json", "json-schema", "yaml", "latin-script", "multilingual", "cjk", "emoji", "runs",
]
