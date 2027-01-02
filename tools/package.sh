#!/usr/bin/env bash
# Builds the DLL and zips it with its settings and me3 profile into target/. Hands its arguments on to cargo:
# --no-default-features leaves out the recorder.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo dll "$@"
python3 - <<'PY'
import re
import zipfile

name = "ac6-garageskips"
version = re.search(r'^version = "(.+)"', open("Cargo.toml").read(), re.M)[1]
path = f"target/{name}-{version}.zip"
with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
    z.write("target/x86_64-pc-windows-gnu/release/ac6_garageskips.dll", f"{name}/ac6_garageskips.dll")
    for file in (f"{name}.ini", f"{name}.me3"):
        z.write(f"dist/{file}", f"{name}/{file}")
print("wrote", path)
PY
