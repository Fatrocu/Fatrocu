"""Assemble an unsigned, self-contained Windows x64 pilot on a fresh CI runner."""

import hashlib
import os
import shutil
import subprocess
import sys
import time
import urllib.request
from pathlib import Path
from zipfile import ZipFile

root = Path(__file__).resolve().parents[1]
temp = Path(os.environ["RUNNER_TEMP"])
out = temp / "pilot"
rapid = out / "rapid"
tess = out / "tesseract"
sources = []


def fetch(url, sha, target):
    for attempt in range(3):
        try:
            with urllib.request.urlopen(url, timeout=100) as response:
                data = response.read()
            if hashlib.sha256(data).hexdigest() != sha:
                raise ValueError(f"Checksum mismatch for {target.name}")
            target.write_bytes(data)
            sources.append(f"{target.name}  {sha}  {url}")
            return
        except OSError:
            if attempt == 2:
                raise
            time.sleep(3)


if sys.platform != "win32" or sys.version_info[:2] != (3, 12):
    raise RuntimeError("Use a clean Windows x64 runner with Python 3.12")
pin = (root / "core-revision.txt").read_text().strip()
if (
    subprocess.check_output(
        ["git", "-C", str(root.parent / "fatrocu-cli"), "rev-parse", "HEAD"], text=True
    ).strip()
    != pin
):
    raise RuntimeError("Core checkout differs from the desktop pin")
out.mkdir()
rapid.mkdir()
tess.mkdir()
fetch(
    "https://github.com/tesseract-ocr/tesseract/releases/download/5.5.3/tesseract-ocr-w64-setup-5.5.3.20260724.exe",
    "bee9e3434bd94fd65387d9be28cd467a41f61b1275383b55b0f59a1331270ae4",
    temp / "tesseract-setup.exe",
)
subprocess.run(
    ["7z", "x", "-y", f"-o{temp / 'engine'}", str(temp / "tesseract-setup.exe")],
    check=True,
)
exe = next((temp / "engine").rglob("tesseract.exe"))
for p in exe.parent.iterdir():
    if p.is_file() and (
        p.name.lower() == "tesseract.exe"
        or p.suffix.lower() in (".dll", ".txt")
        or p.name.upper().startswith(("COPYING", "LICENSE"))
    ):
        shutil.copy(p, tess)
(tess / "tessdata").mkdir()
fetch(
    "https://raw.githubusercontent.com/tesseract-ocr/tessdata/main/tur.traineddata",
    "489b9504e80d7184ed1ac9a1976647884ee71149da231ff3c2c1dc15370f2f3d",
    tess / "tessdata/tur.traineddata",
)
fetch(
    "https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.10.0/onnx/PP-OCRv4/rec/latin_PP-OCRv3_rec_mobile.onnx",
    "e9d7a33667e8aaa702862975186adf2012e3f390cc0f9422865957125f8071cf",
    rapid / "latin.onnx",
)
fetch(
    "https://www.python.org/ftp/python/3.12.10/python-3.12.10-embed-amd64.zip",
    "4acbed6dd1c744b0376e3b1cf57ce906f9dc9e95e68824584c8099a63025a3c3",
    temp / "python.zip",
)
python = rapid / "python"
with ZipFile(temp / "python.zip") as z:
    z.extractall(python)
(python / "python312._pth").write_text(
    "python312.zip\n.\nLib/site-packages\n", encoding="ascii"
)
subprocess.run(
    [
        sys.executable,
        "-m",
        "pip",
        "install",
        "--only-binary=:all:",
        "--no-compile",
        "--target",
        str(python / "Lib/site-packages"),
        "rapidocr-onnxruntime==1.4.4",
        "onnxruntime==1.23.2",
        "opencv-python==4.12.0.88",
        "numpy==2.2.6",
    ],
    check=True,
)
shutil.copy(root / "LICENSE", out / "LICENSE.txt")
shutil.copy(root / "scripts/START.txt", out)
(out / "SOURCES.txt").write_text(
    "Unsigned desktop package\nDesktop "
    + os.environ["GITHUB_SHA"]
    + "\nCore "
    + pin
    + "\n"
    + "\n".join(sources)
    + "\n",
    encoding="utf8",
)
(out / "Fatrocu.cmd").write_text(
    r"""@echo off
setlocal
set "PATH=%~dp0tesseract;%PATH%"
set "TESSDATA_PREFIX=%~dp0tesseract\tessdata"
set "FATROCU_RAPID_DIR=%~dp0rapid"
set "FATROCU_NO_UPDATE_CHECK=1"
start "" "%~dp0fatrocu.exe"
""",
    encoding="ascii",
)

subprocess.run([tess / "tesseract.exe", "--version"], check=True)
subprocess.run(
    [
        python / "python.exe",
        "-I",
        "-c",
        "from rapidocr_onnxruntime import RapidOCR; import sys; RapidOCR(rec_model_path=sys.argv[1], intra_op_num_threads=1, inter_op_num_threads=1)",
        rapid / "latin.onnx",
    ],
    check=True,
)
