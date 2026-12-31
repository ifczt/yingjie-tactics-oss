# Credits

신영걸전 (*Shin Hero*, 新英傑傳) is a remaster built on Eiketsuden Reloaded, the open-source
engine by jeiel85 (<https://github.com/jeiel85/eiketsuden-reloaded>), an original reimplementation.
No file of the original game by KOEI / KOEI TECMO (graphics, music, sound, text, data or code) is in
this repository. The original mode converts the player's own copy on the player's computer, and the
converted pack stays there.

Not bundled with the game: the portrait sets in `assets/portraits/` (`classic`, `dot-a`), and whatever the
converter makes from a player's own copy of the original.

The base pack (`data/base`) holds:

* media from the openly licensed sources below, pinned by URL and SHA-256;
* pixel art made for the project and dedicated to the public domain (CC0);
* the remaster view's art, generated for the project with image models (the later pictures'
  prompts are kept in their scripts in `tools/assets/`; the earliest have no script). Much of it is derived from the original's pictures: the battle and campaign
  maps, the portraits, the units, the story pictures, the towns and rooms and the figures were
  repainted from them. By the owner's decision of 2026-12-09 that repainted art may go out with the game
  (the downloads and the web game). No file of the original goes with it;
* the remaster view's audio: sounds synthesized for the project, and music and one recording
  supplied by the owner (some of the music made with an AI music tool);
* text and data written for the project.

The rules and numbers of the original are reproduced as facts (see D5 in
[`docs/DECISIONS.md`](docs/DECISIONS.md)); people, places and events come from history and the
public-domain novel; the names of classes, strategies and items are plain words for what they are,
so some of them coincide with the terms of the original's localisations. The story, the dialogue and
the titles of the chapters, acts and scenes of the base pack are our own.

## Licences

| what | licence |
|---|---|
| Engine and tool code (`crates/`, `tools/`, `web/` except the bundled third-party JavaScript) | GPL-3.0-or-later, see [`LICENSE`](LICENSE) |
| Content of the base pack: the text and data files `data/base/pack.toml`, `officers.toml`, `campaign.toml`, `rules/*.toml`, `battles/*.toml`, `dramas/*.drama` and `credits.txt` | [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) (Creative Commons Attribution-ShareAlike 4.0 International) |
| Media of the base pack (`data/base/gfx`, `sfx`, `bgm`, `fonts`) | the licence of each source, listed below |
| The original mode's converted pack (portraits, maps, music, sound effects …) | not part of this repository: the converter makes it on the player's machine from the player's own copy of the original game, and it stays there |
| `web/mq_js_bundle.js` | MIT OR Apache-2.0 (the miniquad, quad-snd and sapp-jsutils crates it is built from) |
| `vendor/miniquad`, `vendor/macroquad` | MIT OR Apache-2.0 (the crates' own licence files beside them), with this project's changes |
| `vendor/shin-duel` | MIT for the code; what it leaves out (fonts under the SIL OFL 1.1, ported code, recordings) is in its `LICENSE-SCOPE.md`, and the libraries it links in `NOTICES.txt` and `NOTICES-sound.txt`. For a download: `tools/duel/THIRD-PARTY-NOTICES.txt`, made by `tools/duel/notices.py` |

To reuse the scenario text or data, credit "Eiketsuden Reloaded contributors" with a link to this
repository, state that the text is licensed under CC BY-SA 4.0 and say what you changed; your
adaptation must use the same licence.

The asset pipeline in [`tools/assets/`](tools/assets/README.md) pins each third-party source by URL
and SHA-256 (`tools/assets/sources.toml`) and rebuilds the files made from those sources byte for
byte. The rest is not rebuilt from pinned sources: the remaster art (`gfx/remaster/`,
`gfx/portraits/remaster_a`, `remaster_b`) comes from image models, and the remaster
audio (`sfx/remaster/`, `bgm/remaster/`) is synthesized or supplied by the owner
([Art made for this project](#art-made-for-this-project),
[Sound made or supplied for this project](#sound-made-or-supplied-for-this-project)).
`data/base/credits.txt` is the short attribution record kept with the pack (the game has no credits
screen).

## Third-party assets

### Paintings

From Wikimedia Commons (original files).

| output | work | artist | holding | licence | source |
|---|---|---|---|---|---|
| `data/base/gfx/bg/camp.png` | 萬樹園賜宴圖 *Imperial Banquet in the Garden of Ten Thousand Trees* (1755) | Jean-Denis Attiret (王致誠), Giuseppe Castiglione (郎世寧) and other court painters | Palace Museum, Beijing | public domain | <https://commons.wikimedia.org/wiki/File:%E8%90%AC%E6%A8%B9%E5%9C%92%E8%B3%9C%E5%AE%B4%E5%9C%96.jpg> |

Changes: `camp` is cropped to 16:9, scaled to 960x540, colour-graded (less saturation, a common
brightness, highlight roll-off, vignette) and reduced to 256 colours (`tools/assets/build_backgrounds.py`).
`black` is a plain black image made by the pipeline.

### Music

All tracks are cut to clean start and end points (the `enemy` theme to a bar-aligned loop of its
demo mix, `victory` to one fanfare), faded at the edges, loudness-normalised to -16 LUFS and
re-encoded as Ogg Vorbis (`tools/assets/build_music.py` lists the exact cuts).

**Kevin MacLeod** (CC BY 4.0) — `bgm/peace.ogg` ("Shenyang"), `bgm/tension.ogg` ("Asian Drums"),
`bgm/sad.ogg` ("Nu Flute"), `bgm/camp.ogg` ("Ishikari Lore"), `bgm/battle.ogg` ("Mountain Emperor"),
`bgm/boss.ogg` ("Five Armies"); MP3s from <https://incompetech.com/music/royalty-free/mp3-royaltyfree/>
(URL and SHA-256 of each in `tools/assets/sources.toml`). Attribution, in the form the incompetech
licence page asks for:

> "Shenyang", "Asian Drums", "Nu Flute", "Ishikari Lore", "Mountain Emperor", "Five Armies"<br>
> Kevin MacLeod (incompetech.com)<br>
> Licensed under Creative Commons: By Attribution 4.0<br>
> http://creativecommons.org/licenses/by/4.0/

| output | title | author | licence | source |
|---|---|---|---|---|
| `bgm/title.ogg` | Views From Atop the Jade Kings Throne | Hitctrl ("HitCtrl") | [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/) | <https://opengameart.org/content/views-from-atop-the-jade-kings-throne> |
| `bgm/enemy.ogg` | Samurai Nights (demo mix, loop section) | Majadroid (Maik Hoffmann) | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) (also offered as CC BY 3.0 / OGA-BY 3.0) | <https://opengameart.org/content/samurai-nights> |
| `bgm/ending.ogg` | Generic 2 minute Asian Arrangement | Spring Spring | [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/) (also offered as CC BY-SA 3.0) | <https://opengameart.org/content/generic-2-minute-asian-arrangement> |
| `bgm/victory.ogg` | 10 fanfares (the second fanfare) | Spring Spring | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) (also offered under CC BY / BY-SA / OGA-BY) | <https://opengameart.org/content/10-fanfares> |
| `bgm/defeat.ogg` | Death of a Ninja (Game Over) | Joth | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) | <https://opengameart.org/content/death-of-a-ninja-game-over> |

**Attribution (CC BY):** "Views From Atop the Jade Kings Throne" by Hitctrl, "Samurai Nights" by
Majadroid (<https://www.majadroid.com>) and "Generic 2 minute Asian Arrangement" by Spring Spring,
from OpenGameArt.org, licensed under the licences linked in the table. **Changes were made** as
described at the top of this section. The CC0 tracks need no attribution; we give it gladly.

### Galmuri

* **Author:** Lee Minseo (quiple) — <https://github.com/quiple/galmuri>
* **Licence:** [SIL Open Font License 1.1](https://openfontlicense.org/) (no Reserved Font Name); the
  full licence text ships as `data/base/fonts/OFL.txt`
* **Source:** <https://github.com/quiple/galmuri/releases/download/v2.40.4/Galmuri-v2.40.4.zip>
  (SHA-256 `c8b3d9861a62ae73c8b1178091401cd79994812437ef386413f6dd54856e60e7`)
* **Used in:** `fonts/Galmuri11.ttf`, `fonts/Galmuri9.ttf` — **modified versions**, see below

### Fusion Pixel Font

* **Author:** TakWolf — <https://github.com/TakWolf/fusion-pixel-font>
* **Licence:** [SIL Open Font License 1.1](https://openfontlicense.org/) (its own OFL names no Reserved
  Font Name). Fusion Pixel is itself assembled from Ark Pixel (OFL), Cubic 11 (OFL, with the M+ /
  JF Dot notices) and Boutique Bitmap 9x9 (OFL); all these licence texts ship as
  `data/base/fonts/OFL-FusionPixel.txt`.
* **Source:** release 2026.09.01,
  <https://github.com/TakWolf/fusion-pixel-font/releases/download/2026.09.01/fusion-pixel-font-12px-proportional-ttf.woff2-v2026.09.01.zip>
  (SHA-256 `c3e2c4cadac184a5b8e3e2e48e428c5740397db76f80b5879ae8720ad6db6b0a`) and
  <https://github.com/TakWolf/fusion-pixel-font/releases/download/2026.09.01/fusion-pixel-font-10px-proportional-ttf.woff2-v2026.09.01.zip>
  (SHA-256 `8cc700b05fcf9a8639a60e6287db973e4d1d48864f2cc3cbc77d0542419ee269`)
* **Used in:** the Hanja added to `fonts/Galmuri11.ttf` (from the 12 px Korean build) and
  `fonts/Galmuri9.ttf` (from the 10 px Korean build)

**Modification of the fonts:** Galmuri lacks some Traditional Chinese characters of the pack's text
(officer names such as 荀彧, 龐統, 張郃, 許褚, 吳蘭, 蔣琬, names of later chapters such as 李傕, 郭汜,
貂蟬, 昌豨, and a few words of the item texts). `tools/assets/build_fonts.py` copies exactly
those glyphs, unscaled and moved onto Galmuri's Hanja grid, from Fusion Pixel Font into Galmuri. 豨,
which Fusion Pixel's 10 px font lacks, is composed for Galmuri9 from Galmuri9's own 豬 and 稀 (the
豕 and 希 halves). No other glyph, metric or table of Galmuri is changed. Neither licence reserves a font name, so the
files keep the names the game loads (`Galmuri11.ttf`, `Galmuri9.ttf`), but as Modified Versions under
the OFL they are renamed inside the font to **Galmuri11 ER** and **Galmuri9 ER**; their copyright and
description records name both sources. They are distributed under the SIL Open Font License 1.1.

### Noto Serif KR

* **Author:** Adobe, for the Noto CJK fonts (the font's copyright record: © 2017-2024 Adobe,
  <http://www.adobe.com/>) — <https://github.com/notofonts/noto-cjk>
* **Licence:** [SIL Open Font License 1.1](https://openfontlicense.org/); the full licence text ships as
  `data/base/fonts/OFL-NotoCJK.txt`
* **Used in:** `fonts/remaster.otf` — Noto Serif KR SemiBold, version 2.003, extended with the outlines
  and metrics for 顏, 禕 and 淩 from Noto Serif CJK KR SemiBold 2.003 for officer names.

### Yuji Boku

* **Author:** The Yuji Project Authors — <https://github.com/Kinutafontfactory/Yuji>
* **Licence:** [SIL Open Font License 1.1](https://openfontlicense.org/); the full text is in
  `tools/duel/card/fonts/YujiBoku-OFL.md`
* **Used in:** the hanja of the duel's opening card, `gfx/remaster/card/signs/`. Ten signs the font lacks are put
  together from its own strokes (`tools/duel/card/signs.py`). The Korean and the digits there are Noto Serif KR
  Bold 2.003 (`tools/duel/card/fonts/NotoSerifKR-OFL.md`). The repository holds both fonts cut down to these signs.

## Art made for this project

The following project artwork is dedicated to the public domain under CC0 1.0: the fallback portrait `gfx/portraits/_unknown.png` (`tools/assets/build_portraits.py`) and
`gfx/bg/black.png`, and the application icon (`crates/hero-game/icon/`, drawn by
`tools/assets/build_icon.py`: the web page's banner favicon as pixel art).

The classic portraits in `assets/portraits/classic/` (240 slots: WebP files, `mapping.csv` and importable
`.shinfaces` sets) are kept apart from `data/`, and the game does not bundle them. They are not for
redistribution. `mapping.csv` gives the origin of each slot:

* `generated` (45 slots, also in `classic-45.shinfaces`): painted for this project with OpenAI image models
  (gpt-image on fal.ai, and Codex) from the original's pixel portraits of the same slots, with portraits of the
  `supplied` set as style references;
* `supplied` (195 slots): pictures from the owner's collection, not made for this project. They appear to be
  officer portraits from KOEI / KOEI TECMO's Three Kingdoms games. No licence is known, none of this repository's
  licences covers them, and they must not be redistributed or shipped.

The dot portraits in `assets/portraits/dot-a/` (240 slots: 128x160 PNG files and two importable `.shinfaces` sets,
one of them reduced to 32 colours) were made for this project with an image model from the `remaster_a` portraits and
fitted to a pixel grid. They are also kept apart from `data/`, are not bundled.

The remaster view's ink-brush weather art — the emblems `gfx/remaster/ui/weather/` and the weather
cells of `gfx/remaster/ui/icons.png` — was generated for this project with an image model on fal.ai
(`tools/assets/weather_emblems.py`, which keeps the prompts). It ships with the base pack
like the rest of `gfx/remaster/`. The remaster view's side-panel icons of the walkable towns
(`gfx/remaster/ui/side_icons/`: a bamboo scroll, a helmet, a map and a fan) were generated the same way
for this project, with OpenAI's gpt-image model on fal.ai and a weather emblem as the style reference
(`tools/assets/side_icons.py`, which keeps the prompt). The horse cell (`item_horse`) of
`gfx/remaster/ui/icons.png`, Red Hare seen from the side, was generated the same way with four of the sheet's
own cells as the only style reference (`tools/assets/item_horse.py`, which keeps the prompt). So were
its war cart, catapult, war drum and tea cells (`item_cart`, `item_catapult`, `item_drum`, `item_tea`;
`tools/assets/item_icons_more.py`, which keeps the prompts).

The remaster title painting `gfx/remaster/ui/title.webp` (the three sworn brothers, Liu Bei, Guan Yu
and Zhang Fei, on horseback on a ridge at sunset looking toward a walled city and two armies) was
generated the same way (`tools/assets/title_brothers.py`, which keeps the prompt), with the earlier
title painting and the brothers' remaster portraits as its only references. The remaster logo
`gfx/remaster/ui/title_logo.png` was edited with OpenAI image generation, with an earlier logo (its 新 seal
painted the same way; that logo and its script have since been removed) and the project's Korean banner
lettering as references. It pairs the gilded 英傑傳 with a smaller brush-lettered 신영걸전.

The remaster view's campaign maps `gfx/remaster/scenes/mmap_00`–`03.webp` were generated the same way
(`tools/assets/campaign_maps.py`, which keeps the prompts) and upscaled with fal's SeedVR upscaler, like the battle
maps `gfx/remaster/maps/`: the original game's campaign map pictures were the model's layout and the battle map
`hexz_00` its style reference. They are derived from the original's maps.
Their tiled versions at twice that size, `gfx/remaster/scenes/mmap_00`–`03/`, were made from those plates alone with
fal's Clarity upscaler at low creativity, keeping only the model's fine detail over the plates' own shapes
(`tools/assets/map_detail.py`, which keeps the prompt); no picture of the original was model input.

The door exit of the remaster room `gfx/remaster/scenes/pmap_10.webp` (a stone landing with steps and a blue mat) was repainted the same way, by one masked edit (`tools/assets/room_exits.py`, which keeps the prompt), with the original's exit sprite as its layout; the same threshold was then pasted by code into `pmap_11`, `13`, `18`, `19` and `21`. Like the rooms, it is derived from the original's pictures.

The council halls' drum stools (`pmap_02`, `03`, `17`) and one stool of `pmap_13` were made smaller or moved by code only. The assembly halls `pmap_08` and `pmap_09` were re-laid-out with the original's long benches by one masked edit each, with the original's picture of the same place as the layout guide inside the edited zone (`tools/assets/room_halls.py`, which keeps the prompt). Like the rooms, they are derived from the original's pictures.

The raised drawbridges of the remaster battle maps `gfx/remaster/maps/hexz_14.webp` (신도) and `hexz_49.webp` (완),
a plank deck standing upright on the castle bank on its chains over open water, were repainted with the image tool of
OpenAI's Codex CLI (gpt-image, ChatGPT subscription; `tools/assets/battle_plates.py` repairs `hexz_14_drawbridge` and
`hexz_49_drawbridge`, which keep the prompt), with the plate's own crop as the picture to keep, the same crop with the
lowered bridge's cell pictures for the deck, and the original's map crop as a layout reference only, and blended in
over the moat cells of the bridge and the bottom of the cells above only. Like the battle maps, they are derived from
the original's maps.

The sick old man asleep in the bed of the remaster room `gfx/remaster/scenes/pmap_22.webp` (the deathbed room of
Tao Qian, Cao Cao and Liu Bei) was painted back into that plate the same way (`tools/assets/room_plates.py`, which
keeps the prompt), with the plate itself and the original's room picture as the layout reference, and blended in
inside the bed only. It is derived from the original's picture.
The wine ewer and dish of green plums on the table of the garden plate `gfx/remaster/scenes/pmap_12.webp` were
painted in the same way (`room_plates.py` repair `pmap_12_wine`), blended in over the table top only.
Zhuge Liang asleep over the desk of the remaster room `gfx/remaster/scenes/pmap_20.webp` (his study, where Liu Bei
waits on the third visit), with the stool he sits on, was painted with the image tool of OpenAI's Codex CLI
(gpt-image, ChatGPT subscription; `room_plates.py` repair `pmap_20_sleeper`, which keeps the prompt), with the
plate, the original's room picture as the layout reference, his remaster story figure (`figures/03.png`) for his
clothes and a still of the room for scale, and kept inside his own outline only. It is derived from the original's
picture. The round stool at the same desk's end in `pmap_21.webp` is the
repaint's own (an earlier masked edit had taken it out; the plate is back to the pixels from before it).

The remaster story figures of Zhao Yun, Ma Chao, Guan Ping, Liu Feng, Ling Tong, Sun Quan and Liu Qi
(`gfx/remaster/figures/p53.png`, `p189`, `p127`, `p116`, `p166`, `p141`, `p114`) and the repainted remaster
figure sheets `00`, `01`, `02`, `03`, `04`, `06`, `07`, `14` and `16` (Liu Bei, Guan Yu, Zhang Fei, Zhuge Liang,
Cao Cao, Zhou Yu, Lu Bu, three officials, Emperor Xian) were generated the same way
(`tools/assets/figure_likeness.py`, which keeps the prompts), each with the project's earlier remaster figure
sheet (for the poses and style) and the officer's remaster portrait as its only references.
The seated frames of Liu Bei and Cao Cao in the garden (`gfx/remaster/figures/00_seated_wine.png`,
`04_seated_wine.png`) and the rooms' seated frames of 24 sheets (`gfx/remaster/figures/<sheet>_seated.png`) were
generated the same way (`tools/assets/figure_seated.py`, which keeps the prompts), each with the figure's own remaster
sheet as the only reference.

The idle companions of the remaster story figures (`gfx/remaster/figures/<key>_idle.png`, for all 36 sheets: the
standing poses with the weight on the other foot) were generated the same way, with OpenAI's gpt-image model on
fal.ai and cut out with fal's BiRefNet (`tools/assets/figure_idle.py`, which keeps the prompt and the registration),
each with the figure's own remaster sheet and a remaster battle unit sheet's idle rows as its only references.
Above the waist each frame is the figure sheet's own pixels; only the legs and feet are painted.

The walk companions of the remaster story figures (`gfx/remaster/figures/<key>_walk.png`, for all 36 sheets: the
contact poses of a step, both feet down) were generated the same way (`tools/assets/figure_walk.py`, which
keeps the prompt), each with the figure's own remaster sheet and a remaster battle unit sheet's walk rows as its only
references. Above the waist each frame is the figure sheet's own pixels; only the legs and feet are painted.

The remaster story figures on sheets `05`, `08`, `10`–`13`, `15`, `17`, `19`–`26` and `28` received a cloth repaint
with Codex image editing, using each figure's own remaster sheet as the reference. The cloth masks from
`tools/assets/undither.py` bound the edits. The idle and walk companions reuse the main painting.

The remaster view's companions and small map effects (`gfx/remaster/combat/companions.png`: arrows, a stone, notes,
a tiger and a supply cart; `gfx/remaster/combat/mapfx.png`: fire, water, rocks, the three soldiers of the morale and
support effects, crossed swords) were generated the same way (`tools/assets/remaster_companions.py`, which keeps the
prompts), following the painted combat soldiers: the original game's own frames, enlarged, were the model's layout, the
approved map-unit picture its style reference and the project's painted tiger, cart, arrow, rock, fire and water its
look. They are derived from the original's frames.


The remaster view's opening (`gfx/remaster/opening/`: the plates of the sunset, the ridge, the tavern, the peach
garden and Red Cliffs, the figures of every scene, the three brothers riding out and the petals) was generated the same way for this project, with only the project's
own remaster art as the model's references (`tools/assets/remaster_opening.py`, which keeps the prompts). It
holds no logo, credits or text of the original's publisher. The humble Liu Bei figures (`wall_liu_bei`, `oath_liu_bei`,
`tavern_table`, `traveller_liu_bei`) were painted again with his remaster portrait as the face reference (`remaster_opening.py
face`); the plates the camera moves over, and the opening's `*_hd.webp` copies of shared remaster art, were upscaled with
fal's SeedVR upscaler (`remaster_opening.py upscale`); its title shot shows the remaster title painting
(`gfx/remaster/ui/title.webp`, above). The opening's captions are not in the repository:
the converter reads them from the player's own copy (`text/opening_captions.toml` of the original mode's pack).

The remaster view's endings (`gfx/remaster/ending/`: the plain and the two riders, the busts of Kongming, Liu Bei,
Guan Yu and Zhang Fei, the city gate, the dragon disc, the throne hall, the peach garden, the toast, the cups and the
oath at sunset, the stone, the six history pages, the lake and the sky over the peach trees; 29 pictures) were generated
the same way for this project, with only the project's own remaster art (the `remaster_a` portraits, `gfx/remaster/bg/`
and the opening's pictures) as the model's references, never the original's pictures, and upscaled 2x with fal's SeedVR
where the camera moves over them. The two riders (`riders_hd`) were painted again on 2026-12-10 at the owner's request, with the same references and the earlier plate for its layout, so that Liu Bei and Kongming sit in true proportion to their horses. They hold no logo, credits or text: the 劉 and 司馬 on the banners are drawn in the
remaster font by the player. The pieces cut from them (the gate's flag, soldiers and riders, the hall's light pools,
the page's banners) are made by `tools/assets/remaster_ending.py`. The endings' closing shots show the remaster title
painting and the opening's sunset, and the remembered oath reuses the opening's oath tableau. Their captions are not in
the repository: the converter reads them from the player's own `END.EXE` (`text/ending_captions.toml`).

## Sound made or supplied for this project

The remaster view's duel (`docs/ORIGINAL_DATA.md` §4.1.5) has a sound and a piece of music, and the remaster
view has sounds for some of the original's effects, that no third party made; none comes from the pipeline's
pinned sources, so `tools/assets/build.py` does not rebuild them:

* `sfx/remaster/duel_intro.ogg` — the duel's announcement (a wind riser and a reversed gong into a gong
  and drum): synthesized for this project by `tools/assets/duel_intro_sfx.py` (numpy/scipy, seeded
  noise, no samples or recordings); running it again gives the same file.
* `sfx/remaster/gate.ogg`, `catapult.ogg`, `buy.ogg`, `sell.ogg`, `invalid.ogg`, `flood_event.ogg`,
  `fire_event.ogg`, `reinforce.ogg`, `step_wagon.ogg`, `step_cavalry.ogg`, `run.ogg`, `catapult_hit.ogg`,
  `whip.ogg`, `band.ogg`, `bomb.ogg`, `attack_a.ogg`–`attack_d.ogg`, `duel_stand.ogg` and `duel_raise.ogg` —
  the remaster view's sounds for the original's effects the owner chose new sounds for (a wooden gate, the
  catapult's launch and its stone, the shop's coins, a gentle "no", the event's flood and fire, war drums and a
  horn, a wagon's and a canter's steps, a running company, a whip, the war band, a black-powder bomb, four
  weapon blows, the duel's stance and its raised weapon; where each plays is `docs/ASSETS.md`, "The owner's
  picks"): synthesized for this project by `tools/assets/remaster_sfx_gate.py`, `remaster_sfx_catapult.py`,
  `remaster_sfx_moments.py` and `remaster_sfx_duel.py` (numpy/scipy, seeded, no samples or recordings, nothing
  taken from the original's effects); running them again gives the same files.
* `sfx/remaster/beasts.ogg` — tiger roar: a recording supplied by the owner (file
  sondangsirait419-harimau-220046; source to be confirmed, likely Pixabay under the Pixabay Content License).
  Trimmed of its 75 ms lead-in, made mono at 44.1 kHz and -14 LUFS, and encoded by
  `tools/assets/remaster_sfx_recording.py` (the recording is not in the repository).
* `bgm/remaster/duel.ogg` — the duel's music: owner-supplied, generated with an AI music tool, used
  with the owner's permission. Cut to start at its bar near 16 s and run to its end, levelled to -13 LUFS (3 dB over the other remaster music, at the owner's ear) and re-encoded by
  `tools/assets/duel_music_loop.py` (the source file is not in the repository).
* `bgm/remaster/opening_theme.ogg` — the remaster opening's music: owner-supplied, generated with an AI music
  tool, used with the owner's permission. Its trailing silence trimmed, levelled to -13 LUFS under a -1 dBTP
  ceiling with the duel's limiter and re-encoded by `tools/assets/opening_music.py` (the source file is not in
  the repository).
* `bgm/remaster/ending.ogg` and `bgm/remaster/ending_baidi.ogg` — the remaster endings' music (the victory
  endings and the plain ending screen; the Baidi ending): owner-supplied, generated with an AI music tool, used
  with the owner's permission. Trimmed after their own fade-outs, levelled to -13 LUFS under a -1 dBTP ceiling
  with the duel's limiter and re-encoded by `tools/assets/ending_music.py` (the source files are not in the
  repository).
* `bgm/remaster/battle.ogg`, `bgm/remaster/orig_song_17.ogg` and `bgm/remaster/orig_song_19.ogg` — in-game
  music of the remaster set (arrangements of the original's songs 18, 17 and 19): owner-supplied, generated with
  an AI music tool, used with the owner's permission. Trimmed after their own fade-outs (`orig_song_19`: cut to
  one whole pass of the song, so that it loops seamlessly), levelled to -16 LUFS as the set's other in-game
  tracks and re-encoded by `tools/assets/remaster_music.py` (the source files are not in the repository).
