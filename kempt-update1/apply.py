#!/usr/bin/env python3
"""kempt-update1: (1) the one-line installer works on macOS and every Linux, (2) a new-version notice that asks once and sends nothing about you, (3) tests for both.
Works on release 0.2.16 with kempt-compare3 applied; otherwise it stops and changes nothing."""
import hashlib, os, shutil, subprocess, sys
BASE = {'src/service.rs': ['707f750c250d7cdef662e78042a803bf89b66bba5ac4e815e2033ed65b304ab0'], 'ui/index.html': ['4c4df440124a743d7ea51abc08263e50629e042093c158edd49b0661bfeefc6e', '1af6326c086175c57e42d09d0e5ca87a9ae38b1b039110e08fdeab7b838aa6c9'], 'packaging/install.sh': ['acf62422737c6987a2d32531481bd2a465aa1c3bb3639e33a858955d6440fbde'], 'README.md': ['62745b454a84d4960cc39df163a7be6be342a14bc0c605d5baeecfce30ff8196'], 'CHANGELOG.md': ['ff51f6018923aa74737edf81a34ba4eda19206dd2971f1004eb53f3d8bbdc394'], '.github/workflows/ci.yml': ['1064d07e10271bcd0f601be99347f64b5ce52401599c331894da5246d6ab2f04'], 'tests/test_update.py': []}
here = os.path.dirname(os.path.abspath(__file__))
repo = subprocess.check_output(['git', 'rev-parse', '--show-toplevel'], text=True).strip()
sha = lambda p: hashlib.sha256(open(p, 'rb').read()).hexdigest() if os.path.exists(p) else None
plan, bad = [], []
for rel in BASE:
    s = os.path.join(here, 'files', rel); d = os.path.join(repo, rel)
    if os.path.exists(d) and sha(d) not in BASE[rel] + [sha(s)]: bad.append(rel)
    plan.append((s, d, rel))
if bad:
    print('STOPPED. These files are not the versions this package was made for:')
    for b in bad: print('  ', b)
    print('Run git pull --ff-only, and apply kempt-compare3 first if you have not. Nothing was changed.'); sys.exit(1)
for s, d, rel in plan: shutil.copyfile(s, d); print('copied', rel)
