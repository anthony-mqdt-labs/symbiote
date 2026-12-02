#!/bin/sh
# Screenshot the Symbiote window without focusing it or sending it input (docs/USER-TESTING.md).
# Finds the window on any Space. Usage: scripts/winshot.sh /path/out.png [pid]
# The app owns small auxiliary windows too, so pick the largest layer-0 window (of `pid` if given).
set -eu
out="${1:?usage: winshot.sh <out.png> [pid]}"
id=$(WINSHOT_PID="${2:-}" swift - <<'EOF2'
import CoreGraphics
import Foundation
let want = Int(ProcessInfo.processInfo.environment["WINSHOT_PID"] ?? "")
let list = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as! [[String: Any]]
var best: (Int, Double)? = nil
for w in list {
    let owner = (w[kCGWindowOwnerName as String] as? String ?? "").lowercased()
    let pid = w[kCGWindowOwnerPID as String] as? Int ?? -1
    guard owner.contains("symbiote"), want == nil || pid == want!, (w[kCGWindowLayer as String] as? Int) == 0,
          let id = w[kCGWindowNumber as String] as? Int, let b = w[kCGWindowBounds as String] as? [String: Double] else { continue }
    let area = (b["Width"] ?? 0) * (b["Height"] ?? 0)
    FileHandle.standardError.write("winshot candidate id=\(id) pid=\(pid) \(Int(b["Width"] ?? 0))x\(Int(b["Height"] ?? 0))\n".data(using: .utf8)!)
    if best == nil || area > best!.1 { best = (id, area) }
}
if let b = best { print(b.0) }
EOF2
)
[ -n "$id" ] || { echo "no Symbiote window found" >&2; exit 1; }
screencapture -x -o -l "$id" "$out"
echo "$out"
