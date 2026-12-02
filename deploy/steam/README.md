# Steam Distribution Prep

## Licensing Gate (Required First)

Do not upload or publish Tetra on Steam (free or paid) without written permission from Jeffiot (`jeffiotcontact@gmail.com`, subject `"Tetra Licensing"`).

The Tetra canon and derived artwork are under CC BY-NC 4.0 ([LICENSE-CONTENT](../../LICENSE-CONTENT)), and the game/server code is GNU AGPLv3 ([LICENSE-CODE](../../LICENSE-CODE)). Even for a free Steam app, get Jeffiot's explicit sign-off on the Steam store page, credits, and distribution terms first.

## Technical Checklist

1. **Keep Steamworks optional (`--features steam`)**: `crates/tetra-client/Cargo.toml` isolates Steam SDK support behind an optional `steam` Cargo feature so standalone `.exe`, `.deb`, `.dmg`, and browser WASM builds stay 100% FOSS and DRM-free.
2. **Zero-PII account compatibility**: Steam builds can still use the local 12-word recovery phrase (`data/local_identity.txt`) or bind a Steam ID to a server account only if you explicitly enable an optional Steam auth ticket flow later. No email or personal info is collected.
3. **Steam Deck**: Linux native `tetra-client` builds run directly on SteamOS without Proton.
4. **Store art sizes**: Use `assets/branding/tetra-hero.png` and `assets/branding/tetra-icon.png` as source layers for Steam header capsules (`920x430`), library hero (`3840x1240`), and app icons (`256x256`).
5. **SteamPipe upload**: Replace `YOUR_STEAM_APP_ID` and depot IDs in `app_build_template.vdf` and the three `depot_build_*.vdf` files, stage release binaries under `target/steam_content/{windows,linux,macos}`, then run `steamcmd +login <user> +run_app_build app_build_template.vdf +quit`.
