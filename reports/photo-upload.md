# Dish photos: upload from the web (2026-11-29)

Closes the "no photos in search/pickers" gap and gives every dish a real, replaceable photo.

## Server

| Piece | Where |
|---|---|
| Table | `recipe_photos(id, recipe_id, path, bytes, is_primary, uploaded_by, created_at)` + index |
| Upload | `POST /api/recipes/{slug}/photo` (multipart `photo`, ≤ 12 MB) |
| Delete | `DELETE /api/recipes/{slug}/photo/{id}` |
| Serve | `GET /photos/{hash}.webp` — immutable cache, `..`/`/` refused |
| Normalise | the Python sidecar gained `POST /photo` → 640×480 WebP q78 (`pipeline.normalize_photo`) |

Rust deliberately does no pixel work: the OCR container already has Pillow, so the server posts the
upload there and stores the WebP it gets back. `bootstrap` and `/api/recipe/{slug}` now return
`photo` and `photo_id`; the first photo of a recipe becomes `is_primary`, deleting it promotes the
newest remaining one and removes the file.

## Client

- `coverBox()` uses `r.photo` with a fallback to the seeded `/assets/dishes/<slug>.webp`, then the
  emoji stamp.
- New `thumbBox()` — 44 px rounded photo used by the plan rows **and the dish picker** (previously an
  emoji tile).
- Recipe screen: «Додати фото» / «Замінити фото» / «Прибрати фото»; the upload re-fetches bootstrap so
  the grid updates without a reload.
- `.pick-list` lost its own `max-height` — the sheet scrolls once instead of twice (nested scroll was
  reported as broken).

## Verified on the homelab

```
POST /api/recipes/borshch/photo  -> {"id":1,"photo":"/photos/ba2663….webp","bytes":14056}
bootstrap borshch                -> photo + photo_id returned
GET /photos/ba2663….webp         -> 200 image/webp
GET /photos/../../.env           -> 400
DELETE …/photo/1                 -> {"ok":true}
```
Browser (390×844, cache off): recipe screen shows «Додати фото»; picker 46 rows / 46 thumbs / 44 with
`<img>` (2 dishes have no photo and keep the emoji); plan rows show thumbs.

## Not done yet (P3 in the roadmap)

Per-account ownership and quota, 160 px thumbnails, `width/height` on the images, and retry/queue on
Android. Right now `/photos/<hash>.webp` is public — the name is a content hash, same model as the
seeded assets; if the app ever leaves the household it needs an auth check plus signed URLs.
