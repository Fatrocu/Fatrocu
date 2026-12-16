"""Exercise synthetic local drafts in an isolated temporary profile, never user data."""

import csv
import json
import os
import subprocess
import sys
import tempfile
import time
import zipfile
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

cli = Path(sys.argv[1]).resolve()


def command(*args, fail=False):
    result = subprocess.run([cli, *args], capture_output=True, timeout=90)
    if fail:
        assert result.returncode, args
        return
    assert result.returncode == 0, (args, result.stderr.decode(errors="replace"))
    return json.loads(result.stdout)


def native():
    import ctypes
    from ctypes import wintypes

    user = ctypes.windll.user32
    enum = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    process = subprocess.Popen([cli.with_name("fatrocu.exe")])
    windows = []

    @enum
    def collect(hwnd, param):
        pid = wintypes.DWORD()
        user.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        if pid.value == process.pid and user.IsWindowVisible(hwnd):
            buf = ctypes.create_unicode_buffer(256)
            user.GetWindowTextW(hwnd, buf, 256)
            if "Fatrocu" in buf.value:
                windows.append(hwnd)
        return True

    try:
        for _ in range(80):
            assert process.poll() is None, "Native app exited before showing its window"
            user.EnumWindows(collect, 0)
            if windows:
                break
            time.sleep(0.25)
        assert windows, "Expected the native window"
        time.sleep(2)
        assert process.poll() is None
        user.PostMessageW(windows[0], 0x0010, 0, 0)
        assert process.wait(timeout=15) == 0
        print("Native window opened and closed")
    finally:
        if process.poll() is None:
            process.kill()
            process.wait()


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    os.environ.update(
        FATROCU_DATA_DIR=str(root / "private"), FATROCU_NO_UPDATE_CHECK="1"
    )
    inbox = root / "inbox"
    inbox.mkdir()
    font = ImageFont.truetype(
        os.environ.get("SMOKE_FONT", "C:/Windows/Fonts/arial.ttf"), 36
    )
    profile = command("profile", "add", "--name", "Demo", "--tax-id", "1234567890")[
        "id"
    ]
    for kind, label in [("receipt", "FİŞ"), ("z-report", "Z")]:
        source = inbox / (kind + ".png")
        im = Image.new("RGB", (780, 660), "white")
        draw = ImageDraw.Draw(im)
        lines = [
            "DEMO",
            "VKN 1234567890",
            "16.12.2026 SAAT 10:30",
            label + " NO 0123 KASA 02",
            "TOPKDV *20,00",
            "TOPLAM *120,00",
            "NET 120,00 TL",
            "TEST BELGESİ",
        ]
        for j, line in enumerate(lines):
            draw.text((60, 30 + j * 75), line, font=font, fill="black")
        im.save(source)
        assert command("inbox", "--profile", profile, inbox)
        args = ["process", source, "--profile", profile, "--kind", kind, "--ocr"]
        doc = command(*args)[0]["document"]
        assert doc["status"] == "review" and doc["ocr"]["second_pass"] == "rapidocr", (
            doc
        )
        assert doc["fields"]["gross_total"]["value"] == "120,00", doc
        assert doc["fields"]["gross_total"]["needs_review"]
        assert any(
            c["second_read"] and c["value"] == "120,00"
            for c in doc["ocr"]["candidates"]
        ), doc
        command(*args, fail=True)
        did = doc["id"]
        assert command("show", did)["document"] == doc
        command("approve", did, "--revision", "1", fail=True)
        command("export", "--id", did, "--output", root / "bad.xlsx", fail=True)
        assert not (root / "bad.xlsx").exists()
        # The synthetic operator supplies the known source values and itemized VAT row.
        fields = dict(
            document_number="0123",
            gross_total="120,00",
            date="2026-12-16",
            seller_name="Demo",
            seller_tax_id="1234567890",
            currency="TRY",
        )
        tax = root / "tax.json"
        tax.write_text(
            json.dumps(
                [
                    {
                        k: {"value": v}
                        for k, v in dict(
                            tax_type="KDV", rate="20", base="100", amount="20"
                        ).items()
                    }
                ]
            )
        )
        review = command(
            "review",
            did,
            "--revision",
            "1",
            "--taxes",
            tax,
            *[a for k, v in fields.items() for a in ("--set", k + "=" + v)],
        )
        assert review["revision"] == 2
        command("approve", did, "--revision", "1", fail=True)
        assert command("approve", did, "--revision", "2")["status"] == "approved"
        for ext in ("csv", "xlsx", "json"):
            dest = root / (kind + "." + ext)
            command("export", "--id", did, "--output", dest, "--format", ext)
            if ext == "xlsx":
                assert zipfile.is_zipfile(dest)
            elif ext == "json":
                record = json.loads(dest.read_bytes())[0]
                assert (
                    "ocr" not in record
                    and record["id"] == did
                    and record["kind"] == kind.replace("-", "_")
                )
            else:
                with dest.open(encoding="utf-8-sig", newline="") as file:
                    row = next(csv.DictReader(file))
                    assert (
                        row["document_number"] == "0123" and row["tax_amount"] == "20"
                    )
        print(
            kind,
            "OCR, duplicate guard, reload, review, stale edit guard, approval and three exports passed",
        )
    if os.name == "nt":
        native()
