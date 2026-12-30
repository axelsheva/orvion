"""Package the standalone demo and its review material without local build files."""

from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo


root = Path(__file__).resolve().parents[1]
review = root / "review"
dist = root / "dist"
files = {
    "orvion-demo.html": dist / "orvion-demo.html",
    "assets.md": root / "assets.md",
    "design-qa.md": root / "design-qa.md",
}
for name in ("README.txt", "orvion-review.html", "orvion-ui-references.html", "orvion-web-ui.pdf"):
    files[name] = review / name
for image in ("akash.png", "argo.png", "carbon.png", "deadline.png", "frames.png",
              "logs.png", "railway.png", "vast.jpeg"):
    files["refs/" + image] = review / "refs" / image
for scene in ("audio", "bridge", "comet", "dunes", "loft", "orbit", "train", "villa", "wave"):
    name = f"src/scenes/{scene}.webp"
    files[name] = root / name

target = dist / "orvion-web-prototype.zip"
with ZipFile(target, "w") as archive:
    for name, source in sorted(files.items()):
        # ZipInfo uses a fixed timestamp so the archive ignores checkout dates.
        entry = ZipInfo("Orvion/" + name)
        entry.external_attr = 0o100644 << 16
        archive.writestr(entry, source.read_bytes(), compress_type=ZIP_DEFLATED)

with ZipFile(target) as archive:
    broken = archive.testzip()
    if broken is not None:
        raise ValueError(f"Invalid archive member: {broken}")
    print(f"Created dist/{target.name} · {len(archive.namelist())} files")
