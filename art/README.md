# Knights of Honor (2004 demo): rendered graphics

Everything in this folder was produced from `extracted/demo/` (the English 2004 demo)
by the scripts in `../tools/`. The extracted data is only read, never modified or executed.

```
# Pillow + numpy live in a throwaway venv; any Python 3.9+ with them works
python3 -m venv venv && venv/bin/pip install Pillow numpy
venv/bin/python -I tools/render_art.py extracted/demo art            # all steps (~2 min)
venv/bin/python -I tools/render_art.py extracted/demo art --steps sheets,screens   # partial
venv/bin/python -I tools/koh_rle.py some.rle out.png                 # one sprite
```

| script | what it does |
|---|---|
| `tools/koh_rle.py` | `.rle` sprite decoder, `.img`/`.in2` text-format parser |
| `tools/koh_bft.py` | `.bft` bitmap-font decoder and text renderer |
| `tools/koh_screens.py` | composites UI windows from `Defs/Screens/**/*.in2` |
| `tools/render_art.py` | driver: PNG mirror, contact sheets, fonts, maps, movies, screens |

## What is here

| path | contents |
|---|---|
| `png/` | 1:1 PNG conversion of **every** image file, mirroring the extracted tree. The original extension is kept in the name (`Images/citadel.rle.png`, `Images/Inscribe/ui/attack.bmp.png`) because 183 folders hold a `.bmp` and a `.rle` with the same stem. Sprite sheets and animation strips are converted whole. RLE sprites are written as RGBA with their own alpha, in the raw (uncolorized, kingdom-neutral) palette. |
| `png/manifest.tsv` | one row per source file: status, width, height, format (`rle type N`, palette kind, BMP mode) |
| `png/failed.txt` | files that did not convert. It is empty (0 of 6803). |
| `png/Fonts/*.bft.png`, `fonts.json` | glyph atlas of each bitmap font (white on transparent), with metadata |
| `sheets/` | labelled contact sheets, each 4000 px or less on its longest side (see the index below) |
| `screens/` | UI windows rebuilt from the layout files (see "Screens" below) |
| `maps/` | Europe political map, realm index maps and minimaps, plus a political composite |
| `movies/` | the 4 Bink logo movies as H.264 `.mp4`, 3 still frames each, and `movies.json` |

Conversion totals: **5077 / 5077** `.rle`, **1712 / 1712** `.bmp` (Images, EndScreens,
Maps, Tutorial), **14 / 14** `.ani` cursors, **57 / 57** `.bft` fonts, **4 / 4** `.bik` movies.
The PNG mirror is 252 MB and the whole `art/` folder is about 400 MB.

---

## File formats (reverse-engineered)

### `.rle` sprites (magic `RL`)

All integers are little-endian.

| offset | size | field |
|---|---|---|
| 0 | 2 | magic `52 4C` ("RL") |
| 2 | u32 | `data_size`: bytes from the start of the line-offset table to end of file |
| 6 | u32 | width |
| 10 | u32 | height |
| 14 | u32 | pixel type (table below) |
| 18 | u16 | palette entry count `n` (0 means no palette) |
| *when n > 0:* 20 | u32 | palette entry format: `3` = RGB565, 2 bytes per entry; `5` = `B,G,R,W`, 4 bytes per entry |
| 24 | n × 2 or n × 4 | palette |
| T | 4 × height | line offsets, relative to T (T = 20 without a palette, 24 + palette size with one) |
| … | | line data |

Example: `citadel.rle` starts `52 4c | ee 03 00 00 | 19 00 00 00 | 14 00 00 00 | 08 00 00 00 | 00 00 | 50 00 00 00 …`
This reads as 1006 data bytes, 25 × 20 px, type 8, no palette, and line 0 at +0x50 (= 20 lines × 4 bytes).

**Line encoding.** Each line is a sequence of byte pairs `[skip][run]`:

* `skip` (u8): number of fully transparent pixels.
* `run` (u8): number of pixels whose data follows. For types with alpha runs (7, 8, 9), bit 7
  marks an alpha run of `run & 0x7F` pixels, and each of those pixels is preceded by a 5-bit
  alpha byte. For types 1 and 3 the run byte is a plain 0..255 count.
* The line ends when x reaches the width. Some encoder versions still write a final `00` run
  byte after the last skip (for example the smoke strips). The decoder accepts both forms.

| type | count | pixel data in an opaque run | pixel data in an alpha run | used for |
|---|---|---|---|---|
| 1 | 24 | 1 byte palette index | (none) | fire and chimney-smoke strips, 1 icon |
| 3 | 365 | 2 bytes RGB565 | (none) | opaque building parts, brushes, smoke |
| 6 | 2 | no data: shadow pixel | (none) | hard shadow masks |
| 7 | 67 | no data: full shadow | 1 byte alpha 0..32 | soft `*.sh.rle` shadows (trees, units) |
| 8 | 3366 | 2 bytes RGB565 | `a, lo, hi`: alpha 0..31, then RGB565 | most UI pieces, buildings, terrain overlays |
| 9 | 1253 | 1 byte index | `a, idx` | units, flags, shields, some buildings (the ones that take kingdom colours) |

* RGB565 is standard (`RRRRRGGG GGGBBBBB`). Grey pixels have G = 2R, which is how the format was confirmed.
* Alpha is 5 bits (0..31, where an opaque run means 255). The PNGs use `a × 255 / 31`.
  Shadow alpha runs go up to 32. Shadows are written as black at 50 % opacity times their coverage.
  The game applies its own global shadow strength, which is not stored in the file.
* The 4-byte palette is stored **B, G, R, W**. This was confirmed by comparing
  `Units/Icons/battle_view/big_size/_multiple squads.rle` with the `.bmp` next to it.
  `W` is **not alpha**. It is the *colorization weight* (see below).
* Validation: every one of the 5077 files decodes with each line consuming exactly the bytes
  between its two offsets.

**Kingdom colours (colorization).** `Images/colorization/colorization.bmp` is 256 × 128 px:
16 ramps of 8 rows each. Each ramp runs from dark to light through one kingdom colour, and
`colorization.ini` lists the middle colour of each ramp. For a palette entry with weight `W`,
the colour is `lerp(original, ramp[luminance(original)], W / 255)`. Units and flags are mostly
grey with W = 255 on tabards, shields and cloth. Their `.img` descriptors say `colorization = 2`.
Some buildings say `colorization = 1`. Applying the same rule to them turns the whole building
red, so that mode uses W differently and is left raw (its meaning is still open). In the sheets,
units are shown in ramp 4 (red), flags and shields cycle through all 16 ramps, and
`shields_raw.png` shows the neutral palette. The `png/` mirror is always raw.

**Sprite sheets and animations.** A `.rle` can hold a grid of frames, described by its `.img`:
`cols × rows`, each frame `width/cols × height/rows`. For unit animations
(`CUniformAnimationDef`), **columns are the 8 (sometimes 16) facing directions and rows are the
animation frames**. One-column strips (tents, fire, flags, arrows) store frames or directions
vertically. `units_directions.png` and `units_all_animations.png` show row 0 of every column.

### `.img` descriptors (text)

This is the same bracketed `key = value` format as the `.def`/`.in2`/`.menu` files.
`[image] … [/image]` holds either one source or several sub-images
(`[image0]`, `[image1]` … with `class = CCompImageDef`, `images = N`). Keys that were seen:

| key | meaning |
|---|---|
| `class` | `CDrawSourceDef` (still image), `CDrawSourceImageDef`, `CUniformAnimationDef` (grid animation), `CTimedAnimationDef`, `CCompImageDef` (composite) |
| `image` | `./file.rle` or `./file.bmp`, relative to the `.img` |
| `origin = x,y` | hot spot (the foot point of a sprite) inside one frame |
| `width`, `height` | size of the whole image |
| `cols`, `rows` | frame grid |
| `animtime`, `action_frame` | ms per frame, the frame on which an attack or shot happens |
| `offset`, `order` | placement and z-order of a sub-image in a composite (e.g. a building plus its walls and well) |
| `drawmode` (+ `drawmodepercent`) | `transp` (black is the colour key), `translu`, `fire`, `clouds`, `overlay`, `selection`. Fire and smoke are blended additively in game, so in the PNGs they show raw on transparency. |
| `colorization` | 1 or 2, see above |
| `boundrects` | per-frame bounding boxes (4 × u32 per frame, written out as decimal bytes) |

### `.bmp`

These are ordinary Windows BMPs (24-bit: 1194, 8-bit palettized: 363, 1-bit masks: 122, 8-bit grey: 33,
16-bit 565 bit-fields: maps and minimaps). UI BMPs that are drawn with `drawmode = transp` use **pure black (0,0,0)
as the transparent colour key**, and the screen compositor treats it that way. The PNG mirror keeps
the BMP pixels exactly. Two terrain "textures" (`all black.bmp`, `purple.bmp`) really are solid
magenta placeholders.

### `.bft` bitmap fonts (magic `tnof`)

| offset | size | field |
|---|---|---|
| 0x00 | 4 | `tnof` ("font" reversed) |
| 0x04 | u32 | version = 2 |
| 0x08 | u32 | style flags: 1 antialiased, 2 bold, 4 italic (these match the `a`/`b`/`i` suffixes in the file names) |
| 0x0C | u16 | line height (px) |
| 0x0E | u16 | number of character ranges |
| 0x10 | 48 × u16 | face name, UTF-16LE, NUL-terminated (the rest of the buffer holds leftover tool garbage) |
| 0x74 | u16 ×4 | point size, ascent, 0, descent (ascent + descent = height) |
| 0x82 | 8 × ranges | `u16 first, u16 end (exclusive), u32 absolute offset of first glyph` |
| glyph | 12 + B×H | `f32 A, f32 B, f32 C` (Windows ABC widths; B = bitmap width, advance = A+B+C), then B × height bytes of 8-bit coverage, row-major (antialiased fonts use 0..252 in steps of 28) |

Ranges cover Latin-1, Cyrillic and some punctuation. `Fonts/fonts.in2` maps logical names
(`tooltips`, `knights_title`, `dipl_state`, …) to files. `sheets/fonts.png` shows the alias next to each font.

### Other formats

* `.ani`: standard RIFF `ACON` animated cursors. Each `icon` chunk is a 32 × 32 `.cur`. Pillow's
  CUR reader ignores the AND mask, so each frame is read as an `.ico` to keep the transparency.
* `.bik`: Bink video. The local ffmpeg decodes it (`binkvideo`, `binkaudio_*`).
* `Defs/Screens/*.in2`: UI layout. `[window]` is the root, with `wndrectwh = x,y,w,h` on a
  1024 × 768 screen (x or y = −1 means centred). Child sections nest through `[name] … [/name]`, and their
  rectangles are relative to the parent. Images come from `backimage` (`backimage1`,
  `backimage_clr`, `fullimage`, …), `tileimage` (tiled) and `image` with `imagesize = cols,rows`,
  a grid of button states in `stateorder` (e.g. `NRS` = normal, rollover, selected). The first one is drawn.
  `style` flags (`WL_TRANSPARENT`, `WL_HIDDEN`, `BL_NOAUTOBACK`, …) also appear as numbers in some
  files. Text comes from `Texts/` string tables through `text = table;key`.
* `Maps/Europe/politmap/*.bmp`: 1400 × 1400 political map. `base.bmp` is the painted terrain
  (16-bit). `realms.bmp` is 8-bit, where the pixel value is the province index (172 indices). `shtrih.bmp` is the hatching.
  `minimap/{big,mid,mini}.bmp` are 700/350/225 px versions. `map/*.dt` (terrain, textures,
  trees, roads) are binary world grids. `textures.dt` is exactly 1848² bytes and `terrain.dt` is 1848² × 4.
  They are **not decoded**: a naive height-field reading gives noise, so the cells are probably stored in blocks.

---

## What each `Images/` folder holds

| folder | contents |
|---|---|
| `Screens/PlayWnd/*` | in-game UI: HUD bars (`Main menu`, `Top toolbar world`, minimaps), dialogs (KingdomInfo, piety, taxes, books, RoyalFamily, Election, Ranking, Load/Save Dlg), province and economy panels (`economy/ui`, `economy/icons`), diplomacy and spies (`Dipl`, `Enemy kingdom`, `Spies`), battle UI (`BattleView`, `Start Battle`, `World battle`), message seals and painted event illustrations (`Messages/Illustrations`, `Event Icons`) |
| `Screens/*` (others) | dialogs, progress bars, multiplayer lobby, profile, score window, online help, credits, text symbols |
| `Nobles/Portraits` | 40 European faces (30 nobles + 10 ladies) and 13 Arab faces (10 + 3), each in 5 sizes (Big 107×133, normal+ 86×106, normal 50×63, small 36×45, mini 24×30) = 295 BMPs, plus frames and placeholders |
| `Nobles/Skills` | 25 knight-skill icons (3 states stacked) and tiny versions |
| `Units/<type>` | battle sprites per unit type: Idle/Walk/Run/Fight/Shoot/Die/Taunt… grids (8 directions × N frames), soft shadows, villagers and animals |
| `Units/Army`, `Units/tents` | world-map army figures and camp tents |
| `Units/Icons` | unit portraits: Big, Small, Squad, battle-view and battle-meter icons |
| `Structures/Houses`, `Exts`, `Zones`, `Market`, `Stagings` | town and village buildings by level (`Level_N`), damage level (`DL_0..2`), construction stage, world-map version (`World`), animations (windows, smoke, mills), extensions, zone layouts |
| `Structures/Castle`, `Structures/Houses/Castle` | castle walls, towers, gates (close view), world-map castles, castle flags |
| `Structures/Icons` | 128×128 building icons |
| `Flags`, `Shields` | banners for castles, squads, interface and political map (all grey with W = 255, so they take kingdom colours); coats of arms in 2 sizes |
| `Terrain` | close-view and world textures (320×190…640×360), world shores, borders, roads, rivers, grid, 32×19 blend masks, relief templates |
| `Ground` | fields, patches, ground objects, stockpiles, mines, quarry, valuables on the ground |
| `Trees` | broad-leaf, pine, dead trees and bushes (with fall animations and shadows), world-map trees |
| `World_icons`, `3dmapicons`, `Realms`, `Inscribe` | world-map icons (valuables, exotics, assets, allowed zones), 3-D map icons, realm labels, army, realm and UI inscriptions |
| `Cursors`, `pointers`, `PathArrows*` | animated mouse cursors, move pointers, 32-direction path arrows |
| `Air`, `Smoke`, `Fire`, `Water` | birds and clouds, smoke and fire strips, water animation |
| `colorization` | the kingdom colour ramps |

---

## UI colour palette

These are measured from the decoded pieces (median-cut, share of opaque pixels in brackets).

| element | colours |
|---|---|
| Parchment (dialog backgrounds, `KingdomInfo/back.rle`) | `#dac9b0` (20 %), `#d4c2a8` (15 %), `#cfbea5` (25 %), `#cab89e` (23 %), `#bdaa8f` (17 %) |
| Scroll / message parchment, darker edge | `#d2c0a6`, `#c8b69c`, `#b5a389`, `#8d7c65` |
| Carved grey stone frames (top toolbar) | `#736f66`, `#615d54`, `#594f42`, `#393830` |
| Gilt plates and trim | `#a89c76`, `#858071`, `#726e54` |
| Dark slate (bottom bar, royal-court relief) | `#4e5144`, `#42453a`, `#2e2f28`, `#2b2c26`, `#1c1d1a` |
| Text (from the defs) | tooltip text `#efcf92` (239,207,146) with a black 1 px shadow. Play-window text is `#ffc85a`. Inline colour codes (`Defs/Screens/textcolors.ini`): gold `#f5e3a8`, grey `#aaaaaa`, light grey `#dcdcdc`, red `#c8321e`, green `#206003`, brown `#ae3b0e`, blue `#0000ff`. Black text is used on parchment. |
| Kingdom colours (`colorization.ini`) | `#6fcff7` `#428bca` `#a864a8` `#3ab878` `#fff669` `#f6931c` `#e53c42` `#8c633a` `#99ad89` `#d6d623` `#0a60a3` `#c60c74` `#9b995a` `#8a0000` `#d4b921` `#808080` |

---

## Sheet index (`sheets/`)

Every sheet uses a dark background with a checkerboard behind each image (so alpha stays
visible). Each image has a label with its path relative to `Images/` (or to the named folder).

| sheet | images | file(s) |
|---|---|---|
| Knight portraits, big | 55 | `portraits_big.png` |
| Knight portraits, normal+ | 53 | `portraits_normalplus.png` |
| Knight portraits, normal | 55 | `portraits_normal.png` |
| Knight portraits, small (2×) | 55 | `portraits_small.png` |
| Knight portraits, mini (2×) | 73 | `portraits_mini.png` |
| Portrait frames, placeholders | 14 | `portraits_frames_misc.png` |
| Skill icons | 51 | `skill_icons.png` |
| Unit icons | 511 | `unit_icons.png` |
| Valuables, exotic goods, assets, economy icons | 463 | `valuables_goods_assets.png` |
| Building icons | 23 | `building_icons.png` |
| Structures: houses | 957 | `structures_houses_part01.png`, `_part02.png` |
| Structures: extensions | 377 | `structures_exts.png` |
| Structures: zones | 418 | `structures_zones_part01.png`, `_part02.png` |
| Structures: market, stagings, effects, smoke, fire | 15/14/1/3/3 | `structures_market.png`, `structures_stagings.png`, `structures_effects.png`, `structures_smoke.png`, `structures_fire.png` |
| Castles | 345 | `castles_part01.png`, `_part02.png` |
| Unit sprites, one animation per unit × every direction | 58 | `units_directions.png` |
| Unit sprites, every animation × every direction | 624 | `units_all_animations_part01.png`, `_part02.png` |
| Flags (kingdom colours cycled) | 318 | `flags.png` |
| Shields (colours cycled, and raw) | 68 + 68 | `shields.png`, `shields_raw.png` |
| Terrain textures | 248 | `terrain_tiles.png` |
| World shores, borders, roads, grid | 131 | `terrain_world_overlays.png` |
| Terrain masks and templates | 121 | `terrain_masks_templates.png` |
| Ground objects, water | 254 | `ground_objects.png` |
| Trees and bushes | 85 | `trees.png` |
| UI pieces: HUD, messages, battle | 345 | `ui_playwnd_hud.png` |
| UI pieces: kingdom, court, nobles | 204 | `ui_playwnd_kingdom.png` |
| UI pieces: diplomacy, spies, political map | 362 | `ui_playwnd_diplomacy_map.png` |
| UI pieces: economy | 431 | `ui_playwnd_economy.png` |
| UI pieces: other PlayWnd | 56 | `ui_playwnd_other.png` |
| UI pieces: dialogs, multiplayer, help, credits | 182 | `ui_menus_dialogs_multiplayer.png` |
| Cursors, pointers, path arrows | 81 | `cursors_pointers.png` |
| World icons, 3-D map icons, inscriptions, air, smoke, fire | 201 | `world_icons_effects.png` |
| Colorization ramps | 6 | `colorization.png` |
| Fonts (all 57 `.bft`, each rendered with its own glyphs) | 57 | `fonts.png` |
| End screens | 3 | `end_screens.png` |
| Maps | 9 | `maps_part01.png`, `_part02.png` |
| Reconstructed screens overview | 176 | `screens_overview_part01.png`, `_part02.png` |

`sheets/index.json` holds the same list in machine-readable form.

## Screens (`screens/`)

* **Full 1024 × 768 composites** (the HUD = top toolbar, bottom command bar and minimap, drawn on a
  neutral backdrop where the 3-D world would be):
  * `_main_game_hud_1024x768.png`
  * with dialogs on top: `_hud_with_kingdom_…` (tabbed kingdom window, first page),
    `_hud_with_royal_family_…`, `_hud_with_main_menu_…`, `_hud_with_load_game_…`, `_hud_with_save_game_…`,
    `_hud_with_ranking_…`, `_hud_with_election_…`, `_hud_with_diplomacy_offer_…`
  * with the bottom panel replaced: `_hud_with_province_castle_…` (province/town panel),
    `_hud_with_foreign_kingdom_diplomacy_…` (foreign-kingdom panel with the diplomacy actions),
    `_hud_with_army_…` (only partial: most army-panel pieces are hidden by default)
* **Every layout file on its own**: 164 of the 252 `.in2` files produced a picture
  (`PlayWnd__*.png`, `Dialogs__*.png`, `Multiplayer__*.png`, …). The other 88 have no drawable
  image of their own. They are code-drawn lists, text-only rows, or use images that are missing from the demo.
  See `screens_index.tsv` (pieces drawn per file) and `missing_images.txt`
  (180 image references that the demo does not ship). These include the main diplomacy window
  `own_kingdom_dlg.in2` (`dipl_back.rle` and its buttons), the knights-info dialog and the political-map kingdom dialog.
* Only graphics are drawn. Labels, numbers, portraits and lists are filled in by the game at run time.
  Controls marked `WL_HIDDEN` are skipped, except the first page of a tabbed dialog.
  Positions follow the layout files exactly. Whether a button image should be centred inside its
  rectangle is a guess (top-left is used).

## Not decoded or approximated

* Everything decoded. Approximations: additive `fire`/`clouds` blending (the PNGs show the
  raw colours), the global shadow strength (50 % is assumed), and the `colorization = 1` mode (left raw).
* The world grids `Maps/Europe/map/*.dt` are not decoded. The picture of Europe comes from the
  political-map and minimap BMPs instead (`maps/europe_politmap_base.png`, `maps/europe_political_composite.png`:
  the base map tinted by province index with province borders, using colours chosen by the script).
* No text was rendered into the UI composites.

## Visual style (observations)

The game looks like a hand-painted medieval manuscript set in a hard, carved frame. The interface
is built from grey weathered stone and dark slate panels in relief (knotwork, leaves, a family-tree carving
behind the royal court). They are trimmed with worn gilt bars, rivets and round bronze bosses, and
twisted red-and-gold cords hang from crowns. Content areas are aged parchment in warm beige with faint red
ruled borders. Icons are small gilded metal or embossed stone emblems with 3 states (normal, rollover,
pressed). The portraits look like coloured-pencil or gouache paintings on a dark vignette. They are
caricatured and expressive (crowned kings, chain-mail knights, turbaned emirs, ladies with circlets).
Event and message illustrations use the same loose painterly look, washed out like ink on parchment.
The battle and town art is pre-rendered isometric 3-D with soft baked shadows. The buildings are half-timbered,
thatched or tiled, with several damage states each. Units are small (about 50 px) figures in 8 directions,
mostly grey cloth that is tinted at run time to one of 16 kingdom colours. The world and political maps are painted
like an old atlas: a teal sea, provinces in muted pastels, and hatched relief. The type mixes
calligraphic faces (Monotype Corsiva, Old English, Black Chancery, Celtic Garamond, Morpheus) for
titles and names with Arial, Verdana and Myriad for numbers and body text.
