"""Run one group of the CI browser tests: python3 tests/run_shard.py GROUP TOTAL (GROUP counts from 1).
The list is tests/ci_browser_tests.txt. Every test in the group runs even if an earlier one fails; a failed test is run once more, and
if it then passes it is reported as FLAKY (loudly, but the group passes) so one unlucky timing does not turn a release red."""
import os, subprocess, sys, time
HERE = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.dirname(HERE)
def tests():
    return [l.strip() for l in open(os.path.join(HERE, "ci_browser_tests.txt")) if l.strip() and not l.startswith("#")]
def group(n, total):
    return [t for i, t in enumerate(tests()) if i % total == n - 1]
def run(t):
    t0 = time.time(); r = subprocess.run([sys.executable, t], cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=900)
    return r.returncode == 0, r.stdout, time.time() - t0
if __name__ == "__main__":
    n, total = int(sys.argv[1]), int(sys.argv[2]); mine = group(n, total)
    print(f"group {n}/{total}: {len(mine)} tests", flush=True); failed, flaky = [], []
    for t in mine:
        try: ok, out, dt = run(t)
        except subprocess.TimeoutExpired: ok, out, dt = False, "timed out after 900 s", 900
        if ok: print(f"ok      {t}  ({dt:.0f}s)", flush=True); continue
        print(f"::group::FAILED {t} (first run)\n{out}\n::endgroup::", flush=True)
        try: ok2, out2, dt2 = run(t)
        except subprocess.TimeoutExpired: ok2, out2, dt2 = False, "timed out after 900 s", 900
        if ok2: print(f"FLAKY   {t}  failed once, passed on the second run", flush=True); flaky.append(t)
        else: print(f"::group::FAILED {t} (second run)\n{out2}\n::endgroup::\nFAILED  {t}", flush=True); failed.append(t)
    if flaky: print("\nFLAKY (look at these, they failed once):\n  " + "\n  ".join(flaky))
    if failed: print("\nFAILED:\n  " + "\n  ".join(failed)); sys.exit(1)
    print("\nall passed in this group")
