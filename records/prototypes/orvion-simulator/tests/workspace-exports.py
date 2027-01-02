"""Cross-check real browser exports against the isolated Simulator wallet."""

import csv
import json
import sys
import xml.etree.ElementTree as tree
import zipfile
from decimal import Decimal
from pathlib import Path
from urllib.request import urlopen

with urlopen(sys.argv[1] + "api/network/state", timeout=5) as response:
    net = json.load(response)["net"]
job = net["orders"][-1]
assert job["paid"] == 100 and job["reserved"] == 0
assert sum(n["earned"] for n in net["nodes"]) == sum(o["spent"] for o in net["orders"])
studio = [o for o in net["orders"] if o["customer"] == 1]
assert net["customers"][0]["available"] == net["plan"]["funds"] - sum(
    o["reserved"] + o["spent"] + sum(o["costs"].values()) for o in studio
)

with open("billing.csv", encoding="utf-8-sig", newline="") as stream:
    header, row = list(csv.reader(stream, delimiter=";"))
    assert len(header) == len(row) == 14
    assert row[:3] == ["B" + str(200 + job["id"]), job["title"], "100"]
    costs = job["costs"]
    assert [Decimal(x) * 1_000_000 for x in row[3:]] == [
        job["render"]["offer"]["estimate"], job["budget"], job["spent"],
        costs["checks"], costs["panels"], costs["fees"], 0,
        job["spent"] + sum(costs.values()), 0, job["returned"], 0,
    ]

with zipfile.ZipFile("render.zip") as archive, zipfile.ZipFile("range.zip") as part:
    assert not archive.testzip() and not part.testzip()
    names = [f"frame-{i:04}.svg" for i in range(1, 101)]
    assert names == archive.namelist()
    assert names[1:5] == part.namelist()
    assert all(archive.read(n) == part.read(n) for n in part.namelist())
    assert Path("frame.svg").read_bytes() == archive.read(names[0])
    assert len({archive.read(n) for n in names}) == len(names)
    for i, name in enumerate(names, 1):
        svg = tree.fromstring(archive.read(name))
        assert svg.attrib["width"] == "1920" and svg.attrib["height"] == "1080"
        assert f"{row[0]} / {i:04}" in "".join(svg.itertext())
print("WORKSPACE_EXPORT_OK 100 SVG 4 range 1 CSV")
