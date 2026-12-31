#!/usr/bin/env bash
# Rebuild source kits and game assets. Only the optional review renders need Cycles.
set -euo pipefail
cd "$(dirname "$0")"
blender_bin="${BLENDER:-blender}"
generator() {
    "$blender_bin" -b --python-exit-code 1 -P "$@"
}
generator build.py
for group in uprights waders beasts shoal; do
    generator atlas.py -- "$group"
    if [[ ${1:-} == "--render" ]]; then
        generator sheets.py -- "$group" --save --width 2160 --samples 4
        generator sheets.py -- "$group" --save --width 2160 --samples 4 --all
        if [[ $group != shoal ]]; then
            generator sheets.py -- "$group" --save --width 2420 --samples 4 --faces
        fi
    fi
done
python3 bake.py
python3 weights.py
python3 parts.py
python3 styles.py
cd ..
python3 -m unittest test_kit kin.test_kin kin.test_atlas
