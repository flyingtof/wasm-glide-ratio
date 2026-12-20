#!/bin/sh
# Builds the npm package (ES module, "web" target) and packs it into
# dist/glide-ratio-<version>.tgz, installable without the npm registry:
#   npm install https://github.com/flyingtof/wasm-glide-ratio/releases/download/v<version>/glide-ratio-<version>.tgz
# Then installs the archive in a scratch project and runs it, as a smoke test.
set -e
cd "$(dirname "$0")"

./build.sh
npm pkg set name=glide-ratio --prefix ./dist/web
cp CHANGELOG.md dist/web/
npm pkg set "files[]=CHANGELOG.md" --prefix ./dist/web
version=$(npm pkg get version --prefix ./dist/web | tr -d '"')
rm -f dist/glide-ratio-*.tgz
npm pack --silent --pack-destination dist ./dist/web >/dev/null
tgz="$PWD/dist/glide-ratio-$version.tgz"
[ -f "$tgz" ] || { echo "error: $tgz not created" >&2; exit 1; }

scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
(
  cd "$scratch"
  npm init -y >/dev/null
  npm install --silent "$tgz"
  cat > smoke.mjs <<'JS'
import { readFileSync } from "node:fs";
import { initSync, GlideRatioComputer, computeTrack } from "glide-ratio";
const wasm = new URL("glide_ratio_bg.wasm", import.meta.resolve("glide-ratio"));
initSync({ module: readFileSync(wasm) });
const c = new GlideRatioComputer();
let r;
for (let i = 0; i < 40; i++) r = c.computeFromFix(46 + i * 0.001, 6, 2000 - i * 10, i + 1);
if (!(r.gr > 9 && r.gr < 13)) throw new Error(`unexpected glide ratio ${r.gr}`);
const n = 40;
const t = computeTrack(
  Float64Array.from({ length: n }, (_, i) => 46 + i * 0.001),
  new Float64Array(n).fill(6),
  Float64Array.from({ length: n }, (_, i) => 2000 - i * 10),
  Float64Array.from({ length: n }, (_, i) => i + 1),
  "paraglider",
);
if (!(t.gr[n - 1] > 9 && t.gr[n - 1] < 13)) throw new Error(`unexpected computeTrack glide ratio ${t.gr[n - 1]}`);
console.log(`smoke test OK: gr=${r.gr.toFixed(2)}, computeTrack gr=${t.gr[n - 1].toFixed(2)}`);
JS
  node smoke.mjs
)
echo "Packed: $tgz"
