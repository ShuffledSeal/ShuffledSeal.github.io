#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if ! command -v cargo >/dev/null 2>&1; then source "$HOME/.cargo/env"; fi

cargo build --release --lib --target wasm32-unknown-unknown
mkdir -p static/wasm
wasm-bindgen --target web --out-dir static/wasm --out-name roguelite_engine_v6 \
  target/wasm32-unknown-unknown/release/roguelite_next_run.wasm

if [[ -n "${ROGUELITE_TIER_LIST:-}" ]]; then
  TIER_LIST_SOURCE="$ROGUELITE_TIER_LIST"
elif [[ -f ../Roguelite-Tier-List.html ]]; then
  TIER_LIST_SOURCE="../Roguelite-Tier-List.html"
else
  TIER_LIST_SOURCE="standalone/Roguelite-Tier-List.html"
fi
export TIER_LIST_SOURCE

rm -rf dist
mkdir -p dist/data
cp web/index.html web/online.js dist/
python3 - <<'PY'
from pathlib import Path
import os
import re
css = Path('static/style.css').read_text()
css = css.replace("url('/font/inter.woff2')", "url('fonts/inter.woff2')")
css = css.replace("url('/font/jersey.woff2')", "url('fonts/jersey.woff2')")
Path('dist/style.css').write_text(css + '\n' + Path('web/online.css').read_text())
main = Path(os.environ['TIER_LIST_SOURCE']).read_text()
main = main.replace('href="http://127.0.0.1:8787/"', 'href="./"')
Path('dist/tier-list.html').write_text(main)
page = Path('web/index.html').read_text()
page = page.replace('<body>', '<body data-mode="general">')
page = page.replace('<title>Roguelite Next Run</title>', '<title>Library Next Run · General recommendations</title>')
page = page.replace('<strong>Roguelite Next Run</strong>', '<strong>Library Next Run</strong>')
page = page.replace('<a href="general.html">General picks</a>', '<a href="./">Roguelite picks</a>')
page = page.replace('Find your next run', 'Explore your whole library')
page = page.replace('Reading your tier list…', 'Reading your library…')
page = page.replace('Tier list and library data stay in this browser.', 'General demo: median-relative engagement, weighted Steam tags, Bayesian quality and MMR diversity.')
page = re.sub(r'<label class="button ghost">Import tier backup.*?</label>', '', page, flags=re.S)
page = re.sub(r'<fieldset class="curiosity-control".*?</fieldset>', '', page, flags=re.S)
page = page.replace('<input type="hidden" id="curiosity" name="curiosity" value="balanced">', '')
page = re.sub(r'(<select id="mood" name="mood">).*?(</select>)', r'''\1<option value="all">For you</option><option value="deckbuilder">Deckbuilders</option><option value="co-op">Co-op</option><option value="short">Short games</option><option value="adventure">Adventure</option><option value="rpg">RPG</option><option value="strategy">Strategy</option><option value="puzzle">Puzzle</option><option value="shooter">Shooter</option><option value="cozy">Cozy</option><option value="horror">Horror</option><option value="platformer">Platformer</option><option value="simulation">Simulation</option><option value="story rich">Story rich</option><option value="open world">Open world</option>\2''', page, flags=re.S)
help_text = '''<section id="how-it-works"><details><summary>How general recommendations work</summary><div class="help-grid"><p><strong>1 · Median-relative engagement</strong> Playtime is compared with each game’s global median. Every playable game with playtime contributes to an all-anchor profile, weighted by confidence and capped by series.</p><p><strong>2 · Weighted tags and references</strong> Rust weights Steam community tags by votes, rank and rarity, then combines the all-anchor profile with the nearest played reference and lists concrete shared tags.</p><p><strong>3 · Bayesian quality and MMR</strong> Community review quality is shrunk toward a library prior, while MMR diversifies the recommendation head. Only playable, deduplicated games below your chosen cap appear.</p></div></details></section>'''
page = re.sub(r'<section id="how-it-works">.*?</section>', help_text, page, flags=re.S)
page = '\n'.join(line.rstrip() for line in page.splitlines()) + '\n'
Path('dist/general.html').write_text(page)
PY
cp static/favicon.svg dist/
cp LICENSE SOURCES.md dist/
cp data/catalogue.json data/general-library.json dist/data/
cp data/demo-tiers.json dist/data/tiers.json
cp -r static/covers static/fonts dist/
mkdir -p dist/wasm
cp static/wasm/roguelite_engine_v6* dist/wasm/
if [ -d static/general-covers ]; then
  cp -r static/general-covers dist/
  python3 - <<'PY'
from pathlib import Path
from PIL import Image
import json
needed = {game['id'] for game in json.loads(Path('data/general-library.json').read_text()) if game['mins'] < 600}
for path in Path('dist/general-covers').glob('*.jpg'):
    if path.stem not in needed:
        path.unlink()
        continue
    image = Image.open(path).convert('RGB')
    image.thumbnail((360, 540))
    image.save(path, quality=78, optimize=True)
PY
fi
touch dist/.nojekyll
printf 'Static GitHub Pages package built in dist/\n'
