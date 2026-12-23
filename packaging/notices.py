"""Collect third-party notices for the locked Cargo graph on a given target."""
import json
from pathlib import Path
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
metadata = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--format-version=1", "--locked", "--filter-platform", sys.argv[1]],
    cwd=root,
))
notices = {}
def include(file, name):
    text = file.read_text(encoding="utf-8", errors="replace").strip()
    notices.setdefault(text, set()).add(name)

include(root / "assets/fonts/OFL.txt", "Inter")
include(root / "assets/fonts/Phosphor-LICENSE.txt", "Phosphor Icons")
for package in sorted(metadata["packages"], key=lambda p: p["name"]):
    if not package["source"]:
        continue
    folder = Path(package["manifest_path"]).parent
    label = f'{package["name"]} {package["version"]} ({package["license"]})'
    files = [p for p in folder.iterdir()
             if p.is_file() and p.name.upper().startswith(("LICENSE", "COPYING", "NOTICE", "UNLICENSE"))]
    if package["license_file"]:
        files.append(folder / package["license_file"])
    if not files:
        label += ' ' + (package["repository"] or f'https://crates.io/crates/{package["name"]}')
        notices.setdefault("See upstream license terms.", set()).add(label)
    for path in sorted(files):
        include(path, label)
out = root / "target/ThirdParty.txt"
out.parent.mkdir(exist_ok=True)
out.write_text("\n\n".join("\n".join(sorted(names))+"\n\n"+text for text, names in notices.items()), encoding="utf-8")
