# Vendored: claymation

| | |
|---|---|
| Upstream | https://github.com/fournarin/claymation |
| Commit | `3e3394d` (`v1.7.0`) |
| License | MIT (see `vendor/claymation/LICENSE`, copied verbatim) |
| Copied | `skills/claymation/assets/lib/*` -> `vendor/claymation/` |
| Not copied | `gallery/`, `site/`, `evals/`, `docs/`, `skills/claymation/SKILL.md` |
| Size | 11 files, ~400 KB |

## Why vendored

Games in the `clay/` track run completely offline and reproducibly against `web/node_modules/three/build/three.module.js` and `clay/vendor/claymation/index.js`. No CDN calls, no machine-local paths, and deterministic headless verification under `just clay-verify`.

## Local deviations

- **No em dashes.** Em/en dashes in vendored `.js` comments were normalized to ASCII hyphens on 2026-12-29 to comply with the fleet text guard. All 10 files pass `node --check`.

## Updating

1. Fetch `skills/claymation/assets/lib/*` and `LICENSE` from `https://github.com/fournarin/claymation`.
2. Normalize em/en dashes to `-` and LF line endings.
3. Run `node --check` on every `.js` file in `clay/vendor/claymation/`.
4. Run `just clay-verify` and inspect `shots/` before committing.
5. Update the table above.
