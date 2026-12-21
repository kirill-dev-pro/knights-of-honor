#!/usr/bin/env bash
# Ремейк Knights of Honor: dev-сервер и сборка. Подробности — docs/ENGINE.md.
#   ./dev.sh          trunk serve → http://localhost:8080 (пересборка при изменениях)
#   ./dev.sh build    релизная сборка в web/dist/
#   ./dev.sh test     cargo test (headless)
#   ./dev.sh native   нативное окно (cargo run), удобно для отладки
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"

need() { command -v "$1" >/dev/null 2>&1 || { echo "нет $1: $2" >&2; exit 1; }; }
need cargo "установите rustup (https://rustup.rs)"
need trunk "brew install trunk  (или cargo install trunk --locked)"
if ! rustup target list --installed | grep -qx wasm32-unknown-unknown; then
  rustup target add wasm32-unknown-unknown
fi
for f in maps/politmap_base.png maps/realms.bmp maps/minimap_mini.png ui/hud_frame.png data/provinces.json \
         data/kingdoms_provinces.json data/heraldry.json data/kings.json data/ui_texts.json \
         fonts/old_eng_14.bft ui/shields_small.png ui/windows/province.png ui/screens/main_world.in2 \
         data/declension.json data/strat.json maps/world/textures.dt maps/world/light.dt strat/objects.png \
         shaders/strat_ground.wgsl; do
  [[ -f "web/assets/$f" ]] || { echo "нет web/assets/$f — соберите: python3 web/prepare_assets.py" >&2; exit 1; }
done

case "${1:-serve}" in
  serve)  shift || true; exec trunk serve "$@" ;;
  # относительные пути (./koh-….js): сайт на GitHub Pages живёт в подкаталоге /koh-remake/, а с «/koh-…»
  # браузер искал движок в корне домена и получал 404 — заставка висела вечно
  build)  shift; exec trunk build --release --public-url ./ "$@" ;;
  test)   shift; exec cargo test "$@" ;;
  native) shift; exec cargo run "$@" ;;
  *) echo "использование: ./dev.sh [serve|build|test|native]" >&2; exit 2 ;;
esac
