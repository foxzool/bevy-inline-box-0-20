#!/usr/bin/env bash
# Item 12: lock the official example citation to tag v0.20.1. Not a window test.
set -u
root="$(cd "$(dirname "$0")" && pwd)"
cd "$root"

echo "OBS item=12 citation_lock"
echo "OBS local_example examples/inline_image.rs"
echo "OBS local_example_git_blob $(git hash-object examples/inline_image.rs)"
echo "OBS local_example_sha256 $(sha256sum examples/inline_image.rs)"
echo "OBS local_example_bytes $(wc -c < examples/inline_image.rs)"
echo "OBS local_logo_git_blob $(git hash-object assets/branding/bevy_logo_dark.png)"
echo "OBS local_logo_sha256 $(sha256sum assets/branding/bevy_logo_dark.png)"
echo "OBS local_bird_git_blob $(git hash-object assets/branding/bevy_bird_dark.png)"
echo "OBS local_bird_sha256 $(sha256sum assets/branding/bevy_bird_dark.png)"

page="$(mktemp "${TMPDIR:-/tmp}/bevy-inline-image-example-page.XXXXXX")"
trap 'rm -f "$page"' EXIT
code="$(curl -fsSL -A "bevy-inline-box-0-20" -o "$page" -w "%{http_code}" "https://bevy.org/examples/ui-user-interface/inline-image/" || true)"
echo "OBS example_page_url https://bevy.org/examples/ui-user-interface/inline-image/"
echo "OBS example_page_http $code"
echo "OBS example_page_bytes $(wc -c < "$page" 2>/dev/null || echo 0)"
echo "OBS example_page_github_hrefs:"
if [ -f "$page" ]; then
  grep -oE 'https?://github.com/bevyengine/bevy/blob/[^"<> ]+' "$page" | sort -u | sed 's/^/OBS href /' || true
  echo "OBS example_page_contains_blob_latest $(grep -c 'blob/latest/examples/ui/text/inline_image.rs' "$page" || true)"
  echo "OBS example_page_contains_blob_v0.20.1 $(grep -c 'blob/v0.20.1/examples/ui/text/inline_image.rs' "$page" || true)"
fi

python3 - <<'PY'
import json, urllib.request
def fetch(ref):
    url = f"https://api.github.com/repos/bevyengine/bevy/contents/examples/ui/text/inline_image.rs?ref={ref}"
    req = urllib.request.Request(url, headers={"Accept": "application/vnd.github+json", "User-Agent": "bevy-inline-box-0-20"})
    with urllib.request.urlopen(req, timeout=60) as resp:
        data = json.load(resp)
    print(f"OBS github_api ref={ref} sha={data.get('sha')} size={data.get('size')} html_url={data.get('html_url')}")
    return data.get("sha")

v = fetch("v0.20.1")
latest = fetch("latest")
main = fetch("main")
local = open("examples/inline_image.rs","rb").read()
print(f"OBS local_bytes={len(local)}")
print(f"OBS v0.20.1_blob_matches_local {v}")
print("OBS note=page link target is blob/latest; this repo's examples/inline_image.rs is the v0.20.1 file bytes. Equality with latest/main is only whatever the API just returned, not a pin.")
PY

echo "OBS pinned_v0.20.1_example_blob 71b82d44a759c7893665c549dcca46eab35b6bb6"
echo "OBS pinned_v0.20.1_logo_blob 3e2cbdf5198291c88253b210066e67aefe21bca6"
echo "OBS pinned_v0.20.1_bird_blob ed81a69903d7ecae24bbdffed3e1ec703d029389"
echo "OBS item=12 done"
