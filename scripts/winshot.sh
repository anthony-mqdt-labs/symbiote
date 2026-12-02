#!/bin/sh
# Screenshot the Symbiote window without focusing it or sending it input (docs/USER-TESTING.md).
# Finds the window on any Space. Usage: scripts/winshot.sh /path/out.png
set -eu
out="${1:?usage: winshot.sh <out.png>}"
id=$(swift - <<'EOF'
import CoreGraphics
let list = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as! [[String: Any]]
for w in list {
    let owner = (w[kCGWindowOwnerName as String] as? String ?? "").lowercased()
    if owner.contains("symbiote"), (w[kCGWindowLayer as String] as? Int) == 0, let id = w[kCGWindowNumber as String] as? Int { print(id); break }
}
EOF
)
[ -n "$id" ] || { echo "no Symbiote window found" >&2; exit 1; }
screencapture -x -o -l "$id" "$out"
echo "$out"
