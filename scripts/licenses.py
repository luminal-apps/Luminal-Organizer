#!/usr/bin/env python3
"""Collects the licence texts of everything inside the APK into app/assets/LICENSES.txt, which the Info tab shows.

    scripts/licenses.py            write the file
    scripts/licenses.py --check    only tell whether it is up to date

Run it after a change to the dependencies, icons or fonts. Needs cargo with the libraries downloaded.
"""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "app/assets/LICENSES.txt"
TARGETS = ["aarch64-linux-android", "armv7-linux-androideabi", "x86_64-linux-android"]
ASSETS = [
    ("Inter (font)", "app/assets/fonts/OFL-Inter.txt"),
    ("JetBrains Mono (font)", "app/assets/fonts/OFL-JetBrainsMono.txt"),
    ("Tabler Icons", "app/assets/icons/LICENSE-tabler.txt"),
    ("PhotoCraft, craft-libs", "app/assets/icons/LICENSE-craft-libs.txt"),
]
LICENCE_FILE = re.compile(r"(licen[sc]e|copying|notice|copyright|unlicense)", re.I)


def cargo(*args):
    return subprocess.run(["cargo", *args], cwd=ROOT, check=True, capture_output=True, text=True).stdout


def libraries():
    """The libraries linked into the app. Macros only run while it is built."""
    names = set()
    for target in TARGETS:
        tree = cargo("tree", "--locked", "-p", "organizer-app", "--target", target, "-e", "normal,no-proc-macro",
                     "--prefix", "none", "-f", "{p}")
        names |= {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    packages = json.loads(cargo("metadata", "--locked", "--format-version", "1"))["packages"]
    found = [p for p in packages if (p["name"], "v" + p["version"]) in names and p["source"]]
    return sorted(found, key=lambda p: (p["name"], p["version"]))


def is_mit(text):
    return "Permission is hereby granted, free of charge" in text


def is_apache(text):
    return "Apache License" in text and "TERMS AND CONDITIONS FOR USE" in text


def texts_of(package):
    """The texts to show for a library, or None for the plain Apache licence, which is shown once for all."""
    folder = Path(package["manifest_path"]).parent
    files = sorted(f for f in folder.iterdir() if f.is_file() and LICENCE_FILE.search(f.name) and f.suffix != ".rs")
    texts = [f.read_text(errors="replace") for f in files]
    licence = package["license"] or ""
    notices = [t for f, t in zip(files, texts) if "notice" in f.name.lower()]
    if " AND " not in licence:
        # Where there is a choice, MIT: its text is short and names the authors.
        mit = [t for t in texts if is_mit(t) and not is_apache(t)]
        if "MIT" in licence and mit:
            return mit[:1]
        if "Apache-2.0" in licence:
            return [None, *notices]
    if not texts:
        sys.exit(f"no licence text in {package['name']} ({licence})")
    return [None if is_apache(t) and not is_mit(t) else t for t in texts]


def unwrapped(text):
    """Joins the lines of a paragraph, which were broken for a wide page."""
    lines = [re.sub(r"\s+", " ", line).strip() for line in text.replace("\f", "\n").splitlines()]
    out = []
    joins = False
    for line in lines:
        if not line or re.fullmatch(r"[-=*_ ]{5,}", line):
            joins = False
            if out and out[-1]:
                out.append("")
            continue
        if joins:
            out[-1] += " " + line
        else:
            out.append(line)
        joins = len(line) >= 55
    return "\n".join(out).strip()


def build():
    packages = libraries()
    apache = None
    parts = {}
    for name, path in ASSETS:
        parts.setdefault(unwrapped((ROOT / path).read_text()), []).append(name)
    of_apache = ["Rust standard library"]
    for p in packages:
        name = f"{p['name']} {p['version']}"
        for text in texts_of(p):
            if text is None:
                of_apache.append(name)
            else:
                parts.setdefault(unwrapped(text), []).append(name)
        for f in Path(p["manifest_path"]).parent.glob("LICENSE*"):
            text = f.read_text(errors="replace") if f.is_file() else ""
            if apache is None and is_apache(text) and "END OF TERMS AND CONDITIONS" in text and not is_mit(text):
                apache = unwrapped(text)
    if apache is None:
        sys.exit("no library has the Apache licence's text")
    parts[apache] = sorted(set(of_apache), key=str.lower)
    own = unwrapped((ROOT / "LICENSE").read_text())
    blocks = [f"# Luminal Organizer\n\n{own}"]
    blocks += [f"# {', '.join(names)}\n\n{text}" for text, names in parts.items()]
    return "\n\n".join(blocks) + "\n", len(packages)


text, count = build()
if "--check" in sys.argv[1:]:
    if not OUT.exists() or OUT.read_text() != text:
        sys.exit(f"{OUT.relative_to(ROOT)} is out of date: run scripts/licenses.py")
    print("up to date")
else:
    OUT.write_text(text)
    print(f"{OUT.relative_to(ROOT)}: {count} libraries, {len(text) // 1024} KiB")
