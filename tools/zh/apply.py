#!/usr/bin/env python3
"""Applies the Chinese UI translations in tools/zh/maps/*.tsv to src/*.rs.

Each TSV row is:  <english-literal-as-written-in-Rust-source><TAB><chinese-literal>
The literal content is matched between double quotes, so escapes such as \\t and \\n
are matched exactly as they appear in the source file.
"""
import glob
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SRC = os.path.join(ROOT, "src")
MAPS = os.path.join(ROOT, "tools", "zh", "maps")


def load(map_path):
    rows = []
    with open(map_path, encoding="utf-8-sig") as fh:
        for n, line in enumerate(fh, 1):
            line = line.rstrip("\n")
            if not line:
                continue
            parts = line.split("\t")
            if len(parts) < 2:
                raise SystemExit(f"{map_path}:{n}: no tab")
            old, new = parts[0], parts[1]
            lines = None
            if len(parts) > 2 and parts[2].strip():
                lines = {int(x) for x in parts[2].split(",") if x.strip()}
            rows.append((old, new, lines))
    return rows


def main():
    check = "--check" in sys.argv
    missing = []
    for map_path in sorted(glob.glob(os.path.join(MAPS, "*.tsv"))):
        base = os.path.basename(map_path)
        name = base[:-4]
        targets = sorted(glob.glob(os.path.join(SRC, name + ".*")))
        if not targets:
            missing.append(f"{base}: no source file {name}.*")
            continue
        for target in targets:
            text = open(target, encoding="utf-8").read()
            changed = 0
            for old, new, lines in load(map_path):
                needle = '"' + old + '"'
                repl = '"' + new + '"'
                if lines is None:
                    if needle not in text:
                        missing.append(f"{name}: not found: {old!r}")
                        continue
                    count = text.count(needle)
                    text = text.replace(needle, repl)
                    changed += count
                else:
                    arr = text.split("\n")
                    hit = 0
                    for ln in sorted(lines):
                        row = arr[ln - 1]
                        if needle not in row:
                            missing.append(f"{name}:{ln}: not found: {old!r}")
                            continue
                        hit += row.count(needle)
                        arr[ln - 1] = row.replace(needle, repl)
                    text = "\n".join(arr)
                    changed += hit
            if not check:
                open(target, "w", encoding="utf-8", newline="").write(text)
            print(f"{os.path.relpath(target, ROOT)}: {changed} replacements")
    if missing:
        print("\nUNMATCHED:")
        for m in missing:
            print("  " + m)
        sys.exit(1)


if __name__ == "__main__":
    main()
