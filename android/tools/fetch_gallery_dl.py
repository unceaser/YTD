#!/usr/bin/env python3
"""Builds app/src/main/assets/gallery-dl.zip: gallery-dl and the pure-Python modules it needs.

The app unpacks this archive on the phone and runs it with the Python that comes with
youtubedl-android, to download photos and GIFs (yt-dlp only handles video).
Run from the android project folder to update gallery-dl:
    python tools/fetch_gallery_dl.py
"""
import os, shutil, subprocess, sys, tempfile, zipfile

def main():
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    out = os.path.join(root, "app", "src", "main", "assets", "gallery-dl.zip")
    with tempfile.TemporaryDirectory() as tmp:
        # "--platform any" makes pip take only the wheels without compiled code.
        subprocess.check_call([sys.executable, "-m", "pip", "install", "--quiet", "--target", tmp, "--no-compile",
                               "--only-binary=:all:", "--platform", "any", "--python-version", "3.11",
                               "--implementation", "py", "gallery-dl", "requests"])
        for extra in ("bin", "share"):
            shutil.rmtree(os.path.join(tmp, extra), ignore_errors=True)
        version = next(d for d in os.listdir(tmp) if d.startswith("gallery_dl-")).removesuffix(".dist-info").split("-")[1]
        os.makedirs(os.path.dirname(out), exist_ok=True)
        with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
            for folder, _, files in sorted(os.walk(tmp)):
                if folder.endswith(".dist-info") or "__pycache__" in folder:
                    continue
                for name in sorted(files):
                    path = os.path.join(folder, name)
                    z.write(path, os.path.relpath(path, tmp).replace(os.sep, "/"))
            # The app unpacks again whenever this text changes.
            z.writestr("VERSION", version)
    print(f"gallery-dl {version}: {out} ({os.path.getsize(out) / 1e6:.1f} MB)")

if __name__ == "__main__":
    main()
