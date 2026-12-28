"""Print the licence texts of everything built into the app: the crates, and the fonts in them.

Usage, from the repository's root: python3 packaging/licenses.py > licenses.txt

The list covers all systems, so it also names crates that a given download leaves out.
"""

import json
import re
import subprocess
from pathlib import Path

LICENSE_FILE = re.compile(r"(licen[cs]e|copying|notice|unlicense)", re.IGNORECASE)


def license_files(folder: Path) -> list[Path]:
    """The licence files in a crate, and every text next to a font."""
    files = {f for f in folder.rglob("*") if f.is_file() and LICENSE_FILE.match(f.name)}
    for font in folder.rglob("*.ttf"):
        files.update(font.parent.glob("*.txt"))
    # Source code can be called license.rs
    return sorted(f for f in files if f.suffix not in {".rs", ".py", ".json", ".toml"})


metadata = json.loads(
    subprocess.run(
        ["cargo", "metadata", "--locked", "--format-version", "1"],
        check=True,
        stdout=subprocess.PIPE,
    ).stdout
)

users: dict[str, list[str]] = {}  # licence text -> what it covers
print("Rusty AutoClicker contains these packages, under these licences:\n")
for package in sorted(metadata["packages"], key=lambda p: (p["name"], p["version"])):
    name = f"{package['name']} {package['version']}"
    print(f"{name}: {package['license'] or 'see the text below'} {package['repository'] or ''}".rstrip())
    folder = Path(package["manifest_path"]).parent
    is_app = package["source"] is None
    for file in license_files(folder / "assets" if is_app else folder):
        text = file.read_text(encoding="utf-8", errors="replace").strip()
        users.setdefault(text, []).append(f"{name} ({file.name})")
    if is_app:
        text = (folder / "LICENSE").read_text(encoding="utf-8").strip()
        users.setdefault(text, []).append(f"{name} (LICENSE)")

for text, names in users.items():
    print("\n" + "=" * 80 + "\n" + ", ".join(names) + "\n" + "=" * 80 + "\n\n" + text)
