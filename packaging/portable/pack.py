"""Packs the portable zip: python packaging/portable/pack.py <folder with the built programs> <version>"""
import hashlib, pathlib, sys, zipfile

built, version = pathlib.Path(sys.argv[1]), sys.argv[2]
here = pathlib.Path(__file__).parent
repo = here.parent.parent
name = f"neomatrix-dock-{version}-windows-x64"
programs = ["rustyfiles.exe", "directlook.exe", "rustyfiles-shellguard.exe", "rustyfiles-elevated.exe", "rustyfiles_dialog.dll"]
out = repo / "target" / f"{name}.zip"
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    z.write(built / "rustyfiles-launcher.exe", f"{name}/neomatrix-dock.exe")
    for p in programs:
        z.write(built / p, f"{name}/current/{p}")
    z.write(here / "settings.toml", f"{name}/data/settings.toml")
    z.write(here / "READ-ME-FIRST.txt", f"{name}/READ-ME-FIRST.txt")
    z.writestr(f"{name}/.portable", "")
    for p in ["LICENSE", "THIRD-PARTY-NOTICES.md"]:
        z.write(repo / p, f"{name}/{p}")
print(out, out.stat().st_size, hashlib.sha256(out.read_bytes()).hexdigest())
