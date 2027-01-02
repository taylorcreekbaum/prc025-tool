"""Holds the generated case files against their generators.

Runs the three generators on a copy of what they read and write, compares
every case file of the copy byte for byte with the checkout, and runs both
self-tests. A case file that a generator would write otherwise, a case
file that is missing or new, or a failing self-test ends the run with
exit code 1 and the names.

    python3 -I -B tools/fixtures/check.py <checkout>

The checkout itself is not written to.
"""
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
CASES = os.path.join("crates", "engine", "tests", "fixtures", "cases")
# What the generators and the self-tests read from a checkout.
READ = ["docs/architecture.md", "spec", CASES]


def run(script, *arguments):
    """One script of this directory, isolated as the README says."""
    command = [sys.executable, "-I", "-B", os.path.join(HERE, script), *arguments]
    done = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    if done.returncode != 0:
        print(done.stdout)
        print(f"FAILED: {script}")
        sys.exit(1)


def main():
    if len(sys.argv) != 2:
        print(__doc__)
        sys.exit(2)
    checkout = os.path.abspath(sys.argv[1])
    with tempfile.TemporaryDirectory() as copy:
        for part in READ:
            source, target = os.path.join(checkout, part), os.path.join(copy, part)
            os.makedirs(os.path.dirname(target), exist_ok=True)
            if os.path.isdir(source):
                shutil.copytree(source, target)
            else:
                shutil.copyfile(source, target)
        for generator in ("scope/gen.py", "mechanism/gen.py", "variants/gen.py"):
            run(generator, copy)
        kept, written = os.path.join(checkout, CASES), os.path.join(copy, CASES)
        names = sorted(set(os.listdir(kept)) | set(os.listdir(written)))
        different = []
        for name in names:
            sides = []
            for directory in (kept, written):
                path = os.path.join(directory, name)
                sides.append(open(path, "rb").read() if os.path.exists(path) else None)
            if sides[0] != sides[1]:
                different.append(name)
        if different:
            print("The generators do not write these case files as the checkout holds them:")
            for name in different:
                print("  " + name)
            print("Change the plant or the calculation in tools/fixtures and run the generators;"
                  " a generated file is not changed by hand.")
            sys.exit(1)
        # The self-tests: the scope one reads the case files it is given,
        # the mechanism one those of the checkout that holds this script.
        run("scope/selftest.py", copy)
        run("mechanism/selftest.py")
    print(f"{len(names)} case files are as the generators write them; both self-tests passed")


if __name__ == "__main__":
    main()
