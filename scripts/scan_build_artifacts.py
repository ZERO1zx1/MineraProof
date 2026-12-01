"""Check built artifacts without displaying any candidate secret values."""
import argparse
import hashlib
from pathlib import Path
import re
import sys
import zipfile

PATTERNS = {
    "PEM private key": re.compile(
        rb"-----BEGIN (?:RSA |EC |DSA |OPENSSH |ENCRYPTED )?PRIVATE KEY-----"
        rb"[\r\n ]+[A-Za-z0-9+/=\r\n ]{40,16000}"
        rb"-----END (?:RSA |EC |DSA |OPENSSH |ENCRYPTED )?PRIVATE KEY-----"
    ),
    "GitHub token": re.compile(rb"\b(?:gh[pousr]_[A-Za-z0-9]{36,255}|github_pat_[A-Za-z0-9_]{65,255})\b"),
    "Google API key": re.compile(rb"\bAIza[A-Za-z0-9_-]{35}\b"),
    "AWS key ID": re.compile(rb"\b(?:AKIA|ASIA)[A-Z0-9]{16}\b"),
    "Resend key": re.compile(rb"\bre_[A-Za-z0-9]{8,10}_[A-Za-z0-9_-]{18,38}\b"),
}
def findings(stream):
    previous = b""
    labels = set()
    while data := stream.read(1024 * 1024):
        window = previous + data
        labels.update(label for label, pattern in PATTERNS.items() if pattern.search(window))
        previous = window[-17000:]
    return sorted(labels)

def scan(path):
    hits = []
    if path.suffix.lower() in {".apk", ".zip"}:
        with zipfile.ZipFile(path) as archive:
            for info in archive.infolist():
                if info.is_dir():
                    continue
                with archive.open(info) as part:
                    hits.extend((info.filename, label) for label in findings(part))
    else:
        with path.open("rb") as stream:
            hits.extend((path.name, label) for label in findings(stream))
    return hits

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths", nargs="+", type=Path)
    args = parser.parse_args()
    count = 0
    flagged = 0
    for root in args.paths:
        if not root.exists():
            parser.error(f"artifact not found: {root}")
        entries = sorted(root.rglob("*")) if root.is_dir() else [root]
        group = hashlib.sha256()
        for path in entries:
            if path.is_symlink() or not path.is_file():
                continue
            count += 1
            with path.open("rb") as stream:
                digest = hashlib.file_digest(stream, "sha256").hexdigest()
            relative = path.relative_to(root).as_posix() if root.is_dir() else path.name
            if not root.is_dir():
                print(f"{digest}  {relative}")
            group.update(f"{relative}\0{digest}\n".encode())
            for filename, label in scan(path):
                flagged += 1
                print(f"Review: {relative}: {filename}: {label}", file=sys.stderr)
        if root.is_dir():
            print(f"{group.hexdigest()}  {root.name} (manifest)")
    print(f"Scanned {count} files; {flagged} candidates.")
    if not count:
        parser.error("no files to scan")
    return int(bool(flagged))

if __name__ == "__main__":
    sys.exit(main())
