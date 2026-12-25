"""Packages the frozen recognizer with a private Python runtime, to put beside the executable.

    python recognizer/package.py build <frozen folder> <new folder>
    python recognizer/package.py check <packaged folder>

The frozen folder is only read. Every file is compared with the checksums recorded at the freeze,
so a package holds the recognizer exactly as it was frozen, or isn't made. The package holds game
artwork: it is private and never committed.
"""
import hashlib
import importlib.util
import json
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
# Checksum of the freeze record of recognition candidate 7.
FREEZE = "13a80574e248e267a8dbe78d1aa5dfb24a24a1624d69590cd2dd6046a823ce5a"
OWN = Path("pipeline/out/recognizer")
# Parts of Python that the recognizer never needs.
UNUSED = {"site-packages", "__pycache__", "test", "idlelib", "tkinter", "turtledemo", "ensurepip", "venv", "lib2to3", "pydoc_data"}


def digest(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def frozen(root):
    """What the freeze recorded for the files a package needs: path below the root, checksum."""
    record = root / OWN / "freeze.json"
    if digest(record) != FREEZE:
        sys.exit(f"{record} is not the freeze this package is made for.")
    state = json.loads(record.read_text(encoding="utf-8"))
    own = {str(OWN / n): h for n, h in state["recognizer"].items() if n.startswith("candidate/")}
    return state["environment"], own | state["references"]


def differences(root):
    _, files = frozen(root)
    return [n for n, h in files.items() if not (root / n).is_file() or digest(root / n) != h]


def runtime(to):
    base = Path(sys.base_prefix)
    libraries = Path(importlib.util.find_spec("numpy").origin).parents[1]
    to.mkdir()
    for pattern in ("python.exe", "python3*.dll", "vcruntime*.dll", "LICENSE.txt"):
        for f in base.glob(pattern):
            shutil.copy2(f, to)
    skip = lambda _, names: [n for n in names if n in UNUSED or n.startswith("opencv_videoio_ffmpeg")]
    shutil.copytree(base / "DLLs", to / "DLLs", ignore=shutil.ignore_patterns("*tcl*", "tk*", "_tkinter*", "_test*", "*.ico", "*.pdb"))
    shutil.copytree(base / "Lib", to / "Lib", ignore=skip)
    for name in ("numpy", "numpy.libs", "cv2"):
        shutil.copytree(libraries / name, to / "Lib/site-packages" / name, ignore=shutil.ignore_patterns("__pycache__", "tests", "opencv_videoio_ffmpeg*"))
    for info in [*libraries.glob("numpy-*.dist-info"), *libraries.glob("opencv_python-*.dist-info")]:
        shutil.copytree(info, to / "Lib/site-packages" / info.name)
    # With this file Python looks nowhere else, whatever is installed on the computer.
    (to / f"python{sys.version_info.major}{sys.version_info.minor}._pth").write_text("Lib\nDLLs\nLib/site-packages\n")


def build(source, to):
    if to.exists():
        sys.exit(f"{to} exists already.")
    # The freeze also covers the Python, numpy and OpenCV that are about to be copied.
    done = subprocess.run([sys.executable, "-B", "tools/freeze.py", "check", "freeze.json"], cwd=source / OWN, capture_output=True, text=True)
    if done.returncode or "UNCHANGED" not in done.stdout:
        sys.exit(f"The frozen folder or this Python differs from the freeze. {done.stdout}{done.stderr}")
    environment, files = frozen(source)
    root = to / "root"
    for name in [*files, str(OWN / "freeze.json")]:
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source / name, root / name)
    runtime(to / "python")
    shutil.copyfile(HERE / "serve.py", to / "serve.py")
    if bad := differences(root):
        sys.exit(f"Copied wrongly: {bad[:5]}")
    size = sum(f.stat().st_size for f in to.rglob("*") if f.is_file())
    print(f"{to}: {len(files)} recognizer files as frozen, Python {environment['python']}, {size / 2**20:.0f} MB")


if __name__ == "__main__":
    match sys.argv[1:]:
        case ["build", source, to]:
            build(Path(source).resolve(), Path(to).resolve())
        case ["check", folder]:
            bad = differences(Path(folder).resolve() / "root")
            print("as frozen" if not bad else f"DIFFERENT: {bad[:10]}")
            sys.exit(bool(bad))
        case _:
            sys.exit(__doc__)
