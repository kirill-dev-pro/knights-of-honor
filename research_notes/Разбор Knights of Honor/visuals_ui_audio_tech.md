# Knights of Honor (2004): visuals, UI, audio, engine/data, and the screenshot collection

Scope: the original 2004 game by Black Sea Studios (Sunflowers in the EU, Paradox in NA, Новый Диск in Russia as «Knights of Honor. Рыцари чести»). Knights of Honor II: Sovereign (2022, Unity) is excluded.

Main sources used:
- The official 84-page English manual, which Steam still serves ([PDF](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf), linked from [store.steampowered.com/manual/25830](https://store.steampowered.com/manual/25830)). It annotates every screen.
- [PCGamingWiki](https://www.pcgamingwiki.com/wiki/Knights_of_Honor).
- The [Worthplaying review from 2004](https://worthplaying.com/article/2004/12/11/reviews/21154-pc-review-knights-of-honor/), which has a 40-image gallery.
- MobyGames captions, read from an [archived copy](https://web.archive.org/web/20220919000858/https://www.mobygames.com/game/windows/knights-of-honor/screenshots) because live mobygames.com returns 403.
- The [Russian](https://ru.wikipedia.org/wiki/Knights_of_Honor) and [English](https://en.wikipedia.org/wiki/Knights_of_Honor_(video_game)) Wikipedia articles.

Many visual statements below are my own readings of specific screenshots. Each one cites the image URL it comes from. Hex colours are approximate medians sampled from JPEG/PNG screenshots, not values from the game files.

## 1. Art style and rendering: 2D or 3D, map modes, fog of war, weather, zoom

### Takeaway
The evidence points to a **2D, sprite-based engine using pre-rendered (CG-modelled) art**, not real-time 3D:
- GOG ships the game with a DirectDraw wrapper.
- The graphics are stored as proprietary "RLE" image files.
- A 2004 reviewer said battles are "not fully 3D".
- The battle view is a fixed isometric 3/4 view with a diamond minimap.

The campaign map is a hand-painted-looking terrain with sprite trees, mountains, towns and drifting cloud sprites. A separate **Political View** shows a flat parchment-style map, often drawn tilted in perspective over a black void. Fog of war darkens foreign provinces. Battles have a day/night indicator and night battles exist. I found **no evidence of seasons**.

### Cited Findings
- **Three views.** The game has three views: Strategic View, the "main game view [that] depicts the whole of Europe"; Battle View, which shows "the scenery from a much closer point of view" and appears only when you lead a battle yourself; and Political View, "the combination of a political and economic map of Europe" — [Manual pp. 11-12](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- **Not real-time 3D (reviewer).** "While the graphics in battle mode are not fully 3D, they do well enough to not get a complaint from me." The same review says the game "looks turn-based at first glance" but runs in real time — [Worthplaying, Seth Hall, 11 Dec 2004](https://worthplaying.com/article/2004/12/11/reviews/21154-pc-review-knights-of-honor/)
- **DirectDraw (technical).** The GOG.com release is v1.05 and "Includes GOG.com's custom DirectDraw wrapper" — [PCGamingWiki](https://www.pcgamingwiki.com/wiki/Knights_of_Honor)
- **RLE image files (technical).** A community tool, the "RLE viewer by Elwin Dijck", views, imports and exports the game's graphical RLE files. PakMan by Tempest unpacks the .pak archives into .rle, .ini and .bmp files — [ModDB RLE viewer](https://www.moddb.com/games/knights-of-honor/downloads/rle-viewer-by-elwin-dijck); [ModDB PakMan](https://www.moddb.com/games/knights-of-honor/downloads/pakman-pak-files-extractor-by-tempest). I saw these through search-result summaries; ModDB pages return 403 to direct fetches.
- **Contradicting source.** Russian Wikipedia files the game under "Компьютерные игры с трёхмерной графикой" (games with 3D graphics) — [ru.wikipedia](https://ru.wikipedia.org/wiki/Knights_of_Honor)
- **Russian review on the engine.** Igromania gave 7/10: «Будь у неё хороший движок, мы бы сейчас расточали елей…» ("if it had a good engine, we'd be pouring out praise…") — [Igromania review via ru.wikipedia](http://www.igromania.ru/articles/46953/Knights_of_Honor.htm)
- **Russian review on graphics.** StopGame judged the graphics decent for 2004, with battle scenes "somewhat simplified" but conveying scale and dynamics — [StopGame reviews](https://stopgame.ru/game/knights_of_honor/reviews). This comes from a search summary; I did not read the page myself.
- **Map extent.** The map runs from Ireland to the Caucasus and from Scandinavia to North Africa, divided into provinces. Each province has one city plus rural areas (towns, farms, monasteries, coastal towns) that are placed randomly before each game — [en.wikipedia](https://en.wikipedia.org/wiki/Knights_of_Honor_(video_game))
- **Strategic map contents.** The strategic map shows province borders, cities, villages, monasteries, rivers, forests, mountains and deserts, and the positions of your own, allied, enemy and rebel armies. Battles, plundering and naval battles are marked with crossed swords — [ru.wikipedia](https://ru.wikipedia.org/wiki/Knights_of_Honor)
- **Fog of war (manual).** "Enemy territories are covered by fog of war, which means that you cannot see their armies unless they have crossed your borders" — [Manual p. 17](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- **Fog of war (Russian Wikipedia).** Foreign provinces are shown darker. You see inside them only while your army is there or your spy is installed as governor — [ru.wikipedia](https://ru.wikipedia.org/wiki/Knights_of_Honor)
- **Political View conventions.** A flame icon marks a revolt. Hatching marks a vassal, drawn in the overlord's colour — [ru.wikipedia](https://ru.wikipedia.org/wiki/Knights_of_Honor)
- **Political View filters.** Kingdoms, Relations, Stances, Religion, Units, Province Features & Goods, Buildings, Rebellion Risks. Provinces whose religion differs from the kingdom's are striped — [Manual pp. 23-24](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- **Religion map colours.** Catholic = blue; excommunicated Catholic = grey; Orthodox under Constantinople = pink; independent Orthodox = burgundy; Muslim = green; pagan = orange — [ru.wikipedia](https://ru.wikipedia.org/wiki/Knights_of_Honor)
- **Units map colours.** Green = recruit buildings built; hatched = buildable; light = impossible — [ru.wikipedia](https://ru.wikipedia.org/wiki/Knights_of_Honor)
- **Diplomacy map icons.** Crossed swords = war; dove = peace; coins = trade; two parallel swords = non-aggression; scroll with ribbon = alliance — [ru.wikipedia](https://ru.wikipedia.org/wiki/Knights_of_Honor)
- **Goods filter colours (manual).** Green shading = feature available; blue = goods manufactured; striped blue = could be manufactured; pink = exotic goods imported; green tick = owned — [Manual p. 23](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- **Zoom and view switching.** "The Minimap … can be magnified if needed. It can also be switched between Political and Strategic modes." F10 / Numpad 3 toggles Political and Strategic. Double-clicking a kingdom in Political View jumps to that spot in Strategic View — [Manual pp. 18, 22, 64-65](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- **Tilted political map.** Screenshots show the Political View as a flat map plane tilted in perspective, with black void beyond its edge — [Russian-version screenshot](https://upload.wikimedia.org/wikipedia/ru/7/70/Knights_of_Honor_2.jpg); [MobyGames 90030 preview](https://cdn.mobygames.com/2429bfc8-c255-11ed-ab6b-02420a000194.webp)
- **Weather on the strategic map.** Cloud sprites drift over the strategic map: [Steam screenshot (Constantinople)](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007313.1920x1080.jpg); [Worthplaying 53073](https://worthplaying.com/wpimages/k/n/knightsofhonor/53073.jpg)
- **Day/night in battle.** The Battle View HUD has a "Day/Night" element — [Manual p. 19 callouts](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf). Night battles appear in [Worthplaying 53084](https://worthplaying.com/wpimages/k/n/knightsofhonor/53084.jpg) and [53085](https://worthplaying.com/wpimages/k/n/knightsofhonor/53085.jpg).
- **Battle View look.** Isometric 3/4 view with small soldier sprites. Each squad carries a banner with its kingdom emblem and a small green health tick bar. The minimap is a 45°-rotated diamond in the bottom-right corner — [Steam screenshot, Open Battlefield](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007310.1920x1080.jpg)
- **Battle types.** Open field, siege lifting, town assault, river crossing, and naval battle. Naval battles are auto-resolve only — [ru.wikipedia](https://ru.wikipedia.org/wiki/Knights_of_Honor). Camp assault and fortified camp assault are also listed — [Manual p. 39](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- **Terrain styles.** Seen on the strategic map: green temperate land, dry steppe/desert with oases, and snowy mountain sprites — [Worthplaying 53101](https://worthplaying.com/wpimages/k/n/knightsofhonor/53101.jpg); [53102](https://worthplaying.com/wpimages/k/n/knightsofhonor/53102.jpg)
- **Regional building styles in battle.** Islamic-style fortresses with domes and palms appear in battle maps — [Worthplaying 53083](https://worthplaying.com/wpimages/k/n/knightsofhonor/53083.jpg)
- **Regional town styles.** Muslim towns get distinct buildings such as the Souk — [StopGame user-review screenshot](https://images.stopgame.ru/uploads/users/2024/533263/00270.lRQCTv6.jpg)
- **Unit art.** The manual lists named culture-specific units, for example "Pronoias … Byzantine", "Mameluks", "Varangians", "Teutonic Knights", "Slavonic Axemen" — [Manual pp. 74-81](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- **Squad cards.** Each squad has a painted squad portrait card (for example "Teutonic Knights") in the bottom-left of the battle HUD — [Steam screenshot](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007310.1920x1080.jpg)

### Inferences
- **Rendering.** The engine appears to draw pre-rendered sprites (units, buildings, trees, mountains) over a painted terrain bitmap through DirectDraw. This is consistent with the RLE sprite format, the fixed camera angle and the "not fully 3D" verdict. The tilted Political View may be a cheap perspective warp of a flat bitmap, which DirectDraw can't do natively, so a software or Direct3D path may exist. Treat "pure 2D" as likely, not confirmed.
- **Look and feel to reproduce.** Lush saturated greens, a teal-blue sea, and hand-painted CG towns at a single 3/4 angle on the campaign map. A muted parchment map for politics. Small banner-led squads on large grass fields for battles.
- **Zoom levels.** There are effectively three visual scales: whole-Europe Political View, a zoomable Strategic View, and Battle View. A town is never zoomed into on the campaign map; it opens as a 2D window. I could not confirm whether zooming the mouse wheel out of Strategic View switches automatically into Political View; this is often remembered by players but unverified.

### Gaps
- No primary source (developer interview or postmortem) names the engine or states whether any Direct3D is used. PCGW's API section is empty.
- **Seasons:** I found no description or screenshot of seasonal changes. Assume none unless verified in-game.
- The exact number of Strategic View zoom steps and the camera tilt values are undocumented.

## 2. Screen inventory and UI layout per screen

### Takeaway
The manual documents each screen with callout diagrams. I saved its annotated pages 14, 15, 17, 19, 21, 22 and 25 as images. Together with the MobyGames and Worthplaying captions, this gives a near-complete screen inventory. The **only screens not found** on the web were Preferences/options, the post-game statistics screen, a confirmed loading screen and the save/load dialog.

### Cited Findings

**Main menu** — [MobyGames full-size](https://cdn.mobygames.com/screenshots/16607522-x.png)
- Full-screen painted background: a castle on a cliff above a waterfall at sunset.
- The menu sits on a carved rock tablet with a gargoyle on top: PLAY ALONE / PLAY WITH FRIENDS / LEARN TO PLAY / PREFERENCES / CREDITS / EXIT.
- Bottom-right profile panel: portrait plus title and name ("Knight Riamus"), and three round stone buttons.
- Black Sea Studios, Sunflowers and GameSpy logos; version stamp "1.02.1489".
- Profiles are mandatory: the head icon creates one, the inkwell icon edits it, and the arrow icon lists profiles. You choose a title and a portrait — [Manual pp. 13-14](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- A pre-release build shows a "Choose Your Portrait" grid of 20 portraits and the stamp "Build 1467 26.8.2004" — [Worthplaying 53089](https://worthplaying.com/wpimages/k/n/knightsofhonor/53089.jpg)

**Play Alone menu** — [MobyGames 90027](https://cdn.mobygames.com/screenshots/16607525-x.png)
- A different painted background (a mounted knight with a red banner).
- The same rock tablet: PLAY ON EUROPE / QUICK BATTLE / BACK.
- The manual also lists "Continue Saved Game" — [Manual p. 14](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)

**Kingdom / era selection**
- Callouts: Period; Europe Map (political map of Europe); Kingdom Description; Kingdom list / Map toggle; Difficulty (Easy/Normal/Hard); Pause (pauses the world while you lead battles; off by default); Play; Back — [Manual pp. 14-15](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- Periods: Early Medieval ≈1000 AD, High ≈1200, Late ≈1350 — [Manual p. 9](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- Visuals: a stone-framed screen titled "Medieval Europe" with a parchment map and the selected kingdom filled red. In list mode, three columns of kingdom names each sit next to a heater-shield coat of arms. Below is a description box flanked by the kingdom's shields — [Worthplaying 53099](https://worthplaying.com/wpimages/k/n/knightsofhonor/53099.jpg), [53100](https://worthplaying.com/wpimages/k/n/knightsofhonor/53100.jpg)
- MobyGames caption: "Countries vary depending on the time period. Flags match the real-life flags and information about each country is given" — [MobyGames archive](https://web.archive.org/web/20220919000858/https://www.mobygames.com/game/windows/knights-of-honor/screenshots)

**Strategic View HUD** — [Manual p. 17 annotated](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf); [Steam screenshot](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007311.1920x1080.jpg)
- **Top bar:**
  - Kingdom Power, top-left: a red→green meter from -5 to +5 ([Manual p. 44](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)).
  - Royal Court, centre: nine knight-portrait slots ([Manual p. 24](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)).
  - Kingdom Treasury, top-right: piety, books and gold, with gold income in green, e.g. "1825 (+55)".
- **Left side:** the Log of messages about other kingdoms, which can be enlarged or reduced. Menu button.
- **Right edge:** icons for battles and finished constructions.
- **Bottom-right:** minimap, a Political View button, and six buttons: Royal Dynasty, Royal Library, Kingdom Wealth, Kingdom Advantages, Province Overview, Kingdom Rankings.
- **Bottom centre** (when a town is selected): a stone plaque with the town name and province (e.g. "Exeter (Cornwall)"). Kingdom shields on both sides, resource counters, a food-storage bar ("75/100"), and a note such as "No Marshal is currently deployed in this town."
- Hotkeys: F1 Royal Library, F5 Royal Dynasty, F6 Kingdom Wealth, F7 Advantages, F8 Province Overview, F9 Rankings, F10 Political View — [Manual p. 64](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- The rural-area resource icons (wheat sheaves for farms, etc.) float above villages on the map — [Steam screenshot](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007311.1920x1080.jpg)
- At game start, "the 3 people shown under the town name are people available to recruit into the army" — [MobyGames caption 90029](https://web.archive.org/web/20220919000858/https://www.mobygames.com/game/windows/knights-of-honor/screenshots)

**Royal Court / knight row**
- Nine slots at the top of the Strategic and Political Views. "Different colors represent the knights' different professions": Marshal, Merchant, Cleric, Landlord, Builder, Spy.
- Knight state icons appear under a portrait. Up to five stars show experience.
- Clicking an empty slot lets you promote a knight or assign a Prince/King — [Manual pp. 24-25](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)

**Knight / marshal panel**
- The portrait card shows the skill icons (up to 6 skills × 3 levels), an experience-level star, an experience-points bar and a morale bar — [Manual p. 26 callouts](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- Skill tooltips such as "Enforcer" and "Conqueror" are dark teal boxes with per-level text — [Worthplaying 53074](https://worthplaying.com/wpimages/k/n/knightsofhonor/53074.jpg), [53095](https://worthplaying.com/wpimages/k/n/knightsofhonor/53095.jpg)

**Town window**
- **Rules:**
  - "You can only make 18 improvements to your town."
  - Clicking an empty slot shows the available buildings.
  - "Buildings which cannot yet be built are darkened and buildings which cannot be built at all are shown as grey stones."
  - There are three groups: military, civilian, advanced.
  - Source: [Manual p. 45](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- **Layout:** a left stone column titled "Town Improvements". At the top are three province-feature/rural slots with painted thumbnails (fish, reindeer, marble…), then a 3-wide grid of building slots. An "Available Improvements" popup has three tab icons (crossed swords / tools / castle). The tooltip reads "Fletcher (1000 gold, 300 hammers) … Requires: Training Grounds" — [Steam screenshot](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007311.1920x1080.jpg)
- The town interface shows production, revolt risk, governor, garrison and deployed armies — [Manual p. 44](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- A "Happiness in <town>" panel lists modifiers (Kingdom, Dynasty, Royal Wedding…) — [Worthplaying 53075](https://worthplaying.com/wpimages/k/n/knightsofhonor/53075.jpg)

**Building tree UI**
- There is no separate tree screen. Requirements appear in tooltips ("Requires: …", "Upgrade of: …", "Upgradeable to: …") — [Manual pp. 65-73](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf). The Political View Buildings filter shows where each building exists or can be built — [Manual p. 24](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)

**Buy Army window**
- Three sections: Kingdom Special Units / Local Units / Local Special Units, with unit icons and a tooltip giving cost and requirements — [Steam screenshot (Constantinople)](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007313.1920x1080.jpg)

**Royal Family / Royal Dynasty**
- A stone-framed window: King and Queen portraits with 1-3 star ratings in Economy / Diplomacy / Warfare / Espionage / Religion, a "Claim your title" button (for Ultimate Emperor), and Princes and Princesses panels — [Steam screenshot](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007316.1920x1080.jpg); [Manual p. 18](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)

**Political View with kingdom info**
- Bottom panel shows: ruler portrait (click it to open the Audience window), ruler title and name, age, personality, religion, relationship bar, stance icons, kingdom banner (click it to toggle province info), plus economic, rumours and political info buttons and a filter panel — [Manual pp. 21-22](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- The province info variant shows town name, banner, religion, rebellion risk, province name, 0-3 province features, and piety/gold/books/food/workers — [Manual p. 22](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)

**Diplomacy (Audience window)**
- A parchment scroll with both kingdoms' shields at the top corners and proposal lines (offer/demand, tribute, etc.) — [MobyGames 90049](https://cdn.mobygames.com/screenshots/16607651-x.png), [90050](https://cdn.mobygames.com/screenshots/16607654-x.png); [Worthplaying 53067](https://worthplaying.com/wpimages/k/n/knightsofhonor/53067.jpg)
- Incoming requests show the foreign ruler's portrait on parchment — [MobyGames 90048 preview](https://cdn.mobygames.com/c32ba162-bf22-11ed-9c42-02420a000140.webp)

**Trade**
- I found no separate trade window. Trade agreements are concluded through the Audience window, Merchants are assigned to trade routes, and goods are shown in the Kingdom Advantages and Political filters — [Manual pp. 46-52](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)

**Kingdom Wealth**
- Tabs for Economy, Piety and Books.
- The Economy tab is a parchment ledger, "Balance of <kingdom>": Total Income (tax, town tributes, trade routes, vassal tributes, king bonuses, religion %, kingdom power) against Total Expenditures (marshals', spies', clerics', land lords', builders' wages, exotic goods, vassal tributes, inflation), plus Total Balance and War Tax — [Manual p. 43 image](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- The Piety tab has a Catholic or Muslim emblem depending on religion — [Worthplaying 53076](https://worthplaying.com/wpimages/k/n/knightsofhonor/53076.jpg), [53091](https://worthplaying.com/wpimages/k/n/knightsofhonor/53091.jpg)

**Kingdom Advantages**
- Ten painted cards, for example Grand Cathedral. Each has small trade- and exotic-goods icons underneath. Advantages you don't own are shown as silhouettes and turn fully coloured once gained — [Manual p. 46](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf); [Worthplaying 53079](https://worthplaying.com/wpimages/k/n/knightsofhonor/53079.jpg)

**Kingdom Rankings and Province Overview**
- Rankings cover power, size, military, economy, trade, happiness, respect and hate — [Manual p. 18](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- The rankings window is a grey-parchment list with kingdom shields — [Steam screenshot](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007312.1920x1080.jpg)

**Event and notification parchments**
- Pop-up scrolls with sepia ink illustrations and a red wax seal. Examples: "The Wealthiest Ruler"; "Assault of Ulster" with the choice "Assault" (auto-resolve) or "I'll Lead" (Battle View); "Scotland can be reunited"; "Victory!" over rebels; "Spy Caught!" — [MobyGames captions](https://web.archive.org/web/20220919000858/https://www.mobygames.com/game/windows/knights-of-honor/screenshots); [Worthplaying 53093](https://worthplaying.com/wpimages/k/n/knightsofhonor/53093.jpg)

**Royal Library (online help)**
- A window with a painted book, "Table of Contents: How to..?, What is..?, Most Frequently Asked Questions, References" — [Manual p. 18](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)

**Battle View HUD** — [Manual pp. 19-20](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf); [Steam screenshot](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007310.1920x1080.jpg)
- **Top:**
  - Marshal portraits in round medallions at both corners, with expandable skill lists.
  - Army Morale segmented green bars with troop numbers.
  - Each side's kingdom shield.
  - A centre stone plaque with battle info, e.g. "Open Battlefield (winning slightly)".
  - Battle Bonus.
- **Bottom-left:** squad portrait card with experience stars, morale and a stamina/arrows/men bar.
- **Bottom row:** formation command icons (Wedge, Square, Line, Widen, Narrow, Turn), command icons (attack, move, run, charge, shoot, camp) and special commands (Stand Ground, Hold Fire).
- **Squad icon strip:** icons disappear when a squad dies.
- **Bottom-right:** information filters (Experience F5, Stamina F6, Arrows F7, Men F8, Morale F9), the Day/Night medallion and the diamond minimap. "PAUSED" is shown top-right.
- During a battle you can leave the view but cannot return to it — [Manual p. 19](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)

**Siege / town assault**
- The plaque reads "Assault of <town>". You see stone curtain walls, towers, gatehouses with oil cauldrons, catapults, trebuchets and ballista towers. Town Guards spawn automatically — [Steam screenshot](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007306.1920x1080.jpg); [Manual p. 81](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- MobyGames' sequence: "First crush the walls... then use long range artillery... and in the last step hunt down the remaining opponent forces" — [MobyGames archive](https://web.archive.org/web/20220919000858/https://www.mobygames.com/game/windows/knights-of-honor/screenshots)

**Battle outcome screens**
- Letterboxed full-width painted illustrations with blackletter captions. "Victory!" shows a mounted knight with a red banner: "Sire, our troops conquered by a surprise assault the town of Bari from Athens!" "Defeat!" shows a sepia/orange old man with a staff over a battlefield ("The battle is lost… Would you try again, your Majesty?"). A "Continue..." button sits below — [Steam victory](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007308.1920x1080.jpg); [Worthplaying defeat](https://worthplaying.com/wpimages/k/n/knightsofhonor/53098.jpg)
- "When you win or lose the battle, you will be presented with an Outcome Screen" — [Manual p. 19](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)

**End game**
- "If anyone tries to become the emperor over all of Europe, a vote takes place among the major countries. A 2/3 vote is needed." The screen, "The Ultimate Emperor of Europe", is a throne-room painting with a red throne, candidate portraits with vote counts and electors' portraits — [MobyGames caption and preview 90043](https://cdn.mobygames.com/0f7b8f16-c255-11ed-ab6b-02420a000194.webp)
- Losing or retiring leads to a "Statistics Screen" — [Manual p. 11](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)

**Quick Battle and multiplayer setup**
- Game type carousel with a painted preview, attacker/defender choice, "Banner and Colour" shield, description parchment, Play and Back — [Manual p. 15](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- Multiplayer has Team Colour, Banner, Purchase Units and Ready buttons, and modes including "King of Towers" — [Manual index and pp. 58-62](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- LAN for up to 6 players; GameSpy for matchmaking — [PCGamingWiki](https://www.pcgamingwiki.com/wiki/Knights_of_Honor)

**Preferences**
- Settings for performance, volume for "sound FX, music and speech", and the autosave interval — [Manual p. 16](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- This conflicts with PCGW, which says there are only two sliders, "Music" and "Sound/Voices" — [PCGamingWiki](https://www.pcgamingwiki.com/wiki/Knights_of_Honor)

**Russian UI terms**
- Read from Russian-version screenshots: Kingdom Power = «Сила державы»; Royal Court of X = «Придворные рыцари X»; Kingdom Treasury = «Сокровищница»; a siege plaque reads «Штурм в Ленстере (равные силы)» ("assault at Leinster (even forces)") — [StopGame review image](https://images.stopgame.ru/uploads/users/2024/533263/00268.beHPJ9W.jpg); [ru.wikipedia image](https://upload.wikimedia.org/wikipedia/ru/7/70/Knights_of_Honor_2.jpg)

### Inferences
- **One screen skeleton.** The UI hangs on a single persistent frame: a stone top bar with three gold plaques (Power, Court, Treasury) and a stone bottom bar. All management windows open as modal stone or parchment panels over the live map, which keeps running unless paused. Reproducing that frame gets most of the look.
- **Two window families.**
  - *Stone (granite-grey) windows* for systems and management: town, royal family, buy army, rankings.
  - *Parchment scrolls* for narrative or diplomatic content: audience, events, kingdom advantages, piety, balance sheet.

### Gaps
- No web screenshots of the Preferences screen, the save/load dialog, the end-of-game Statistics screen, or a confirmed loading screen. The knight-and-king-over-map key art might be the loading screen, but this is unverified: [StopGame image](https://images.stopgame.ru/uploads/users/2024/533263/00265.F64LPbL.jpg).
- No screenshot of a naval battle. Naval battles are auto-resolved, per ru.wikipedia.

## 3. Fonts, colour palette, ornament style, heraldry, portraits, icons

### Takeaway
- **Palette:** cool green-grey granite UI chrome (≈#586261), gold/bronze title plaques (≈#958961–#cebc8b), dark translucent teal tooltips (≈#0e3c42), warm parchment (≈#bfac8c), a saturated green campaign map (≈#50683f–#658c4e) and a teal sea (≈#0e6e85).
- **Typography:** italic calligraphic serif for window titles and parchment, blackletter for outcome screens, engraved serif capitals on the main menu, and a plain sans for numbers and tooltips.
- **Heraldry:** fixed, historically based kingdom coats of arms on heater shields, not procedurally generated.
- **Portraits:** painted busts.

### Cited Findings
- **Sampled colours,** approximate medians from [Steam screenshot 0000007311](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007311.1920x1080.jpg):

  | Element | Median | Range or note |
  |---|---|---|
  | Stone frame, top bar | #586261 | quantised #515b5a / #5f6867 / highlights #848984 |
  | Dark stone side panel | #354343 | |
  | Light stone title plaque ("Available Improvements") | #828b8c | highlight #b0b6b7 |
  | Gold label plaques ("Kingdom Power", "Royal Court of England") | #958961 to #9f8f69 | highlights #c3b285 to #cebc8b |
  | Tooltip box | #063945 | #0e3c42 / #0a353e |
  | Kingdom-power bar | red #b03425 → green #66ba48 | |
  | Strategic sea | #047489 | #0e6e85, shallows #378a88 |
  | Grassland / forest | #425a3c to #658c4e | |
  | Red England shield | #7e4c49 | shadow #45241e |

- **More sampled colours:**
  - Parchment, Audience window: median #bfac8c, range #b8a485–#d6c5a6 — [Worthplaying 53067](https://worthplaying.com/wpimages/k/n/knightsofhonor/53067.jpg)
  - Kingdom Rankings window: greyer parchment #b5a996 — [Steam 0000007312](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007312.1920x1080.jpg)
  - Political map: sea #307f81 / #2d6f6f; land pastels #bca77c, #c4bf89, #9aa589; border shadow #0d302f — [Steam 0000007314](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007314.1920x1080.jpg)
  - Battle grass: #577647, range #517041–#6f8d5c. Battle bottom panel: #45514f — [Steam 0000007310](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007310.1920x1080.jpg)
  - Defeat illustration: burnt orange/sepia #a76f46, #e4ac74, #4c2f19 — [Worthplaying 53098](https://worthplaying.com/wpimages/k/n/knightsofhonor/53098.jpg)
- **Typography seen in screenshots.**
  - Window titles ("Town Improvements", "Available Improvements", "The Royal Family") are italic calligraphic serif on light stone plaques.
  - Top-bar labels are a small bold sans on gold plaques.
  - Tooltips use a bold sans header and italic sans body in white/cream on dark teal.
  - The town-name plaque uses blackletter-style capitals ("Exeter").
  - Source: [Steam 0000007311](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007311.1920x1080.jpg)
  - Victory and Defeat captions and "PAUSED" use a blackletter/Fraktur face — [Steam 0000007308](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007308.1920x1080.jpg); [Steam 0000007310](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007310.1920x1080.jpg)
  - Main-menu items are engraved serif capitals with an uncial/Lombardic flavour, dark on the sandstone tablet — [MobyGames main menu](https://cdn.mobygames.com/screenshots/16607522-x.png)
  - Parchment text is dark-brown italic script — [Manual p. 43 image](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- **Ornament.** Bevelled carved granite frames with Celtic-knot corner pieces on window titles. Round stone medallion buttons. The top bar has scalloped carved edges. Ivy and gargoyle stone on the main menu. Parchment scrolls with torn edges and red wax seals — [Steam 0000007311](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007311.1920x1080.jpg); [MobyGames main menu](https://cdn.mobygames.com/screenshots/16607522-x.png); [MobyGames 90035 preview](https://cdn.mobygames.com/09ae154a-c255-11ed-ab6b-02420a000194.webp)
- **Logo.** Ornamental gold/bronze lettering "Knights of HonoR" with oversized swash initials — [Worthplaying logo](https://worthplaying.com/wpimages/k/n/knightsofhonor/53104.jpg)
- **Box art (EU Sunflowers edition).** A knight in a nasal helmet with a sword, in front of a burning castle — [Worthplaying 53105](https://worthplaying.com/wpimages/k/n/knightsofhonor/53105.jpg)
- **Heraldry.**
  - Kingdom-selection list shows a heater-shaped shield for each kingdom, e.g. the three lions of England, Scotland's saltire, a crescent for Muslim states — [Worthplaying 53100](https://worthplaying.com/wpimages/k/n/knightsofhonor/53100.jpg); [Steam 0000007310](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007310.1920x1080.jpg)
  - MobyGames: "Flags match the real-life flags" — [MobyGames archive](https://web.archive.org/web/20220919000858/https://www.mobygames.com/game/windows/knights-of-honor/screenshots)
  - Vassals are hatched in the overlord's colour — [ru.wikipedia](https://ru.wikipedia.org/wiki/Knights_of_Honor)
  - Battle squads carry swallow-tailed banners with the kingdom emblem — [Steam 0000007310](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007310.1920x1080.jpg)
  - Multiplayer and quick battle use a "Banner and Colour" / "Team Colour" setting — [Manual p. 15](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- **Portraits.** Painted 3/4-view busts for kings, queens, princes and knights in Royal Court slots and windows — [Steam 0000007316](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007316.1920x1080.jpg). Profiles choose from about 20 portraits — [Worthplaying 53089](https://worthplaying.com/wpimages/k/n/knightsofhonor/53089.jpg). Empty court slots show a grey stone helmet relief — [Steam 0000007311](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/25830/0000007311.1920x1080.jpg)
- **Building icons.** Small painted renders of each building, and the community points to `images\screens\PlayWnd\economy\icons\buildings` — [CivFanatics KCKultimateKoH](https://forums.civfanatics.com/threads/kckultimatekoh.367261/)

### Inferences
- Coats of arms appear to be fixed per-kingdom bitmaps: 100+ kingdoms, each matching history. Renaming or reuniting a kingdom ("Scotland can be reunited") probably swaps to another predefined identity rather than generating new arms. This is unverified.
- The dominant contrast is warm (parchment, gold, grass) against cool (grey-green stone, teal sea and tooltips). A reproduction should keep the UI chrome desaturated and cool so that the warm painted art pops.

### Gaps
- No source names the actual typefaces. The identifications above are visual guesses.
- Exact UI asset colours would need the game's .rle/.bmp assets extracted with PakMan/RLE Viewer.

## 4. Music, sound effects, voice, cinematics

### Takeaway
- **Score:** composed by Borislav "Glorian" Slavov, his professional debut. It is cinematic orchestral (samples plus live strings and winds) mixed with medieval folk and world-music colour (recorder and harpsichord, Persian "Desert Flavours", panflutes). It was released as a promotional OST on 1 Oct 2004.
- **Sound effects:** by Slavov and lead designer Vesselin Handjiev.
- **Voices:** English voices by Outsource Media London; knights have voice sets by profession.
- **Intro:** pre-rendered CG by Virgin Lands Animated Pictures, played with Bink.

### Cited Findings
- **Composer and SFX credits.** "Sound Effects: Borislav Slavov, Vesselin Handjiev; Original Sound Tracks: Borislav 'Glorian' Slavov" — [Manual credits p. 82](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- **First game.** Knights of Honor was the first commercial title Slavov composed for — [en.wikipedia Borislav Slavov](https://en.wikipedia.org/wiki/Borislav_Slavov)
- **How he got the job.** "Ethnic/medieval music is my specialty and I immediately took the chance and applied with couple of compositions"; "The CEO of the company liked my work and offered me the position"
- **Production.** "professional orchestral libraries mixed with live recorded instruments", including "violin, viola, cello, flutes, and all kind of stringed instruments", all on PC
- **SFX brief.** "Knights of Honor required more traditional sound effects like swords clashing and arrow swishes"
- Source for the last three: [Square Enix Music interview, Aug 2010](https://www.squareenixmusic.com/features/interviews/borislavslavov.shtml)
- **OST release.** "Knights of Honor Original Soundtrack", Black Sea Studios, 1 Oct 2004. Slavov "released the score to the game for promotional purposes" — [VGMO review](https://vgmonline.net/knightsofhonor/)
- **Named tracks:** Sword & Faith; Lost Battle (New Beginning); Bard's Tale; Castle Dance ("recorder performance against harpsichord continuo"); Handful of Sorrow; Echo in Eternity ("exotic panflutes and rustic guitars"); Desert Flavours ("the tonalities and instruments of Persia"); Pride of Pain ("string riffs with anthemic brass", about 4 minutes); First Battle ("cheerful"); Vulture's Lair ("suspenseful"); March of Honor ("a rousing march") — [VGMO review](https://vgmonline.net/knightsofhonor/)
- **Overall style.** The score "blends aspects of cinematic tradition with world music elements" — [VGMO](https://vgmonline.net/knightsofhonor/)
- **Fan uploads.** YouTube uploads of "Crusade" and "March of Honor", credited to Glorian/Slavov — [YouTube Crusade](https://www.youtube.com/watch?v=EowWuNkj638); [YouTube March of Honor](https://www.youtube.com/watch?v=9HXXMyG5MkQ). Titles only, from search results.
- **Reviewer on music and voices.**
  - "The music is excellent, very fitting with the theme and not grating or annoying."
  - "Your knights have voice sets based on their occupation."
  - Some voices have "powerful, rich quality"; others are "curious, high pitched … rather comedic."
  - "The opening cinematic presents some wonderful visuals and introduces a sampling of some very impressive music."
  - Source: [Worthplaying](https://worthplaying.com/article/2004/12/11/reviews/21154-pc-review-knights-of-honor/)
- **English voices.** English voice-overs by Outsource Media London. Voices: Tim Bentink, John Bull, Ben Cowan, Bob Golding, Damien Goodwin, Dave John, Laurence Kennedy, Lindsey Mack, Peter Marinker, Francis Middleditch, Vince Nicols, Stephen Perring, Chris Rowe, Sam Taldeker, Paul Thornley, Daniel Wilson, Andrew Wincott — [Manual credits](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- **German voices.** German voice-overs by 4-Real Intermedia GmbH — [Manual credits](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- **Intro credit.** "Intro and additional artwork: Virgin Lands - Animated Pictures" (Frank Hessefort, Ralf Hüttinger, Volker Jäcklein, et al.) — [Manual credits](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- **Bink Video.** "USES BINK VIDEO" — [Manual](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf); also "Cutscenes: Bink Video" — [PCGamingWiki](https://www.pcgamingwiki.com/wiki/Knights_of_Honor)
- **Intro stills.** An army marching through a sunlit valley; a castle landscape; an archers' volley. Letterboxed photoreal CG — [MobyGames 90024](https://cdn.mobygames.com/screenshots/16607519-knights-of-honor-windows-intro-video-an-army-on-the-march.png); [Worthplaying 53064](https://worthplaying.com/wpimages/k/n/knightsofhonor/53064.jpg), [53065](https://worthplaying.com/wpimages/k/n/knightsofhonor/53065.jpg)
- **Skipping intros.** Replace `packs\intro.pak` and `packs\logos.pak` with blank versions — [PCGamingWiki](https://www.pcgamingwiki.com/wiki/Knights_of_Honor)
- **Voice file path.** Squad confirmation voices live in `voice.pak/Voice/Confirmation/squads` — [CivFanatics](https://forums.civfanatics.com/threads/kckultimatekoh.367261/)
- **Audio options.** No subtitles. Two volume sliders per PCGW; the manual mentions FX, music and speech — [PCGamingWiki](https://www.pcgamingwiki.com/wiki/Knights_of_Honor)

### Inferences
- **Music usage.** Music seems to be organised as calm exploration and court pieces (Bard's Tale, Castle Dance), regional/cultural colour (Desert Flavours for Muslim lands), and battle cues (First Battle, Vulture's Lair, Lost Battle). That the track names map to game states is my inference from the titles and the VGMO notes that they "befit their in-game use".
- **Voice design.** Knight acknowledgement barks are per profession. There appears to be no full narrator beyond event voice lines. How many event lines are voiced is unverified.

### Gaps
- No full official track list or durations. VGMdb (album 33168) returned 403.
- I found no description of ambient soundscapes (birds, crowds, etc.) or the in-game music system (dynamic or not).
- Russian voice cast: I found no evidence of whether Новый Диск dubbed the voices or only translated the text.

## 5. Engine, data files, modding, config and compatibility

### Takeaway
- **Engine:** in-house and unnamed. 32-bit Windows; DirectX 8.1/9; DirectDraw-era rendering; Bink cutscenes; GameSpy multiplayer.
- **Data:** packed into `packs\*.pak` (e.g. intro.pak, logos.pak, texts.pak, voice.pak). The game also reads loose override folders `defs\`, `images\`, `maps\`, `Texts\`, `movies\`, `Voices\`.
- **Data formats:** plain-text and .ini/.in2 tables (units are kept as .xls/.csv-derived .txt), and RLE image files.
- **Config and saves:** `%APPDATA%\Black Sea Studios\Knights of Honor\KoH.in2` and `...\save`.
- **Tools:** PakMan (unpacker), RLE Viewer, MapConverter, and a hidden map editor (`-debug`, then Shift+click Credits).
- **Widescreen:** needs the community HD patch.
- **Linux/Proton:** works ("silver", trending "gold").

### Cited Findings
- **System requirements.** Windows 98SE–XP; minimum DirectX 8.1, a 16 MB card and 1024x768; 32-bit exe only — [PCGamingWiki](https://www.pcgamingwiki.com/wiki/Knights_of_Honor)
- **Requirements (manual).** "16 MB video card, capable of a resolution of 1024x768"; "DirectX 9.x compatible sound card"; and DirectX 9.x installation — [Manual p. 6](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf). Russian Wikipedia lists a 32 MB DirectX 9.0 video card — [ru.wikipedia](https://ru.wikipedia.org/wiki/Knights_of_Honor)
- **Middleware.** Bink Video (cutscenes) and GameSpy (multiplayer) — [PCGamingWiki](https://www.pcgamingwiki.com/wiki/Knights_of_Honor). The installer offers to install GameSpy Arcade — [Manual p. 8](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf)
- **Engine name.** None is given; PCGW's "engines" field is empty — [PCGamingWiki](https://www.pcgamingwiki.com/wiki/Knights_of_Honor)
- **Lead programmer.** Panayot Yanazov. Lead artist: Rossen Manchev. Lead designer: Vesselin Handjiev — [Manual credits](https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/25830/manuals/manual_english.pdf); [en.wikipedia](https://en.wikipedia.org/wiki/Knights_of_Honor_(video_game))
- **Versions and DRM.** Latest official patch is 1.05; the retail SecuROM disc check was removed in 1.05. The Steam version ships 1.03, and patching it to 1.05 needs a registry key `HKLM\Software\(WOW6432Node)\Black Sea Studios\Knights of Honor\InstallDir`. GOG ships 1.05 with a DirectDraw wrapper — [PCGamingWiki](https://www.pcgamingwiki.com/wiki/Knights_of_Honor); [Steam guide 321846032](https://steamcommunity.com/sharedfiles/filedetails/?id=321846032)
- **Patch 1.05 date.** 26 January 2007 — [ru.wikipedia](https://ru.wikipedia.org/wiki/Knights_of_Honor)
- **Config and saves.** Config: `%APPDATA%\Black Sea Studios\Knights of Honor`. Saves: `...\save`. Set resolution in `KoH.in2` via `width`/`height`; set windowed mode with `fullscreen=0` — [PCGamingWiki](https://www.pcgamingwiki.com/wiki/Knights_of_Honor)
- **KoH.in2 keys** posted by users: `fullscreen`, `mode`, `width`, `height`, `freq`. Example: `fullscreen = 0`, `mode = 105`, `width = 1024`, `height = 768`, `freq = 75` (Nostrapi, 9 Jun 2021).
- **The game overwrites KoH.in2** on start (NASCAR, 8 Feb 2018). True 1920x1080 needs the HD patch (GrafLaudan, 2018). The HD mod crashes if the last two checkboxes in settings are enabled (GrafLaudan, 7 Jan 2020).
- Source for the two lines above: [Steam discussion](https://steamcommunity.com/app/25830/discussions/0/490121928355814161)
- **Widescreen.** WSGF grade: widescreen "unsupported"; resolution "hackable". The HD Patch (needs 1.05) supports 1920x1080, 1680x1050 and 1366x768 — [PCGamingWiki](https://www.pcgamingwiki.com/wiki/Knights_of_Honor); [ModDB HD patch download](https://www.moddb.com/mods/knights-of-honor-ultimate-mod/downloads/hd-patch-only-310-full-hd-frende)
- **HD patch credits.** n64gamer & Menssie. 16:9 / new-GPU support and the "Ultimate Edition - HD Patch & Overhaul (EN/FR/DE)" are credited to Gazatus — [ModDB Ultimate mod](https://www.moddb.com/mods/knights-of-honor-ultimate-mod); [ModDB news](https://www.moddb.com/news/full-hd-widescreen-mode). This is from search-result summaries; ModDB blocks direct fetches.
- **Wikipedia on modding.** Most mod content was lost when the Sunflowers/Black Sea Studios sites closed. The Ultimate Edition HD mod adds Full HD and 1366x768 — [en.wikipedia](https://en.wikipedia.org/wiki/Knights_of_Honor_(video_game))
- **Folder layout (community evidence):**
  - Mods install `defs, images, maps, movies & Voices` folders.
  - Texts are packed in `packs\texts.pak` (back it up as `texts.pak.bak`).
  - Quests are in `defs\Quests` (37 quests).
  - Unit data is in `defs\Units\Military\Units.txt` and `maps\europe\map\TrainUnits.txt` (their ".xls & csv" sources).
  - Economy files: `economy\ai_build.in2`, `buildings.in2`, `town templates.ini`.
  - Building text: `Texts/economy/buildings.ini`.
  - Building icons: `images\screens\PlayWnd\economy\icons\buildings`.
  - Source: [CivFanatics KCKultimateKoH, 2010](https://forums.civfanatics.com/threads/kckultimatekoh.367261/)
- **Pack format (single forum author's claim).** "LZX compressed cabs for defs, and Texts can be read and be run outside of the pack folder". Packs contain data only and "no scripting language". Cheats such as `bsnorebels` and `bskinti` — [CivFanatics](https://forums.civfanatics.com/threads/kckultimatekoh.367261/)
- **Units spreadsheet.** A Steam user edits `steamapps\common\Knights of Honor\defs\Units\Military\Units.xls` (squad size column) — [Steam discussion "Military Overhaul"](https://steamcommunity.com/app/25830/discussions/0/2941371547487363930/). This comes via a search summary.
- **Mod install convention.** Copy the `defs`, `images` and `Texts` folders into the game directory; back them up before applying the HD patch — [ModDB Dusk of Glory](https://www.moddb.com/news/dusk-of-glory-released); [ModDB Economy Expansion mod](https://www.moddb.com/mods/economy-expansion-mod)
- **Modding tools.** PakMan (.pak extractor, by Tempest); RLE viewer (Elwin Dijck); MapConverter (PNG to KoH map, Java, by Mefistofeles). ModDB calls these the three best-known tools — [ModDB tags](https://www.moddb.com/tags/knights-of-honor); [ModDB PakMan](https://www.moddb.com/games/knights-of-honor/downloads/pakman-pak-files-extractor-by-tempest). CivFanatics also lists ImgView (Frujin) and KoHmapConv — [CivFanatics](https://forums.civfanatics.com/threads/kckultimatekoh.367261/)
- **Built-in map editor.** Run with `-debug`, then hold Shift and click CREDITS — [PCGamingWiki](https://www.pcgamingwiki.com/wiki/Knights_of_Honor); [ModDB tutorial](https://www.moddb.com/tutorials/how-to-run-the-map-editor). A search summary reports the tutorial calls the editor "very buggy" and missing features.
- **Mods:**
  - Ultimate Edition (Gazatus): HD patch plus lore rework, with economy options including Dusk of Glory Director's Cut — [ModDB](https://www.moddb.com/mods/knights-of-honor-ultimate-mod)
  - Dusk of Glory — [ModDB](https://www.moddb.com/news/dusk-of-glory-v18-released)
  - Economy Expansion — [ModDB](https://www.moddb.com/mods/economy-expansion-mod)
  - Resurgent — [ModDB](https://www.moddb.com/mods/resurgent)
  - HolyRome — [ModDB](https://www.moddb.com/games/knights-of-honor/downloads/holyrome-mod)
  - History add-on — [ModDB](https://www.moddb.com/addons/knights-of-honor-history-add-on)
  - America modpack — [ModDB](https://www.moddb.com/games/knights-of-honor/downloads/knight-of-honor-america-modpack)
  - Fantasy Armageddon (GrafLaudan) — [GamePressure](https://www.gamepressure.com/download/knights-of-honor-fantasy-armageddon-v1062019-mod/z1f038)
  - KCKultimateKoH — [CivFanatics](https://forums.civfanatics.com/threads/kckultimatekoh.367261/)
  - Resolution patch — [ModDB](https://www.moddb.com/mods/resolution-patch)
- **Localization.** Russian «Knights of Honor. Рыцари чести» by Новый Диск, 21 Oct 2004 — [ru.wikipedia](https://ru.wikipedia.org/wiki/Knights_of_Honor). There are "Patch RU-ru for Steam" and German patches for the Steam release — [ModDB RU patch](https://www.moddb.com/mods/russian-patch-for-steam); [ModDB DE patch](https://www.moddb.com/mods/german-patch-for-steam). German interface and audio are on retail and GOG only, and a Czech fan translation exists — [PCGamingWiki](https://www.pcgamingwiki.com/wiki/Knights_of_Honor)
- **Linux / Proton.** ProtonDB: tier "silver", best "platinum", trending "gold", 19 reports, moderate confidence — [ProtonDB summary API](https://www.protondb.com/api/v1/reports/summaries/25830.json) (page: [protondb.com/app/25830](https://www.protondb.com/app/25830))
- **CrossOver (Mac/Linux).** CodeWeavers has a compatibility page. One snippet shows Linux "Runs Well" on CrossOver 23.0.0, and an old post says CrossOver Games 9.2 on macOS 10.6 ran the Steam version with no tweaks — [CodeWeavers](https://www.codeweavers.com/compatibility/crossover/knights-of-honor). This is from a search snippet; the page returns 403. WineHQ AppDB entry 1880 exists — [PCGamingWiki infobox](https://www.pcgamingwiki.com/wiki/Knights_of_Honor). AppDB blocked automated fetches.

### Inferences
- **Override folders.** The loose-folder override (defs/images/Texts next to packs) plus the CAB-based packs make the game very moddable at the data level. A dissection pipeline would be:
  1. Unpack `packs\*.pak` (PakMan, or a CAB/LZX extractor if the CivFanatics claim holds).
  2. Read the .txt/.ini/.in2 tables directly.
  3. Convert .rle sprites with the RLE viewer.
- **On macOS** (relevant if the user runs it locally): the likely path is CrossOver or a Wine wrapper with a native ddraw override or a ddraw wrapper such as cnc-ddraw/dxwrapper. That's general DirectDraw-on-Wine practice, not KoH-specific evidence.

### Gaps
- No primary documentation of the .pak header format, the RLE sprite format, the save-game format or the .in2 syntax beyond KoH.in2 keys.
- Not verified: whether `defs` are `.def` files or `.txt` tables. Community sources mention `.txt`/`.xls`/`.ini`/`.in2`; the `.def` format belongs to KoH II.
- The ModDB, WSGF, WineHQ, CodeWeavers, IGN, GameSpot and live MobyGames pages all returned 403 or bot walls. Their details here come from search snippets or archived copies.

## 6. Screenshot collection (local)

### Takeaway
I saved **122 images plus the official manual PDF** to `/Users/kirill/Projects/games/knights-of-honor/screenshots/web/`. Each is indexed in `INDEX.md` with its source URL, what it shows and its language. They cover every screen in the inventory above except Preferences, Statistics and Save/Load. **Only 2 shots show the Russian UI.**

### Cited Findings
- **Steam store, 12 official screenshots plus header.** The CDN calls them "1920x1080" but they are native 800x600 or 1024x768. GOG, RAWG, playground.ru and stopgame.ru carry the same 12 — [Steam app 25830](https://store.steampowered.com/app/25830/); [GOG API product 1077141756](https://api.gog.com/products/1077141756?expand=screenshots)
- **Worthplaying gallery: 42 files downloaded** (40 screenshots plus logo and DE box). 2 screenshots duplicated Steam shots and were removed, leaving 40 files — [Worthplaying](https://worthplaying.com/article/2004/12/11/reviews/21154-pc-review-knights-of-honor/)
- **MobyGames: 30 screenshots** (10 at full 1024x768, 20 as 587x440 previews) plus front and back covers. Live mobygames.com returned 403; cdn.mobygames.com served the images directly — [archived gallery](https://web.archive.org/web/20250817151356/https://www.mobygames.com/game/15440/knights-of-honor/screenshots/windows/)
- **Official manual:** 20 embedded images (19 screenshots plus cover art) and 7 annotated pages — [Steam manual](https://store.steampowered.com/manual/25830)
- **Russian UI:** `ruwiki_political-map-tilted_RU.jpg` — [upload.wikimedia.org](https://upload.wikimedia.org/wikipedia/ru/7/70/Knights_of_Honor_2.jpg); `stopgame-review_strategic-map_siege-leinster_RU.jpg` — [images.stopgame.ru](https://images.stopgame.ru/uploads/users/2024/533263/00268.beHPJ9W.jpg)
- **Rejected igromania.ru gallery.** The game page's screenshot gallery (ids 395399–395452) shows a different 3D game, not Knights of Honor, so none of it was saved — [igromania game page](https://www.igromania.ru/game/2862/knights-of-honor/)

### Inferences
- For Russian-UI reference, the best remaining route is in-game capture from the user's own install (`screenshots/ingame/`), or sourcing via the ModDB "Patch RU-ru for Steam" page, which was blocked here.

### Gaps
- old-games.ru: search didn't find a page. ag.ru: the old screenshot pages were not reachable while the Internet Archive was partly down. IGN, GameSpot and jeuxvideo.com returned 403. Their galleries were not harvested.
- Concept art: none found. The "Additional Artwork: Plastic Wax Pty, Tony Pittorino" credit in the manual is in an unclear section, and I found no concept art published under it.
