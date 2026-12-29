"""Местный набор пакетов для сборки стенда без сети: python3 -I registry.py ПАПКА_ВЫХОДА АРХИВ.crate …

Строки индекса собирают из Cargo.toml внутри архива. Суммы архивов Cargo сверяет с Cargo.lock.
"""
import hashlib, json, pathlib, shutil, sys, tarfile, tomllib


def dependencies(manifest):
    tables = [(None, manifest)] + list(manifest.get("target", {}).items())
    for target, table in tables:
        for kind, key in (("normal", "dependencies"), ("build", "build-dependencies")):
            for name, value in table.get(key, {}).items():
                value = {"version": value} if isinstance(value, str) else value
                version = value["version"]
                yield {
                    "name": name, "req": "^" + version if version[0].isdigit() else version, "features": value.get("features", []),
                    "optional": value.get("optional", False), "default_features": value.get("default-features", True),
                    "target": target, "kind": kind, "package": value.get("package"),
                }


def place(name):
    return pathlib.Path(str(len(name)), name[0] if len(name) == 3 else "") / name if len(name) < 4 else pathlib.Path(name[:2], name[2:4], name)


out = pathlib.Path(sys.argv[1])
for archive in map(pathlib.Path, sys.argv[2:]):
    with tarfile.open(archive) as tar:
        manifest = tomllib.loads(tar.extractfile(archive.name.removesuffix(".crate") + "/Cargo.toml").read().decode())
    package = manifest["package"]
    line = {
        "name": package["name"], "vers": package["version"], "deps": list(dependencies(manifest)),
        "cksum": hashlib.sha256(archive.read_bytes()).hexdigest(), "features": {}, "features2": manifest.get("features", {}),
        "yanked": False, "links": package.get("links"), "v": 2,
    }
    file = out / "index" / place(package["name"])
    file.parent.mkdir(parents=True, exist_ok=True)
    with file.open("a") as index:
        index.write(json.dumps(line) + "\n")
    shutil.copy(archive, out / archive.name)
