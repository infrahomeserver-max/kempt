"""Scoop and winget manifests are generated from a real zip and are well formed."""
import os, sys, json, zipfile, hashlib, tempfile, subprocess
PASS = FAIL = 0
def check(n, c, d=""):
    global PASS, FAIL
    if c: PASS += 1; print("  PASS ", n)
    else: FAIL += 1; print("  FAIL ", n, str(d)[:300])
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
d = tempfile.mkdtemp(); dist = os.path.join(d, "dist"); out = os.path.join(d, "out"); os.makedirs(dist)
z = os.path.join(dist, "kempt-9.8.7-windows-x86_64.zip")
with zipfile.ZipFile(z, "w") as f: f.writestr("kempt-9.8.7-windows-x86_64/kempt.exe", b"MZ fake")
sha = hashlib.sha256(open(z, "rb").read()).hexdigest()
r = subprocess.run(["bash", os.path.join(root, "packaging/windows/make-manifests.sh"), "9.8.7", "someone/kempt", dist, out], capture_output=True, text=True)
check("script runs", r.returncode == 0, r.stderr)
s = json.load(open(os.path.join(out, "scoop/kempt.json")))
check("scoop: version, hash, url", s["version"] == "9.8.7" and s["architecture"]["64bit"]["hash"] == sha and s["architecture"]["64bit"]["url"] == "https://github.com/someone/kempt/releases/download/v9.8.7/kempt-9.8.7-windows-x86_64.zip", s)
check("scoop: runs kempt.exe from the folder inside the zip", s["bin"] == "kempt.exe" and s["architecture"]["64bit"]["extract_dir"] == "kempt-9.8.7-windows-x86_64")
w = os.path.join(out, "winget/manifests/s/someone/Kempt/9.8.7"); files = sorted(os.listdir(w))
check("winget: three manifests", files == ["someone.Kempt.installer.yaml", "someone.Kempt.locale.en-US.yaml", "someone.Kempt.yaml"], files)
inst = open(os.path.join(w, "someone.Kempt.installer.yaml")).read()
check("winget: hash is upper-case sha256 of the zip", f"InstallerSha256: {sha.upper()}" in inst)
check("winget: portable inside zip, right exe path", "NestedInstallerType: portable" in inst and "RelativeFilePath: kempt-9.8.7-windows-x86_64\\kempt.exe" in inst)
try:
    import yaml
    for f in files: yaml.safe_load(open(os.path.join(w, f)))
    check("winget: valid YAML", True)
except ImportError: check("winget: valid YAML (pyyaml missing, skipped)", True)
r = subprocess.run(["bash", os.path.join(root, "packaging/windows/make-manifests.sh"), "1.0.0", "a/b", dist, out], capture_output=True, text=True)
check("missing zip is a clear error", r.returncode != 0 and "missing" in r.stderr, r.stderr)
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
