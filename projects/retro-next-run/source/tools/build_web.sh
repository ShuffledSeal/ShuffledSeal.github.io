#!/usr/bin/env bash
# Build the static site. Production requires the current Rust/WASM JS shim.
# --ui-test omits engine binaries for isolated request-interception tests only;
# it never copies web/testing/ or installs a mock/fallback.
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
MODE=production
if [[ "${1:-}" == "--ui-test" ]]; then
  MODE=ui-test
  shift
fi
if [[ "${1:-}" == "--help" || "${1:-}" == "-h" ]]; then
  cat <<'USAGE'
Usage: tools/build_web.sh [--ui-test] [output-directory]

Production (default):
  Builds the release WASM with Cargo/wasm-bindgen, appends the thin production
  adapter, and produces ./dist with exactly one current JS/WASM engine pair.
  Set RETRO_ENGINE_DIR only to use a prebuilt pair with those exact filenames.

Isolated UI test:
  --ui-test omits the engine so Playwright can intercept its module request.
  web/testing/ is never copied. The result is not a deployable production site.
USAGE
  exit 0
fi

OUTPUT=${1:-"$ROOT/dist"}
if command -v realpath >/dev/null 2>&1; then
  OUTPUT=$(realpath -m -- "$OUTPUT")
fi
case "$OUTPUT" in
  /|"$HOME"|"$ROOT"|"$ROOT/.."|"$(dirname "$ROOT")"|"$(dirname "$ROOT")/art"|"$ROOT/data"|"$ROOT/private"|"$ROOT/web"|"$ROOT/static"|"$ROOT/tools")
    echo "Refusing unsafe output directory: $OUTPUT" >&2
    exit 2
    ;;
esac

ENGINE_DIR=${RETRO_ENGINE_DIR:-}
if [[ "$MODE" == production ]]; then
  if [[ -z "$ENGINE_DIR" ]]; then
    if [[ -f "$HOME/.cargo/env" ]]; then source "$HOME/.cargo/env"; fi
    for tool in cargo wasm-bindgen; do
      if ! command -v "$tool" >/dev/null 2>&1; then
        echo "Production build requires $tool and the wasm32-unknown-unknown target." >&2
        exit 3
      fi
    done
    TARGET_DIR=${CARGO_TARGET_DIR:-"$ROOT/target"}
    if [[ "$TARGET_DIR" != /* ]]; then TARGET_DIR="$ROOT/$TARGET_DIR"; fi
    ENGINE_DIR="$TARGET_DIR/web-engine-v3"
    rm -rf -- "$ENGINE_DIR"
    mkdir -p "$ENGINE_DIR"
    # Keep local checkout paths out of the public WASM binary's diagnostics.
    RUSTFLAGS="${RUSTFLAGS:+${RUSTFLAGS} }--remap-path-prefix=$ROOT=/retro-next-run --remap-path-prefix=$HOME/.cargo=/cargo --remap-path-prefix=$HOME/.rustup=/rustup" \
      cargo build --manifest-path "$ROOT/Cargo.toml" --target-dir "$TARGET_DIR" --release --target wasm32-unknown-unknown
    wasm-bindgen "$TARGET_DIR/wasm32-unknown-unknown/release/retro_next_core.wasm" \
      --target web --out-dir "$ENGINE_DIR" --out-name retro_engine_v3
    cat -- "$ROOT/web/engine-shim.js" >> "$ENGINE_DIR/retro_engine_v3.js"
  fi
  for required in retro_engine_v3.js retro_engine_v3_bg.wasm; do
    if [[ ! -s "$ENGINE_DIR/$required" ]]; then
      echo "Missing production Rust/WASM asset: $ENGINE_DIR/$required" >&2
      echo "Stage the current versioned pair there or set RETRO_ENGINE_DIR. Use --ui-test only for isolated UI tests." >&2
      exit 3
    fi
  done
fi

# Artwork is also served directly by Pages. Keep one canonical copy in the project.
ART="$ROOT/../art"
test -s "$ART/index.json" && test -s "$ART/credits.json" || { echo "Gallery missing from $ART" >&2; exit 4; }
rm -rf -- "$OUTPUT"
mkdir -p "$OUTPUT/assets/data" "$OUTPUT/assets/engine"

cp -- "$ROOT"/web/index.html "$ROOT"/web/tiers.html "$ROOT"/web/data.html "$OUTPUT"/
cp -- "$ROOT"/PRIVACY.md "$OUTPUT"/PRIVACY.md
cp -- "$ROOT"/web/app.js "$ROOT"/web/engine.js "$ROOT"/web/ui.js "$ROOT"/web/play.js "$ROOT"/web/tiers.js "$ROOT"/web/gallery.js "$OUTPUT"/
cp -R -- "$ART" "$OUTPUT/art"
cp -R -- "$ROOT/static/." "$OUTPUT/assets/"
cp -- "$ROOT/data/retro-catalogue.json" "$ROOT/data/demo.json" "$ROOT/data/preference-baseline.json" "$OUTPUT/assets/data/"
: > "$OUTPUT/.nojekyll"

if [[ "$MODE" == production ]]; then
  cp -- "$ENGINE_DIR/retro_engine_v3.js" "$ENGINE_DIR/retro_engine_v3_bg.wasm" "$OUTPUT/assets/engine/"
fi

# Static smoke checks: no HTML rewriting, only validation.
for file in index.html tiers.html data.html; do
  grep -q 'id="main"' "$OUTPUT/$file"
  grep -q 'id="retry-engine"' "$OUTPUT/$file"
  grep -q 'id="live-region"' "$OUTPUT/$file"
  grep -q 'href="./assets/styles.css"' "$OUTPUT/$file"
  grep -q 'http-equiv="Content-Security-Policy"' "$OUTPUT/$file"
  grep -q "connect-src 'self'" "$OUTPUT/$file"
  grep -q "script-src 'self' 'wasm-unsafe-eval'" "$OUTPUT/$file"
  grep -q 'name="referrer" content="no-referrer"' "$OUTPUT/$file"
done
if grep -P '<script(?![^>]*src=)' "$OUTPUT"/*.html; then
  echo "Inline bootstrap must be removed or explicitly hashed before enforcing CSP" >&2
  exit 4
fi
grep -q 'id="recommendation-content"' "$OUTPUT/index.html"
grep -q 'id="tiers-board"' "$OUTPUT/tiers.html"
grep -q 'id="import-preview"' "$OUTPUT/data.html"
grep -q 'ENGINE_API_VERSION = 3' "$OUTPUT/engine.js"
grep -q 'retro-next-run.' "$OUTPUT/engine.js"
jq -e '.schema_version == "1.0" and (.works | length > 0)' "$OUTPUT/assets/data/retro-catalogue.json" >/dev/null
jq -e '.schema_version == "1.0" and .synthetic == true and .anonymised == true' "$OUTPUT/assets/data/demo.json" >/dev/null
jq -e '.schema_version == "1.0" and .kind == "retro-next-run.preference-baseline" and .anchors == []' "$OUTPUT/assets/data/preference-baseline.json" >/dev/null
jq -e '([.discovery_pool[] | has("absence_evidence")] | all | not) and (([.works[] | select(.recommendation_eligible == true and .kind == "game") | .id] | unique) as $eligible | ([.discovery_pool[].work_id] | unique) as $discovery | (($discovery - $eligible) | length == 0))' "$OUTPUT/assets/data/retro-catalogue.json" >/dev/null

if grep -Eiq "<(script|img|iframe|source|link)[^>]+(src|href)=['\"]https?://" "$OUTPUT"/*.html; then
  echo "External executable/image/style hotlink found in HTML" >&2
  exit 4
fi
if find "$OUTPUT" -type f \( -iname '*.csv' -o -name 'device-library.json' -o -name 'steam-library.json' -o -name 'device-resolution.json' -o -name 'validation-report.json' \) | grep -q .; then
  echo "Private import or derived inventory found in output" >&2
  exit 4
fi
if find "$OUTPUT" -type f -path '*/testing/*' | grep -q .; then
  echo "Test-only files found in output" >&2
  exit 4
fi
if [[ "$MODE" == production ]]; then
  mapfile -t engine_js < <(find "$OUTPUT/assets/engine" -maxdepth 1 -type f -name '*.js')
  mapfile -t engine_wasm < <(find "$OUTPUT/assets/engine" -maxdepth 1 -type f -name '*.wasm')
  if [[ ${#engine_js[@]} -ne 1 || ${#engine_wasm[@]} -ne 1 ]]; then
    echo "Expected one current engine JS/WASM pair; found ${#engine_js[@]} JS and ${#engine_wasm[@]} WASM files" >&2
    exit 4
  fi
  test -s "$OUTPUT/assets/engine/retro_engine_v3_bg.wasm"
  grep -q 'export const ENGINE_API_VERSION = 3' "$OUTPUT/assets/engine/retro_engine_v3.js"
  grep -q 'export async function createEngine(host)' "$OUTPUT/assets/engine/retro_engine_v3.js"
  if grep -R -a -q -F -- "$HOME/" "$OUTPUT"; then
    echo "Local home-directory path found in public output; rebuild with path remapping" >&2
    exit 4
  fi
fi
test -f "$OUTPUT/.nojekyll"

printf 'Built %s (%s)\n' "$OUTPUT" "$MODE"
printf 'Public data: %s works; neutral cold start plus synthetic evaluation demo.\n' "$(jq '.works | length' "$OUTPUT/assets/data/retro-catalogue.json")"
if [[ "$MODE" == ui-test ]]; then
  echo 'UI-test output has no engine and no mock; intercept retro_engine_v3.js in the test runner.'
fi
