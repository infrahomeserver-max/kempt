#!/usr/bin/env bash
# Writes the Scoop manifest and the winget manifests for one release, using the real Windows zip in DIST_DIR.
#   packaging/windows/make-manifests.sh VERSION OWNER/REPO DIST_DIR OUT_DIR
# Scoop:  OUT_DIR/scoop/kempt.json       (put it in a bucket repo, then: scoop bucket add kempt https://github.com/OWNER/scoop-kempt ; scoop install kempt)
# winget: OUT_DIR/winget/manifests/...   (submit with: wingetcreate submit, or a pull request to microsoft/winget-pkgs)
set -euo pipefail
VER=${1:?VERSION}; REPO=${2:?OWNER/REPO}; DIST=${3:?DIST_DIR}; OUT=${4:?OUT_DIR}
python3 - "$VER" "$REPO" "$DIST" "$OUT" <<'PY'
import hashlib, json, os, sys, datetime
ver, repo, dist, out = sys.argv[1:5]
owner = repo.split('/')[0]
folder = f"kempt-{ver}-windows-x86_64"; zipn = folder + ".zip"
p = os.path.join(dist, zipn)
if not os.path.exists(p): sys.exit(f"missing {p}")
sha = hashlib.sha256(open(p, "rb").read()).hexdigest()
url = f"https://github.com/{repo}/releases/download/v{ver}/{zipn}"
desc = "Format, view, search, fix and compare huge JSON, XML and log files; offline browser GUI, terminal UI and command line."
os.makedirs(os.path.join(out, "scoop"), exist_ok=True)
scoop = {
  "version": ver, "description": desc, "homepage": f"https://github.com/{repo}", "license": "MIT",
  "architecture": {"64bit": {"url": url, "hash": sha, "extract_dir": folder}},
  "bin": "kempt.exe", "shortcuts": [["kempt.exe", "Kempt"]],
  "checkver": {"github": f"https://github.com/{repo}"},
  "autoupdate": {"architecture": {"64bit": {"url": f"https://github.com/{repo}/releases/download/v$version/kempt-$version-windows-x86_64.zip", "extract_dir": "kempt-$version-windows-x86_64"}}, "hash": {"url": f"https://github.com/{repo}/releases/download/v$version/SHA256SUMS", "regex": "$sha256\\s+kempt-$version-windows-x86_64.zip"}},
}
open(os.path.join(out, "scoop", "kempt.json"), "w").write(json.dumps(scoop, indent=2) + "\n")
ident = f"{owner}.Kempt"; d = os.path.join(out, "winget", "manifests", owner[0].lower(), owner, "Kempt", ver); os.makedirs(d, exist_ok=True)
head = lambda t: f"# yaml-language-server: $schema=https://aka.ms/winget-manifest.{t}.1.6.0.schema.json\n\nPackageIdentifier: {ident}\nPackageVersion: {ver}\n"
open(os.path.join(d, ident + ".yaml"), "w").write(head("version") + "DefaultLocale: en-US\nManifestType: version\nManifestVersion: 1.6.0\n")
open(os.path.join(d, ident + ".locale.en-US.yaml"), "w").write(head("defaultLocale") + f"""PackageLocale: en-US
Publisher: {owner}
PackageName: Kempt
PackageUrl: https://github.com/{repo}
License: MIT
LicenseUrl: https://github.com/{repo}/blob/main/LICENSE
ShortDescription: {desc}
Tags:
- json
- xml
- log
- viewer
- formatter
- diff
ManifestType: defaultLocale
ManifestVersion: 1.6.0
""")
open(os.path.join(d, ident + ".installer.yaml"), "w").write(head("installer") + f"""InstallerType: zip
NestedInstallerType: portable
NestedInstallerFiles:
- RelativeFilePath: {folder}\\kempt.exe
  PortableCommandAlias: kempt
Commands:
- kempt
ReleaseDate: {datetime.date.today().isoformat()}
Installers:
- Architecture: x64
  InstallerUrl: {url}
  InstallerSha256: {sha.upper()}
ManifestType: installer
ManifestVersion: 1.6.0
""")
print("scoop:", os.path.join(out, "scoop", "kempt.json")); print("winget:", d)
PY
