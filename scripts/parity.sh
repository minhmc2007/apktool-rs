#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -lt 1 ]; then
  echo "usage: $0 <sample.apk> [output-base]" >&2
  exit 2
fi

APK="$1"
BASE="${2:-${TMPDIR:-/tmp}/apktool-rs-parity}"
REF="${PARITY_REF:-$BASE/ref}"
RS="${PARITY_RS:-$BASE/rs}"
REF_TOOL="${APKTOOL_REF:-apktool}"
RS_TOOL="${APKTOOL_RS:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/target/debug/apktool}"

if [ ! -f "$APK" ]; then
  echo "sample apk not found: $APK" >&2
  exit 2
fi

FW="${APKTOOL_FW_DIR:-}"
if [ -z "$FW" ]; then
  FW="$BASE/fw"
  mkdir -p "$FW"
  if [ -f /usr/share/android-framework-res/framework-res.apk ]; then
    ln -sf /usr/share/android-framework-res/framework-res.apk "$FW/1.apk"
  fi
fi

rm -rf "$REF" "$RS"
ref_rc=0
"$REF_TOOL" d -f -p "$FW" -o "$REF" "$APK" >/dev/null 2>&1 || ref_rc=$?
rs_rc=0
"$RS_TOOL" d -f -p "$FW" -o "$RS" "$APK" >/dev/null 2>&1 || rs_rc=$?
if [ "$ref_rc" -ne 0 ] || [ "$rs_rc" -ne 0 ]; then
  echo "decode failed: ref rc=$ref_rc rs rc=$rs_rc" >&2
  exit 1
fi

python3 - "$REF" "$RS" <<'PY'
import os
import sys

ref, rs = sys.argv[1], sys.argv[2]


def tree(root):
    out = {}
    for dp, dn, fn in os.walk(root):
        for d in dn:
            out[os.path.relpath(os.path.join(dp, d), root)] = "dir"
        for f in fn:
            out[os.path.relpath(os.path.join(dp, f), root)] = "file"
    return out


def content(root, rel, kind):
    if kind != "file":
        return b""
    with open(os.path.join(root, rel), "rb") as f:
        data = f.read()
    if rel == "apktool.yml":
        lines = data.splitlines(keepends=True)
        data = b"".join(l for l in lines if not l.startswith(b"version:"))
    return data


def report(label, paths):
    if not paths:
        return
    print(f"{label} ({len(paths)}):")
    for p in paths:
        print("  " + p)


a, b = tree(ref), tree(rs)
shared = set(a) & set(b)
missing = sorted(set(a) - set(b))
extra = sorted(set(b) - set(a))
kind_mismatch = sorted(p for p in shared if a[p] != b[p])
content_diff = sorted(
    p
    for p in shared
    if a[p] == b[p] == "file" and content(ref, p, "file") != content(rs, p, "file")
)

report("MISSING", missing)
report("EXTRA", extra)
report("KIND MISMATCH", kind_mismatch)
report("CONTENT MISMATCH", content_diff)
if any((missing, extra, kind_mismatch, content_diff)):
    sys.exit(1)
print(f"PARITY OK: {sum(1 for v in a.values() if v == 'file')} files identical")
PY
