"""Writes latest.json, the file installed copies read to find updates.

Usage: update_file.py <tag> <folder with the .sig files> <output file>
Stops with an error if either platform is missing, so the file is never half complete.
"""
import datetime
import json
import pathlib
import sys

DOWNLOADS = "https://github.com/JSKable/tenant-toolkit/releases/download"
# The end of each installer's name, and the platforms the app may ask for.
INSTALLERS = {
    "_x64-setup.exe": ["windows-x86_64", "windows-x86_64-nsis"],
    "_amd64.AppImage": ["linux-x86_64", "linux-x86_64-appimage"],
    "_amd64.deb": ["linux-x86_64-deb"],
}

tag, folder, out = sys.argv[1], pathlib.Path(sys.argv[2]), sys.argv[3]
version = tag.removeprefix("v")
platforms = {}
for ending, names in INSTALLERS.items():
    installer = f"Tenant.Toolkit_{version}{ending}"
    signature = (folder / f"{installer}.sig").read_text().strip()
    if not signature:
        sys.exit(f"{installer}.sig is empty")
    for name in names:
        platforms[name] = {"signature": signature, "url": f"{DOWNLOADS}/{tag}/{installer}"}

now = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
data = {"version": version, "notes": f"Tenant Toolkit {tag}", "pub_date": now, "platforms": platforms}
pathlib.Path(out).write_text(json.dumps(data, indent=2))
