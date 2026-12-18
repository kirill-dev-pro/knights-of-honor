# Knights of Honor (2004): strategic-layer economy, kingdom management, religion, dynasty, victory

Scope: the original Knights of Honor (Black Sea Studios, 2004; Sunflowers in EU, Paradox in NA), not Knights of Honor II: Sovereign. All Sovereign material found while searching was discarded.

**Source key and reliability (read first).** Every claim below links its URL. The main sources are:

- **MAN**: the official English manual (page numbers below are the printed page numbers, approximate to ±1). Steam serves it at [store.steampowered.com/manual/25830](https://store.steampowered.com/manual/25830), which resolves to `manual_english.pdf` (84 pages). It is the primary source for mechanics and has a building appendix on pp. 65-74. It gives no gold or worker costs. Steam serves only the English PDF, even with `?l=russian`.
- **FAQ**: *Knights of Honor FAQ v0.6* by TheShiningNight (2005), originally on GameFAQs, mirrored at [cheathappens.com](https://www.cheathappens.com/text/knightshonorfaq.zip.txt) and [cheatbook.de](https://www.cheatbook.de/wfiles/knightsofhonor.htm). A v0.63 exists at neoseeker but returned HTTP 403.
- **GRY**: the Polish GRYOnline guide (gry-online.pl). Its [Budynki page](https://www.gry-online.pl/poradniki/knights-of-honor/budynki/ze570b) is the only source found with **gold cost and worker ("młotki"/hammers) cost for all 66 buildings**. Other pages are cited individually.
- **IGRO**: the Igromania magazine guide by "Dash" (2005), reprinted on [StopGame](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie) (7 pages, p2-p7). The original is at [igromania.ru](https://www.igromania.ru/article/1946/Rukovodstvo_i_prohozhdenie_po_Knights_of_Honor.html). This is the main source for Russian names. Its building data tables №1-3 lived at `/upload/articles/89/44795/tables.htm`, which now returns 404 and is not in the Wayback Machine.
- **POSM**: the Russian fan wiki article at [posmotreli.su](https://posmotreli.su/index.php/Knights_of_Honor).
- **WIKI**: [English Wikipedia](https://en.wikipedia.org/wiki/Knights_of_Honor_(video_game)). Its gameplay section is flagged as lacking citations.

Not reachable: knightsofhonor.fandom.com (HTTP 402/404, apparently no such wiki), GameFAQs and TV Tropes (403), and the moddb "Ultimate Mod" forum (403). No original-game `.def` or `buildings.in2` data files were found online, so **no file-level numbers exist in these notes**. All numbers come from the manual, guides, or in-game tooltips as transcribed by guide authors.

The game is real-time. Per GRY, the treasury, production, and trend all update **every 5 real seconds**. A figure such as "+50" therefore means +600 gold per minute ([GRY ekran główny](https://www.gry-online.pl/poradniki/knights-of-honor/ekran-glowny/z656fe)).

## 1. Resources: gold, food, workers, population, books, piety, taxes, upkeep, trade

### Takeaway
There are three kingdom-wide stocks, held in the Kingdom Treasury: **Gold, Books, Piety**. Books and Piety are capped at 1000 each. There are also per-town local stocks: **Food (with a Food Storage cap), Workers (a construction rate, not a stock), Population (the recruit pool)**. Everything is produced by the town base plus its rural areas, and buildings and governors modify the output. Gold comes from taxes and mandatory town tributes, trade routes worked by Merchants, Kingdom Power, the King's Economy talent, the religion bonus, vassals, and plunder and ransom. The main costs are knight wages (progressive per profession, Merchants free), exotic-goods imports, tribute to an overlord or religion, and **inflation**, which penalises hoarding gold relative to income.

### Cited Findings

**Resource model**
- Global resources: "All your Gold, Books and Piety are stored in the Kingdom Treasury" ([MAN p.17/42](https://store.steampowered.com/manual/25830)).
- Local resources: "every town has a stock of local resources made up of food and workers, which are produced and used only in the towns. All resources are collected from the rural areas... In addition to the production in the rural areas, every town has a base amount of gold, food and workers that it produces. All production, including base town production, can be increased through certain buildings" ([MAN p.44](https://store.steampowered.com/manual/25830)).
- The province info panel shows per-province production of Piety, Gold, Food, Workers, Books, plus Rebellion Risk and 0-3 Province Features ([MAN p.22](https://store.steampowered.com/manual/25830)).
- Igromania frames the same split. Gold, religion points and books are state-wide, while food, serfs ("крепостные" = workers) and "призывники" (conscripts = population) belong to each city ([IGRO p1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie)).

**Resource table**

| Resource (EN) | RU name in guides | Scope | Produced by | Used for | Cap / notes |
|---|---|---|---|---|---|
| Gold | золото | Kingdom | Town base, taxes and tributes, buildings (Market, Merchant Guild, Silver Mine, Hunters Huts, coastal chain), trade, Kingdom Power, King's Economy talent, Catholic/Orthodox bonus, vassals, plunder, ransoms | Recruiting, buildings, rush-building, knight hire (1000) and wages, exotic imports, tribute, diplomacy gifts, KP raise, conversions | No cap, but inflation (below). Sources: [MAN p.42-43](https://store.steampowered.com/manual/25830); [FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt) |
| Piety | набожность, «очки религии» | Kingdom | Churches and Cathedrals (town), Monasteries/Mosques (rural), Cleric governors, King's Religion talent | Taking over a conquered town's authority, raising Kingdom Power, conversions, Jihad, excommunication forgiveness, changing state religion | **Max 1000** ([IGRO p1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie); [GRY ekran](https://www.gry-online.pl/poradniki/knights-of-honor/ekran-glowny/z656fe)). Pagans collect none ([MAN p.56](https://store.steampowered.com/manual/25830)) |
| Books | книги | Kingdom | Library, University (and monasteries once a University exists), Church (per FAQ/GRY), Cleric governors | Educating non-Marshal knights (1000 per level), Adopt Population, raising KP (per IGRO) | **Max 1000** ([IGRO p1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie)) |
| Food | еда / пища / продовольствие | Town | Farms, town base, Granary, Bakery, Butcher, Pickler, Fishmongery/Docks, Vineyard, Sheep/Cattle Farm, Landlord governor | Part of every unit's recruit cost; refills a Marshal's food wagon; siege endurance | Capped by Food Storage: Granary +100, Bakery +200, Butcher +200, Pickler +50/100, Crop Rotation +100 ([MAN pp.66-70](https://store.steampowered.com/manual/25830)) |
| Workers ("hammers", młotki) | крепостные | Town | Villages (mainly), Tool Smithy, Inn/Hostel, Quarry, Stonemason, Builder governor | Construction speed: points per 5-second tick | Not stockpiled. IGRO: "if a building 'costs' 200 serfs and your town has 5, you wait 40 turns"; idle workers are wasted ([IGRO p1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie)) |
| Population | «призывники» (people icons above the town) | Town | Natural growth; Landlord raises growth and the cap | Each squad costs population (≥1) | Regenerates over time ([GRY przyciski](https://www.gry-online.pl/poradniki/knights-of-honor/przyciski/z55709)); too low means no recruiting ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)) |

**Gold income and expense lines (Kingdom Wealth screen)**

Transcribed from the GRY economy page ([GRY ekonomia i religia](https://www.gry-online.pl/poradniki/knights-of-honor/ekonomia-i-religia/z0570d)):

| Line | Description / numbers |
|---|---|
| Tax Income | Depends on the tax rate set on provinces. GRY calls it marginal and recommends a zero rate. |
| Town Tributes | Mandatory payment from every province, independent of the tax rate. |
| Trade Routes | GRY calls this the biggest source: "Nothing in KoH gives as much gold as trade." |
| Vassal Tributes (income) | Scales with the vassal's power. |
| King Bonuses | From the **Economy** talent: **about 10 gold per 5 s per star** (1★ ≈ 10, 2★ ≈ 20, 3★ ≈ 30). [GRY król](https://www.gry-online.pl/poradniki/knights-of-honor/krol/z556fd) repeats this: 10 per 5 s = 120 per minute, and it also boosts trade and tribute income. |
| Religion | Only for Catholic and Orthodox state religions (table in §6). |
| Kingdom Power | Grows with KP. **At +5 (max) it gives 185 gold per 5 s.** |
| Wages (expense) | All hired knights except Merchants. |
| Exotic Goods (expense) | Ongoing cost of imports. |
| Vassal Tributes (expense) | Paid every 5 s to your overlord. |
| Inflation (expense) | GRY says it starts at **≈28,000 gold in the treasury (±2,000)**, grows as money flows in, can eventually wipe out income, and is cured only by spending. |
| Taxes | Three optional extra tax rates on top of the mandatory tributes, plus a separate **War Tax**: a big one-off levy that raises unrest. |

- **Taxes and happiness.** The manual says: "All happy citizens pay taxes. If you raise the tax level, you will collect more but you will have more unhappy citizens who don't pay taxes... you can occasionally lose money... if your citizens are excessively happy, you could raise the tax level and greatly increase your income" ([MAN p.43](https://store.steampowered.com/manual/25830)). The FAQ gives the levels as No taxes (+5 happiness, no tax gold), Normal (default), Double (−5 happiness), and War taxes as a last resort ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)).
- **Inflation: conflict on the threshold.** The manual gives a relative rule: inflation "appears when the gold in your treasury is much greater than the gross income of your kingdom... inflation takes your income into account, so even if you are operating at a loss, a sufficiently high income will still prevent inflation" ([MAN p.43](https://store.steampowered.com/manual/25830)). GRY quotes a fixed ≈28,000 ±2,000 trigger ([GRY](https://www.gry-online.pl/poradniki/knights-of-honor/ekonomia-i-religia/z0570d)). IGRO says inflation depends on both the size of income and the accumulated sum, and that after taking a big indemnity the author's inflation went so high that gold flowed *out* of the treasury ([IGRO p1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie), [p2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2)).
- **Knight hiring and upkeep.** Hiring any knight costs **1000 gold** ([IGRO p1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie); [GRY ekran](https://www.gry-online.pl/poradniki/knights-of-honor/ekran-glowny/z656fe)). The manual says: "With the exception of Merchants, all knights have an upkeep cost... The upkeep is progressive, so for each additional knight in a profession, you will pay more. This means that having three Marshals will cost almost twice as much as having a Marshal, a Cleric and a Spy. Members of your Royal Family don't require upkeep" ([MAN p.24, 43](https://store.steampowered.com/manual/25830)). POSM gives a concrete example: one Marshal costs 10 gold per time unit, two Marshals cost 30 in total ([POSM](https://posmotreli.su/index.php/Knights_of_Honor)).
- **Knight education.** Non-Marshal knights gain levels through books, up to five stars ([MAN p.25](https://store.steampowered.com/manual/25830)). Each level costs **1000 books** ([IGRO p2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2); GRY: "always 1000 books" per level, [GRY kupiec](https://www.gry-online.pl/poradniki/knights-of-honor/kupiec/zf5703)).
- **Trade.** A Trade Agreement opens a trade route, and a Merchant assigned to it either trades for gold or imports goods ([MAN p.51](https://store.steampowered.com/manual/25830)). One Merchant works one route. The partner's "Trade Potential" on the economic info screen is the maximum gold obtainable from that kingdom, and GRY advises trading with distant, high-potential kingdoms ([GRY dyplomacja i handel](https://www.gry-online.pl/poradniki/knights-of-honor/dyplomacja-i-handel/z1570e)). Per the FAQ, trade gold depends on the Merchant's skill, how powerful the partner is, the mutual relationship, and the King's Economy talent ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)). A Merchant governing a province raises that province's gold ([MAN p.29](https://store.steampowered.com/manual/25830)). Breaking a trade agreement damages relations ([GRY](https://www.gry-online.pl/poradniki/knights-of-honor/dyplomacja-i-handel/z1570e)).
- **Trade in the late game.** IGRO says trade is the best early income (send the King and a Prince to trade). Later, when income "easily exceeds 2000 gold per turn", Merchants matter little ([IGRO p2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2), [p6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6)). An early benchmark: after the opening build, income reaches **300-400 gold** ([IGRO p6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6)).
- **Cleric governor.** A Cleric governing a town writes about **1 book per "turn"** ([IGRO p2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2)).
- **Raising Kingdom Power** costs gold and piety "based on your kingdom's size and constitution" ([MAN p.44](https://store.steampowered.com/manual/25830)). GRY puts it at **1000 piety** plus gold that depends on the current KP level ([GRY ekran](https://www.gry-online.pl/poradniki/knights-of-honor/ekran-glowny/z656fe)).
- **No building upkeep, no starvation.** "The player does not bear building maintenance costs"; you cannot go bankrupt from upkeep or starve your people to death ([GRY rozbudowa](https://www.gry-online.pl/poradniki/knights-of-honor/rozbudowa/zd570a)).
- **Army food.** An army outside a town consumes food rapidly and refills its food wagon at a castle, or by raiding enemy farms ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)). The wagon is filled from the province granary ([GRY przyciski](https://www.gry-online.pl/poradniki/knights-of-honor/przyciski/z55709)).
- **Other gold sources (FAQ):** "towns' contribution, vassals' contribution, the King's economic talent, Catholic religion, raiding enemy villages, asking for ransoms" ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)). A captured Marshal can be sold back for money ([IGRO p2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2)). The Marshal skill Enforcer ("Вымогатель") adds +700/+1000/+2000 gold of plunder at levels 1/2/3 ([IGRO p7](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p7)).
- **Builder and Landlord governors.** A Builder raises the town's workers "depending on builder level" ([MAN p.30](https://store.steampowered.com/manual/25830)). A Landlord raises food, population growth and the population cap ("a higher tax income"), and rations food in sieges ([MAN p.29](https://store.steampowered.com/manual/25830)).

### Inferences
- The tick is 5 seconds. Build time in seconds is therefore roughly `5 × (worker cost ÷ workers per tick)`, matching the Igromania example of 200 ÷ 5 = 40 ticks.
- "Workers" is a rate, not a stock, so a Builder or Tool Smithy is a pure construction-speed multiplier.
- The tax model looks like "tax yield = f(rate) × happy population", with higher rates converting payers into unhappy non-payers. This is consistent with the manual's text but the formula is not published.
- Inflation is best modelled as an expense proportional to (treasury − k × gross income), clamped at ≥0, with k unknown. GRY's 28k figure is probably one observation at a particular income level.

### Gaps
- No published formulas for base town gold, food and workers per town level; for tax yield per rate; for trade-route income; for the knight wage progression beyond POSM's 10 → 30 example; for KP raise cost; or for the inflation rate. These would need extraction from game data files, which were not found online.
- The FAQ and IGRO say the tax rates are none, normal, double and war. GRY calls them three extra rates on top of mandatory tributes. The exact per-rate multipliers were not found.

## 2. Provinces & towns: town model, levels, slots, full building tree, upgrades, fortifications

### Takeaway
A province is one town plus a random set of rural areas. A town has **18 building slots** ([MAN p.45](https://store.steampowered.com/manual/25830)) and its level grows with the number of improvements built. There are **66 building types**: military (unit unlocks and fortifications), civilian, and "advanced" multi-prerequisite buildings. Many are gated by 0-3 random **Province Features**. Upgrades (Inn→Hostel, Church→Cathedral, Library→University, Market→Merchant Guild, Fishmongery→Docks, Harbour→Admiralty→Coast Guard, Palisade→Stone Wall→Bulwark, tower→weapon) replace the lower building in the same slot. The table below merges the official manual's requirements and bonuses with the GRY costs.

### Cited Findings

**Town model**
- "In every province, there is one town... Your towns will gradually develop, and with every new improvement you make, they will increase in size and capacity." The town UI shows production, revolt risk, governor, garrison and deployed armies ([MAN p.44](https://store.steampowered.com/manual/25830)).
- "You can only make 18 improvements to your town." Buildings appear darkened if not yet buildable and as grey stones if they can never be built there ([MAN p.45](https://store.steampowered.com/manual/25830)). IGRO and POSM also give 18 slots, and IGRO says about three times as many buildings exist as fit ([IGRO p1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie); [POSM](https://posmotreli.su/index.php/Knights_of_Honor)).
- **Town level.** "The level of your Castles depends on how many Town Improvements you have... Castles with 2 red towers are at top level" ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)). The political view's Rebellion filter "also shows the current level of town development" ([MAN p.24](https://store.steampowered.com/manual/25830)).
- **Town level count: conflict / unclear.** IGRO's Urbanisation entry quotes bonuses for "towns of level 1-3 / 4-6 / 7-9 / 10-12", which implies 12 town levels ([IGRO p4](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p4)). POSM says the Town Watch House gives 1-4 guard squads depending on town level ([POSM](https://posmotreli.su/index.php/Knights_of_Honor)). The manual says only "the larger the town, the greater the number of guards hosted here" ([MAN p.73](https://store.steampowered.com/manual/25830)).
- **Rush building and demolition.** Construction can be force-completed for a "HUGE amount of gold", and buildings can be demolished ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)).
- **Upgrades and slots.** An upgrade replaces the original: upgrading the Sword Smith gives a Sword Mastersmithy, "and the latter will replace the former" ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)).
- **Religious buildings rename themselves.** The Mosque is identical to the Christian Church, and "religious buildings change names depending on the faith professed in the province" ([IGRO p1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie)). Cathedral and Great Mosque work the same way ([POSM](https://posmotreli.su/index.php/Knights_of_Honor)).
- **Rare "wonder" buildings.** University, Cathedral and Merchant Guild need the most prerequisites, and only about 4-5 can be built across all of Europe per map ([IGRO p1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie)). POSM calls Pickler, Butcher, Coast Guard, Merchant Guild, University and Cathedral "wonders", each announced in the world chronicle when any kingdom builds one ([POSM](https://posmotreli.su/index.php/Knights_of_Honor)).
- **Defensive ratings.** IGRO says "impregnability" (неприступность) and "defence" (оборона) only affect the AI. Impregnability makes the AI more likely to bypass a town; defence makes it harder to storm ([IGRO p1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie)). GRY's "punkty oblężenia" (siege points) and "obrona przed oblężeniem" (siege defence) values match these concepts.
- **Recommended openings.** FAQ must-builds: Town Watch House, Training Ground, Bulwark, Tool Smithy (military); Granary, Hostel (civil); Bakery (advanced). Avoid the Tax Collector's Office ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)). IGRO's opening is Inn, Tool Smithy, Tax Collector, which yields "+2 serfs, +1 gold per village, +1 mood" ([IGRO p6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6)).

**Master building table**

Gold and Workers costs are from [GRY Budynki](https://www.gry-online.pl/poradniki/knights-of-honor/budynki/ze570b). The "Workers" column is GRY's "MŁOTKI" (hammers): the construction-point cost, interpreted as a worker cost.

Requirements, allows, upgrades and the official bonus column are from [MAN pp.66-74](https://store.steampowered.com/manual/25830).

The "GRY effect" column is filled only where GRY differs from or adds to the manual. **When the two disagree, neither is known to be authoritative.** The manual may describe the 1.0 release and GRY's 2004 guide was probably read off in-game tooltips, possibly patched. Treat both as candidates.

The RU column gives names as used in the 2005 Igromania guide and POSM. These are likely the Новый Диск localization ("Рыцари чести") but were not checked against the game's string files. "?" means no Russian source was found.

Province features: FS = Fertile Soil, PA = Pasture, MD = Mineral Deposits, MB = Marble Deposits, SO = Silver Ore, BR = Brine Deposits, GL = Game Land, FI = Fishery.

**Food, growth, workers, happiness, gold (civil core)**

| Building (EN) | RU | Gold | Workers | Requires / upgrade path | Feature | Product | Effect (MAN) | GRY effect (if different) |
|---|---|---|---|---|---|---|---|---|
| Granary | Зернохранилище | 300 | 200 | none. Allows Stable, Bakery | – | – | +100 food storage | +1 food in town, +100 storage |
| Bakery | ? (пекарня) | 2000 | 500 | Granary | – | – | +1 food in all farms, +200 food storage | +1 food in town and farms, +200 |
| Inn | Таверна | 300 | 100 | none. Upgrades to Hostel | – | – | +1 worker in all villages, +1 happiness | +1 worker, +2 happiness |
| Hostel | Гостиница | 2000 | 500 | Upgrade of Inn | – | – | +2 workers in town, +1 worker in all villages, +1 happiness | +2 workers per village, +3 happiness |
| Tool Smithy | Мастерская | 500 | 200 | none. Allows Catapults, Cauldrons, Dyes Workshop, Rigger's Store, Weaving Mill, Tannery, Butcher, Siege Workshop, Salt Mine, Silver Mine, Quarry | – | – | +1 worker in town | +1 worker |
| Tax Collector's Office | Сборщик налогов | 800 | 200 | none. Allows Market | – | – | +1 gold in all villages; −1 happiness | +1 gold per village; **−3** happiness |
| Market | Рынок | 3000 | 400 | Tax Collector's Office. Upgrades to Merchant Guild | – | – | +1 gold in town, +1 gold in all villages | same |
| Merchant Guild | Гильдия купцов | 10000 | 3000 | Upgrade of Market; needs Tailor and Winery (in practice FS + MD) | – | – | +2 gold in town, +1 gold in all rural areas | +2 town, **+2** in all "urbanized" areas |
| Church / Mosque | Церковь / мечеть | 3000 | 700 | none. Upgrades to Cathedral. Raises conversion cost in the province | – | – | +1 piety in town, +1 piety in monasteries | **+1 book** in town, +1 piety in monasteries |
| Cathedral / Great Mosque | Собор / великая мечеть | 10000 | 3000 | Upgrade of Church; needs Wax Maker, Dyes Workshop, Sculptors Guild (FS + MD + MB). Needed by Orthodox to claim independence | – | – | +2 piety in town, +3 piety in monasteries | +2 piety in town and monasteries, **+3 gold, +10 happiness, +10 siege defence** |
| Library | Библиотека | 5000 | 1500 | Parchment Maker. Upgrades to University | – | – | +1 book in town | +1 book |
| Scribe's Office | Палата книжников | 3000 | 800 | Ink Maker + Parchment Maker. Allows University | – | – | – | "allows University" |
| University | Университет | 10000 | 2000 | Upgrade of Library; needs Scribe's Office (PA + MD) | – | Illustrated Books | +3 books in town, +3 books in all rural areas | +1 book in town, +3 books per monastery |
| Hunters Huts | Охотничий домик | 300 | 200 | none | GL | Hides | +1 gold in town | same |
| Silver Mine | Серебряная шахта | 3000 | 400 | Tool Smithy | SO | Silver | +5 gold in town; −2 happiness | +5 gold; **−5** happiness |
| Quarry | ? (каменоломня) | 1000 | 200 | Tool Smithy. Allows Stonemason, Sculptors Guild | MB | (marble, not a trade good) | +1 worker in all villages; −1 happiness | +1 worker per village; **−5** happiness |
| Stonemason | Цех каменотёсов / каменщиков | 3000 | 500 | Quarry | (MB) | Columns | +1 worker in town | +1 worker, **+10 siege defence** |
| Sculptors Guild | Цех скульпторов | 3000 | 500 | Quarry. Allows Cathedral | (MB) | Statues | – | **+2 happiness** |
| Salt Mine | Солеварня | 500 | 200 | Tool Smithy. Allows Butcher, Pickler | BR | Salt | – | **+100 food storage** |

**Farming and pasture chains**

| Building | RU | Gold | Workers | Requires | Feature | Product | Effect (MAN) | GRY effect |
|---|---|---|---|---|---|---|---|---|
| Vineyard | ? (виноградник) | 2000 | 200 | none. Allows Winery | FS | – | +1 food in all farms | same |
| Winery | Винодельня | 3000 | 500 | Vineyard. Allows Merchant Guild | (FS) | Wine | +5 happiness in province | same |
| Bee Yard | Пасека | 1000 | 200 | none | FS | Honey | – | – |
| Wax Maker | Воскобойня | 2000 | 500 | Bee Yard. Allows Cathedral, Rigger's Store | (FS) | Wax | – | – |
| Hemp Field | ? (конопляное поле) | 2000 | 200 | none. Allows Rigger's Store, Weaving Mill | FS | – | – | "unlocks new buildings" |
| Weaving Mill | Гильдия ткачей | 3000 | 500 | Hemp Field + Tool Smithy. Allows Tailor | (FS) | Linen | – | – |
| Rigger's Store | Такелажная лавка | 3000 | 500 | Hemp Field + Wax Maker + Tool Smithy | (FS) | Tackling | – | **+2 gold in coastal villages** |
| Dyes Workshop | Красильня | 2000 | 500 | Tool Smithy. Allows Cathedral, Tailor | MD | Dyes | – | – |
| Ink Maker | Чернильный цех | 2000 | 500 | none. Allows Scribe's Office | MD | Ink | – | – |
| Tailor | Портной | 3000 | 500 | Weaving Mill + Dyes Workshop (FS + MD). Allows Merchant Guild | – | Clothes | – | – |
| Sheep Farm | ? (овчарня) | 800 | 200 | none. Allows Parchment Maker, Spinning Mill | PA | – | (the manual entry is a copy-paste error repeating the Sculptors Guild text) | +1 food in farms |
| Spinning Mill | Прядильня | 1000 | 500 | Sheep Farm | (PA) | Wool | – | – |
| Parchment Maker | Пергаментный цех | 1000 | 500 | Sheep Farm. Allows Scribe's Office, Library | (PA) | Parchment | – | – |
| Cattle Farm | Скотный двор | 1000 | 200 | none. Allows Tannery, Butcher | PA | Meat | – | **+1 food** |
| Tannery | Дубильня | 2000 | 500 | Cattle Farm + Tool Smithy | (PA) | Leather | – | – |
| Butcher | Лавка мясника | 2000 | 500 | Salt Mine + Tool Smithy + Cattle Farm (PA + BR) | – | – | +2 food in town, +1 food in all farms, +200 food storage | +1 food in town, **+2** in farms, +200 |
| Stud (Stud Farm) | Конный завод | 1000 | 200 | none | PA | Horses | – | **+1 worker** |

**Coastal chain** (needs the Fishery feature, which most coastal provinces have)

| Building | RU | Gold | Workers | Requires / upgrade | Effect (MAN) | GRY effect |
|---|---|---|---|---|---|---|
| Fishmongery | Рыбная лавка | 300 | 200 | Fishery feature. Allows Pickler. Upgrades to Docks | +1 food in coastal villages | same |
| Docks | Доки | 2000 | 500 | Upgrade of Fishmongery. Allows Harbour | +2 food, +1 gold in coastal villages | same |
| Harbour | Гавань | 3000 | 800 | Docks. Upgrades to Admiralty | +3 gold in coastal villages | same |
| Admiralty | Адмиралтейство | 6000 | 1500 | Upgrade of Harbour. Upgrades to Coast Guard. Allows importing exotic goods | (import) | **+5 gold in coastal villages**, 1 exotic good |
| Coast Guard | Береговая охрана | 5000 | 2000 | Upgrade of Admiralty; needs Stonemason (MB) + Town Watch House. Prevents enemy landings | +5 gold | +5 gold in coastal villages |
| Pickler | Коптильня (per POSM's description) | 1000 | 500 | Fishmongery + Salt Mine (FI + BR) | +2 food in town, +50 food storage | **+3 food in coastal villages, +100 storage** |

**Military: unit unlocks** (which unit each one unlocks belongs to the military research thread)

| Building | RU | Gold | Workers | Requires / upgrade | Effect (MAN) | GRY extra |
|---|---|---|---|---|---|---|
| Town Watch House | Дозорная башня | 300 | 100 | none. Allows Coast Guard | Hosts Town Guards; the bigger the town, the more guards ("very strong") | POSM: 1-4 squads by town level |
| Training Grounds | Казарма(ы) | 500 | 200 | none. Allows Siege Workshop, Axe Smith, Armoury, Spear Maker, Swordsmith, Fletcher | Required for all units except Peasants | GRY: "enables recruiting peasants" (**conflicts with MAN**) |
| Swordsmith | Кузница | 1000 | 300 | Training Grounds. Upgrades to Sword Mastersmithy | Sword units | – |
| Sword Mastersmithy | ? | 5000 | 500 | Upgrade of Swordsmith | High-class sword units | +5 siege defence |
| Axe Smith | Кузница топоров | 1000 | 300 | Training Grounds | Axe units | +1 worker |
| Spear Maker | Копейный цех | 1000 | 300 | Training Grounds. Upgrades to Halberd Mastersmithy | Spear units | – |
| Halberd Mastersmithy | ? | 5000 | 500 | Upgrade of Spear Maker | Halberd units | +5 siege defence |
| Fletcher | Стрельбище (probable) | 1000 | 300 | Training Grounds | Ranged units | – |
| Armoury | Мастерская бронника (probable) | 2000 | 300 | Training Grounds. Allows Chain Mail, Scale, Plate | Armoured units | – |
| Chain Mail Workshop | ? | 2000 | 300 | Armoury | Chain-mail units | – |
| Scale Armourer | ? | 3000 | 500 | Armoury | Scale-mail units | +5 siege defence |
| Plate Armourer | ? | 5000 | 500 | Armoury | High-class units | +5 siege defence |
| Stable | Конюшни | 2000 | 500 | Granary (MAN); GRY: none | Mounted units | +2 workers |
| Siege Workshop | Гильдия механиков | 500 | 200 | Training Grounds + Tool Smithy | Siege equipment for Marshals' armies | – |

**Fortifications**

| Building | RU | Gold | Workers | Requires / upgrade | Effect (MAN) | GRY effect |
|---|---|---|---|---|---|---|
| Palisade | Частокол | 4000 | 600 | none. Upgrades to Stone Wall | Without it "towns are instantly invaded" | "basic protection" |
| Stone Wall | Каменная стена | 5000 | 1500 | Upgrade of Palisade. Allows Drum, Gate, Ballista and Corner Towers. Upgrades to Bulwark | +10 siege defence; siege attrition | +10, negative modifier for attacker |
| Bulwark | Вал | 8000 | 3000 | Upgrade of Stone Wall | Longer siege time, less defender attrition | **+20 siege defence** |
| Moat | Ров | 3000 | 1000 | none | +5 siege defence | **+20** |
| Drum Towers | Круглые башни | 3000 | 1200 | Stone Wall. Upgrades to Catapults | +5 siege defence | +5, attacker modifier |
| Catapults | Катапульты | 8000 | 1000 | Upgrade of Drum Towers + Tool Smithy | Siege attrition; fire automatically | +2000 siege points |
| Gate Towers | Надвратные башни | 8000 | 1500 | Stone Wall. Upgrades to Cauldrons | Siege attrition; gate harder to breach | +500 siege points |
| Cauldrons | Котлы | 3000 | 1000 | Upgrade of Gate Towers + Tool Smithy | Deadly damage at gates during assaults | +5 siege defence |
| Corner Towers | Угловые башни | 8000 | 1200 | Stone Wall | Siege attrition; archer positions | +700 siege points |
| Ballista Towers | Башни для баллист | 5000 | 1200 | Stone Wall | Siege attrition; automatic missiles | +1000 siege points |

- Fortification commentary: IGRO says no more than 4 catapults per town, sited at 2 gates ([IGRO p1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie)). GRY says the palisade alone holds 99% of cases ([GRY rozbudowa](https://www.gry-online.pl/poradniki/knights-of-honor/rozbudowa/zd570a)).

### Inferences
- **Total cost.** Summing GRY costs, a full 18-slot civilian/wonder town costs on the order of 60-90k gold and 15-25k worker points. At 5-15 workers per tick that is hours of real time, which fits the advice to plant Builders and to rush-build with surplus gold.
- **Duplicate buildings.** A province can build every chain whose feature it has, but goods only need to be produced once per kingdom ("why waste a slot building another Winery", [FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)). Design implication: goods are kingdom-wide boolean flags, not quantities.
- **Wonder feature combinations:**
  - Cathedral needs FS + MD + MB in one province.
  - University needs PA + MD.
  - Merchant Guild needs FS + MD.
  - Butcher needs PA + BR.
  - Pickler needs FI + BR.
  - Coast Guard needs FI + MB.

  With 0-3 random features per province these combinations are rare, which explains the "4-5 per Europe" observation.

### Gaps
- **Which numbers are authoritative.** The manual and GRY differ on Inn, Hostel, Tax Collector, Silver Mine, Quarry, Church, Cathedral, University, Bakery, Butcher, Pickler, Moat, Stable and Training Grounds. The authoritative patch-1.03 values are unknown, and no data files were found. The Igromania tables that might settle this are offline.
- No source gives the number of town levels, the level formula (buildings → level), the base production per level, or garrison size per level. The 12-level hint comes only from IGRO's Urbanisation text.
- **Rush-build formula.** No source gives the cost of force-completing a building.
- Russian names for Bakery, Hemp Field, Vineyard, Sheep Farm, Quarry, Sword/Halberd Mastersmithy, Chain/Scale/Plate armourers and Town Watch House variants were not found. The names shown with "?" are unverified guesses and are not sourced.

## 3. Rural settlements: villages, farms, monasteries, coastal villages, province features

### Takeaway
Every province has a town plus randomly generated rural areas of four types:

- **Farms**: food.
- **Monasteries/Mosques**: piety, plus books once a University exists.
- **Villages**: workers, plus gold from the Tax Collector, Market and Merchant Guild.
- **Coastal Villages**: trade gold and the fish/food chain; only in provinces with sea access.

Rural areas are re-randomized every new game and level up over time (max level 3, except plain villages). Town buildings add flat per-rural-area bonuses ("+1 food in all farms", "+1 gold in all villages"), so a building's value depends on the province's rural mix. Separately, each province gets 0-3 of 8 **Province Features**, also random per game (Fishery is scripted for coastal provinces), which gate the goods-producing buildings.

### Cited Findings
- The four rural types are described as: "The farms produce food"; "Piety is raised in the monasteries / mosques"; "The villages provide the town with workers"; "In coastal villages, you earn gold from the trading taking place there. Coastal Villages grant the town additional buildings and are only available in provinces with a path to the sea" ([MAN p.45-46](https://store.steampowered.com/manual/25830)).
- Generation: "Each time you start the game, the rural areas will be reset and you will have a different choice of rural areas to play with, even if you are playing with the same kingdom. After specific buildings have been constructed, you can increase the rural areas' production" ([MAN p.45](https://store.steampowered.com/manual/25830)). Wikipedia: rural areas "are placed randomly before each game and can't be altered" ([WIKI](https://en.wikipedia.org/wiki/Knights_of_Honor_(video_game))).
- IGRO notes that rural areas are heterogeneous: a building that boosts only one type does nothing visible if the province lacks that type, while all-village or town effects always apply. "Villages rise in level over time (except plain villages), increasing their output. Max village level is 3 (red tiled roofs)" ([IGRO p1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie)). The Builder speeds province development (its villages), and IGRO advises moving the Builder once all villages reach level 3 ([IGRO p2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2)).
- GRY calls rural income "unit bonuses" and frequent rebel targets, and says the capital is the real base of province income ([GRY rozbudowa](https://www.gry-online.pl/poradniki/knights-of-honor/rozbudowa/zd570a)).
- **Plunder.** Enemy armies plunder villages unless you have troops nearby ([IGRO p1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie)). Raiding a farm yields food as loot ([MAN p.35](https://store.steampowered.com/manual/25830)). Rebels "will burn" villages ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)).

**Rural modifiers (MAN; GRY in brackets)**

| Rural type | Base output | Modifiers from town buildings and advantages |
|---|---|---|
| Farm | Food | Bakery +1 food/farm; Butcher +1 (GRY +2); Vineyard +1; Sheep Farm +1 (GRY); **Crop Rotation +1**; Merchant Guild +1 gold (all rural); Landlord governor raises food |
| Monastery / Mosque | Piety | Church +1 piety; Cathedral +3 (GRY +2); University +3 books "in all rural areas" (GRY: +3 per monastery; POSM: all monasteries write 3 books each); Cleric governor raises piety and books |
| Village | Workers | Inn +1 worker; Hostel +1 (GRY +2); Quarry +1; Tax Collector +1 gold; Market +1 gold; Merchant Guild +1 gold (GRY +2) |
| Coastal Village | Gold (trade) | Fishmongery +1 food; Docks +2 food +1 gold; Harbour +3 gold; Admiralty (GRY +5 gold) plus import; Coast Guard +5 gold; Rigger's Store +2 gold (GRY); Pickler +3 food (GRY); **Age of Discoveries +5 gold**; Merchant Guild +1 |

**Province Features** (8 total; 0-3 per province, random each campaign, most provinces have none)

Sources: [FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt), [MAN p.48](https://store.steampowered.com/manual/25830), [POSM](https://posmotreli.su/index.php/Knights_of_Honor).

| Feature (EN) | RU (POSM) | Enables | Notes |
|---|---|---|---|
| Fishery | рыба | Fishmongery → Docks → Harbour → Admiralty → Coast Guard; Pickler | "Most Coastal Provinces have this feature" (FAQ). POSM says it is scripted for all coastal towns. |
| Game Land | охотничьи угодья | Hunters Huts (Hides, +1 gold) | "A common feature" (FAQ) |
| Silver Ore | серебро | Silver Mine (Silver, +5 gold, unhappiness) | |
| Brine Deposits | соль | Salt Mine (Salt); enables Butcher and Pickler | |
| Marble Deposits | мрамор | Quarry → Stonemason (Columns), Sculptors Guild (Statues); hence Cathedral and Coast Guard | |
| Mineral Deposits | минералы | Dyes Workshop, Ink Maker; hence Tailor (Clothes), Scribe's Office/University, Cathedral | |
| Fertile Soil | плодородная земля | Vineyard → Winery, Hemp Field → Weaving Mill/Rigger, Bee Yard → Wax Maker | |
| Pasture | пастбища | Sheep Farm (→ Spinning Mill, Parchment Maker), Cattle Farm (→ Tannery, Butcher), Stud (Horses) | "Surprisingly rare"; Horses are needed for mounted units (FAQ) |

- The FAQ's example of feature scarcity: if no province in Europe combines Pasture and Mineral Deposits, "you will never have Universities, that means no Illustrated Books, no Grand Cathedrals, and no Age of Enlightenment" ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)).
- GRY: each new game rerolls both starting buildings and access to luxury goods (reader comment on [GRY Budynki](https://www.gry-online.pl/poradniki/knights-of-honor/budynki/ze570b), user opinion only).

### Inferences
- A faithful re-implementation needs, per province, a list of rural nodes with `type ∈ {farm, monastery, village, coastal}`, a level 1-3, and an output per level. Town buildings then apply additive "+N to all nodes of type T" modifiers. The town has its own base output and level.
- The village exception ("except plain villages") suggests worker villages do not level up, or level differently. This is unclear.

### Gaps
- No source gives the rural-area count per province, the generation algorithm/weights, base outputs by type and level, or the growth timers to level 2 and 3.
- No numbers were found for how much a Builder, Landlord, Merchant or Cleric governor adds per star level.

## 4. Trade goods, exotic goods and Kingdom Advantages

### Takeaway
There are **19 trade goods**, made by province buildings or imported by Merchants over trade routes, and **7 exotic goods**, imported only via an Admiralty, one per Admiralty, at a large gold price. There are **10 Kingdom Advantages**, each unlocked by possessing a fixed set of goods. Losing the producing province removes the advantage immediately. Collecting all ten is a "minor" (economic) victory according to fan sources (§9). The goods sets below come from two Russian sources that agree on 8 of 10 advantages. They disagree on whether Grand Cathedral needs Statues or Columns, and Wikipedia attributes the Grand Fortress set to Secret Order.

### Cited Findings
- **How advantages work:** "In order to achieve an advantage, you have to possess all the Trade Goods and Exotic Goods shown below each of the advantages... When a province which produces one or more of the goods necessary for a Kingdom Advantage is lost to the enemy, the Kingdom Advantage will also disappear immediately, and a replacement for the resource must be found" ([MAN p.46](https://store.steampowered.com/manual/25830)).
- **Getting trade goods:** "If you cannot produce a Trade Good, you can import it from a kingdom that does... establish a Trade Agreement and send a Merchant to import the needed product" ([MAN p.48](https://store.steampowered.com/manual/25830)). The Merchant can trade for gold or for a good, not both ([GRY kupiec](https://www.gry-online.pl/poradniki/knights-of-honor/kupiec/zf5703)).
- **Exotic goods** "cannot be produced... can only be imported by towns which have built an admiralty. When the province falls into enemy hands, so does the Exotic Good" ([MAN p.48](https://store.steampowered.com/manual/25830)). Import is done by clicking the harbour/anchor icon in the town ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); [GRY rozbudowa](https://www.gry-online.pl/poradniki/knights-of-honor/rozbudowa/zd570a)).
- **One exotic per Admiralty.** "One admiralty building can import one good" ([GRY rozbudowa](https://www.gry-online.pl/poradniki/knights-of-honor/rozbudowa/zd570a)). Getting all 7 exotics therefore needs 7 coastal provinces with Admiralties ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)).
- **Exotic import price: partly conflicting.** IGRO: "no more than 1 per port city and after a **prepayment of 5000 gold**" ([IGRO p1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie)). POSM: "bought in admiralties for **5 thousand gold each**, and imports seriously hit income, up to the point that all 7 exotic goods eat **2 thousand gold per time unit**" ([POSM](https://posmotreli.su/index.php/Knights_of_Honor)). The manual and GRY list a recurring "Exotic Goods" expense line ([MAN p.43](https://store.steampowered.com/manual/25830); [GRY](https://www.gry-online.pl/poradniki/knights-of-honor/ekonomia-i-religia/z0570d)). The 2000-per-tick figure for all seven is uncorroborated and looks high.
- **Goods are not consumed by buildings.** IGRO says goods are only for Kingdom Advantages, and production buildings run on other buildings, not goods ([IGRO p4](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p4)). However, the FAQ says goods are "required for Buildings, recruiting troops, and Kingdom Advantages", for example Horses for mounted units ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)), and Wikipedia gives "horses (mounted units)" ([WIKI](https://en.wikipedia.org/wiki/Knights_of_Honor_(video_game))). **Conflict:** the Horses requirement for cavalry is attested by two sources. IGRO's general statement probably refers to production buildings only.

**Goods table (19 trade + 7 exotic)**

Production chains are from [MAN pp.66-74](https://store.steampowered.com/manual/25830) and [POSM](https://posmotreli.su/index.php/Knights_of_Honor). RU names are from [IGRO p4](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p4) and [POSM](https://posmotreli.su/index.php/Knights_of_Honor).

| Good (EN) | RU | Made in | Feature(s) needed | Used by advantage(s) |
|---|---|---|---|---|
| Wine | вино | Winery (Vineyard) | FS | Secret Order, Spring Festival |
| Honey | мёд | Bee Yard | FS | Silk Route, Spring Festival |
| Wax | воск | Wax Maker (Bee Yard) | FS | Grand Cathedral, Silk Route, Age of Discoveries, Crop Rotation, Urbanisation |
| Linen | лён | Weaving Mill (Hemp Field + Tool Smithy) | FS | Silk Route, Age of Discoveries, Urbanisation |
| Tackling | снасти | Rigger's Store (Hemp + Wax + Tool Smithy) | FS | Age of Discoveries |
| Clothes | одежда / роскошная одежда | Tailor (Weaving Mill + Dyes) | FS + MD | Secret Order, Age of Discoveries, Urbanisation |
| Dyes | краски | Dyes Workshop | MD | Glorious Conquest, Grand Cathedral, Grand Fortress |
| Ink | чернила | Ink Maker | MD | Secret Order, Age of Enlightenment |
| Salt | соль | Salt Mine | BR | Age of Discoveries, Crop Rotation, Urbanisation |
| Silver | серебро | Silver Mine | SO | Glorious Conquest, Secret Order, Grand Cathedral, Grand Fortress, Spring Festival |
| Hides | шкуры | Hunters Huts | GL | Silk Route |
| Meat | мясо | Cattle Farm | PA | Age of Discoveries, Urbanisation, Spring Festival |
| Leather | кожа | Tannery (Cattle Farm + Tool Smithy) | PA | Glorious Conquest, Crop Rotation |
| Horses | лошади | Stud | PA | Glorious Conquest, Silk Route, Crop Rotation; also needed for mounted units |
| Wool | шерсть | Spinning Mill (Sheep Farm) | PA | Silk Route |
| Parchment | пергамент | Parchment Maker (Sheep Farm) | PA | Secret Order, Age of Enlightenment |
| Columns | колонны | Stonemason (Quarry) | MB | Grand Fortress; Grand Cathedral per POSM only |
| Statues | скульптуры | Sculptors Guild (Quarry) | MB | Grand Fortress, Spring Festival; Grand Cathedral per IGRO only |
| Illustrated Books | книги с миниатюрами | University | PA + MD | Grand Cathedral, Age of Enlightenment |
| *Gemstones* (exotic) | драгоценные камни | Admiralty import | coastal | Secret Order, Grand Cathedral |
| *Silk* (exotic) | шёлк | Admiralty import | coastal | Glorious Conquest, Silk Route, Age of Enlightenment |
| *Ebony* (exotic) | чёрное дерево | Admiralty import | coastal | Grand Fortress |
| *Ivory* (exotic) | слоновая кость | Admiralty import | coastal | Silk Route, Age of Enlightenment, Grand Fortress |
| *Spices* (exotic) | пряности | Admiralty import | coastal | Urbanisation |
| *Sugar* (exotic) | сахар | Admiralty import | coastal | Spring Festival |
| *Amber* (exotic) | янтарь | Admiralty import | coastal | Grand Cathedral |

The 19 trade goods and 7 exotic goods lists match across [FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt), [IGRO p4](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p4) and [POSM](https://posmotreli.su/index.php/Knights_of_Honor).

**Kingdom Advantages**

| # | Advantage (EN in-game) | RU (IGRO / POSM) | Required goods (trade + *exotic*) | Bonus |
|---|---|---|---|---|
| 1 | Glorious Conquest | Великое завоевание | Leather, Horses, Silver, Dyes + *Silk* | +3 morale for all units ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); [GRY](https://www.gry-online.pl/poradniki/knights-of-honor/wielkie-osiagniecia/z35716); [IGRO](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p4)) |
| 2 | Secret Order | Тайный орден | Silver, Parchment, Ink, Wine, Clothes + *Gemstones* | +10% spy success chance (same sources) |
| 3 | Grand Cathedral | Великолепный собор | Illustrated Books, **Statues** (IGRO) / **Columns** (POSM), Silver, Wax, Dyes + *Amber, Gemstones* | FAQ and GRY: doubles all Cathedral bonuses. IGRO and POSM: doubles piety. MAN: "piety production is increased" |
| 4 | Silk Route | Шёлковый путь | Horses, Wool, Hides, Honey, Wax, Linen + *Silk, Ivory* (GRY: "8 goods") | Doubles income of all Merchants ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); [GRY](https://www.gry-online.pl/poradniki/knights-of-honor/wielkie-osiagniecia/z35716)). MAN: "the income from all your merchants increases" |
| 5 | Age of Discoveries | Эпоха открытий | Meat, Salt, Tackling, Linen, Wax, Clothes (no exotic) | +5 gold in every coastal village |
| 6 | Age of Enlightenment | Просвещение | Illustrated Books, Ink, Parchment + *Ivory, Silk* (GRY: "5 goods") | Doubles books written in Universities (FAQ, GRY). POSM says doubles books from all towns |
| 7 | Grand Fortress | Крепость | Columns, Statues, Dyes, Silver + *Ebony, Ivory* | Towns last 30% longer in sieges (FAQ, GRY). IGRO: city defence +30% during sieges |
| 8 | Crop Rotation | Севооборот | Leather, Wax, Salt, Horses (no exotic) | +1 food on every farm and +100 food storage in every town |
| 9 | Urbanisation | Урбанизация | Meat, Clothes, Wax, Linen, Salt + *Spices* | FAQ and GRY: +30% town population. IGRO: +1 worker for town levels 1-3, +2 for 4-6, +3 for 7-9, +4 for 10-12. POSM: a big bonus to "hammers". MAN: "attracts more serfs... increasing your population" |
| 10 | Spring Festival(s) | Празднество / Празднества | Wine, Honey, Meat, Silver, Statues + *Sugar* (GRY: "6 goods") | +2 happiness in towns with an Inn, +5 in towns with a Hostel |

Goods lists are from [IGRO p4](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p4) and [POSM](https://posmotreli.su/index.php/Knights_of_Honor).

**Notes on the advantages table**
- **Conflict on Secret Order.** Wikipedia says Secret Order "requires columns, statues, silver and dyes (trade goods) plus ebony and ivory" ([WIKI](https://en.wikipedia.org/wiki/Knights_of_Honor_(video_game))). Both Russian guides give exactly that set for Grand Fortress, and a different set for Secret Order. The Wikipedia section is uncited, so the Russian attribution is preferred; it is also thematically consistent (stone for the fortress).
- **Possible typo in POSM.** POSM's Silk Route list repeats silk twice.
- **Advantages fit the goods exactly.** The 10 sets use all 19 trade goods and all 7 exotics at least once (check against the table above).
- **Manual flavour text** for the bonuses is on [MAN p.47-48](https://store.steampowered.com/manual/25830). The manual gives no numbers.
- **Strategy notes.** GRY recommends Silk Route, Age of Enlightenment and Spring Festivals ([GRY](https://www.gry-online.pl/poradniki/knights-of-honor/wielkie-osiagniecia/z35716)). The FAQ calls Crop Rotation, Urbanisation and Spring Festival easiest and most important ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)). POSM calls Crop Rotation the easiest (no exotics) and says Spring Festival lets you survive a childless king's death without losing fresh conquests ([POSM](https://posmotreli.su/index.php/Knights_of_Honor)).

### Inferences
- **Model goods as kingdom-level booleans** (`hasGood[g]`) that are true if any owned province produces the good, any Merchant import route supplies it, or an owned Admiralty imports it (exotics). Advantages are `all(hasGood[g] for g in set)`, evaluated continuously.
- **Exotic cost structure.** The two Russian sources fit a one-off 5000-gold contract per Admiralty plus a recurring "Exotic Goods" expense line. The recurring rate is unknown.

### Gaps
- No exact exotic import running cost was found, and no rules for which exotic an Admiralty can choose (any of the seven, or location-dependent).
- How Merchant-imported goods interact with advantages is not documented explicitly. The manual implies they count, and IGRO and GRY recommend trading for goods toward advantages.
- The Grand Cathedral Statues/Columns question is unresolved.
- Urbanisation's true effect is unresolved: +30% population (FAQ/GRY) versus a tiered worker bonus (IGRO), which also implies 12 town levels.

## 5. Population, happiness/disorder, rebellion risk, nostalgia/loyalty, culture and religion differences, assimilation

### Takeaway
Each province shows a **Rebellion Risk** number: the sum of happy versus unhappy factor percentages. Factors are Kingdom Power, Dynasty events, Famous Rebels in the province, Town development (buildings), Religion mismatch or ongoing conversion, Taxes, and Wars (war weariness, battles and plunder, **Nostalgia** in conquered lands). Positive risk spawns **Rebels**. Nostalgia spawns **Loyalists** loyal to the old owner. A Cleric's **Adopt Population** (paid in books) removes nostalgia, and **Convert Province** (piety plus gold) removes the religion penalty.

### Cited Findings
- **How the number works.** "If the risk is negative, you need not worry; if positive, the chance of an outbreak of rebellion is much more likely" ([MAN p.45](https://store.steampowered.com/manual/25830)). GRY describes the Revolt Risk window: red faces are unhappy and green faces happy, and each number is the percent of population (un)happy for that reason. Net risk = unhappy % − happy % (e.g. 25% − 20% → 5% rebellion chance). Revolts can still occur below 0, just rarely ([GRY nastroje](https://www.gry-online.pl/poradniki/knights-of-honor/nastroje/zf570c)).

**Happiness factors table**

Sources: [GRY nastroje](https://www.gry-online.pl/poradniki/knights-of-honor/nastroje/zf570c), [IGRO p5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5), [FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt), [MAN](https://store.steampowered.com/manual/25830).

| Factor (in-game label) | Effect / numbers |
|---|---|
| Kingdom | From Kingdom Power. FAQ: level 5 gives **+15 happiness**. IGRO: "each point of KP = 3% of population mood" (5 × 3 = 15, consistent). At −1 or below, mood only worsens. |
| Dynasty | Weddings and births are positive; royal deaths are negative. Short-lived. |
| Famous Rebel | A famous rebel army in the province raises unrest, and rebels "multiply". |
| Town development | Building modifiers. Positive: Inn, Hostel, Winery (+5), Cathedral (GRY +10), Sculptors Guild (GRY +2). Negative: Tax Collector, Silver Mine, Quarry. Per-building values are in §2. |
| Religion | Province religion ≠ state religion, or a conversion in progress. Neutral or negative. |
| Taxes | No tax +5, Double −5 (FAQ). Higher rates add unhappiness. |
| Wars | **War weariness**: a general factor that grows with kingdom size and long wars (IGRO). Also battles and plunder in the province (lost battles and plunder negative, triumphs positive; FAQ) and **Nostalgia** in conquered provinces. |
| Nostalgia | FAQ: "−10 Nostalgia Unhappiness" in a newly taken province. |

- **Rebels.** "Rebel armies spawn in provinces where the Rebellion Risk has become unbearably high... usually consist of angered Peasants... may decide to assault your town and claim independence. After a while, a Rebel becomes a Famous Rebel... they start attacking neighboring provinces. Rebels disappear when the Rebellion Risk decreases or when killed" ([MAN p.41](https://store.steampowered.com/manual/25830)). A famous rebel who takes a town founds a new kingdom named after that province ([IGRO p6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6)).
- **Loyalists.** "After a province has been conquered... nostalgia may be so strong among the population that Loyalist armies may spawn... carry two flags... They disappear either when nostalgia decreases or when killed. **The nostalgia is gradually decreased when the kingdom is at peace with all other kingdoms**" ([MAN p.41-42](https://store.steampowered.com/manual/25830)). IGRO adds that in a province you lost, loyalists to *you* persist until you retake it and cannot be attacked by its new owner ([IGRO p5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5)).
- **Adopt Population (assimilation): conflicting sizes.**
  - IGRO: send a Cleric and pay **1000 books**; the population is immediately assimilated, and loyalists can only reappear if you lose the province ([IGRO p2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2)).
  - IGRO also says the cost can be lower than 1000 books if loyalty to the old ruler has fallen through heavy construction in the town or the town changing hands many times (same page).
  - FAQ: it "erases the −10 Nostalgia Unhappiness immediately" ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)).
  - GRY: nostalgia drops "by about 20 points" ([GRY mnich](https://www.gry-online.pl/poradniki/knights-of-honor/mnich/z05704)).
- **Spy counterplay.** An enemy spy hired as a Cleric can "Propagate Culture", raising nostalgia in all border provinces of the infiltrated kingdom ([MAN p.53](https://store.steampowered.com/manual/25830)).
- **Conversion.** This is the Cleric-governor action ([MAN p.57](https://store.steampowered.com/manual/25830)).
  - Cost: **1000 piety plus gold**, where the gold depends on the strength of your religion versus the province's ([IGRO p2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2)).
  - It takes time, can fail, and can kill the Cleric. Use at least a 2-star Cleric; success grants a star (same page).
  - A Church in the province "raises the price for religious conversions" ([MAN p.67](https://store.steampowered.com/manual/25830)). The FAQ advises demolishing churches and mosques first, because they make conversion harder and raise the Cleric's death chance ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)).
- **Taking over a conquered town.** Gold plus piety can take over a town's authority immediately ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)). The manual mentions spending to "take over a conquered town more quickly" ([MAN p.42](https://store.steampowered.com/manual/25830)).
- **Population.** Recruiting reduces population, and Landlords increase growth and the cap ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)). "Every squad costs at least 1 population; population regenerates with time; the max grows as the province develops" ([GRY przyciski](https://www.gry-online.pl/poradniki/knights-of-honor/przyciski/z55709)).
- **What triggers revolts.** IGRO says revolt triggers are typically the king's death or entering a new war, and such revolts happen even in high-rated provinces but are weak ([IGRO p5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5)).

### Inferences
- Model each province as `risk = Σ unhappy_i − Σ happy_i`, in percent. Spawn rebels with probability rising in `risk`, plus a small floor.
- Nostalgia should be a decaying per-province value. It decays only when the owner is at peace with everyone, is reset by Adopt Population, and is increased by enemy spies.
- "Loyalty to the previous owner" falls with construction and with ownership changes, according to IGRO, which suggests the adoption cost scales with remaining nostalgia.

### Gaps
- No exact numbers were found for KP-per-level happiness beyond the 3%-per-point / +15-at-5 claims, for war weariness growth, for religion-mismatch penalties, for the dynasty event size or duration, or for the rebel spawn formula.
- No explicit "culture" stat exists beyond nostalgia and religion. Culture appears only through Adopt Population and Propagate Culture.

## 6. Religion: Catholic, Orthodox, Muslim, Pagan; Pope, Patriarch, excommunication, crusades, jihad

### Takeaway
There are four religions with asymmetric modifiers:

- **Catholic**: gold bonus; Pope can excommunicate and preach crusades.
- **Orthodox**: subordinate to the Byzantine Patriarch, with gold and piety bonuses but a morale penalty and payments to Byzantium; can declare an independent church, which gives a book bonus and loses the gold and piety bonuses.
- **Muslim**: morale bonus; defensive Jihad.
- **Pagan**: no piety, income penalty, no Clerics, cannot be adopted.

The Pope is elected from all Catholic courts' Clerics, so a player's 5-star Cleric can become Pope. Changing state religion requires enough provinces of the new faith and costs gold, piety and a large KP drop.

### Cited Findings

**Religion modifiers: sources partially conflict**

| Religion | MAN (p.55-57) | FAQ | GRY table | Other |
|---|---|---|---|---|
| Catholic | Income bonus. Must not attack Catholics and must keep relations with the Pope; otherwise excommunication. Only Catholics can call crusades | **+30% money** | gold +30%, morale no effect | IGRO: excommunication is "death": neighbours pile on |
| Orthodox (subordinate to Byzantium) | Automatic income and piety bonuses; **armies have lower morale**; "religious fees" in expenses; Byzantium receives constant payment from all subordinated Orthodox kingdoms | **+30% piety; pays 20% tribute to Byzantium** (unless you are Byzantium) | piety +30%, gold +10%, morale lowered | IGRO: Orthodox get income and piety boosts, but armies gain experience more slowly and have weaker morale |
| Orthodox independent church ("Orthodox-Split") | Book bonus; normal morale; **gold and piety bonuses gone**. Needs a level-5 Cleric who is not royal; Cathedral needed to claim independence (Cathedral text) | Byzantium declares war immediately; "kneel" again to get peace, and the Patriarch vanishes | books +30% | POSM: the Patriarch as governor replaces a University in book output |
| Byzantium itself | No morale penalty; keeps piety and gold bonuses; receives payments from subordinate Orthodox | – | – | – |
| Muslim | Morale bonus; no patron; Jihad (defensive) | Jihad costs gold and piety | morale raised | IGRO: during Jihad piety income stops and KP falls |
| Pagan | No piety at all; penalty to income; cannot embrace paganism | **−30% income**, no piety, **cannot hire Clerics** | – | WIKI: poor relations with other religions; only Scandinavia and parts of eastern Europe; cannot convert to it |

Sources: [MAN p.55-57](https://store.steampowered.com/manual/25830); [FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); [GRY ekonomia i religia](https://www.gry-online.pl/poradniki/knights-of-honor/ekonomia-i-religia/z0570d); [IGRO p5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5); [POSM](https://posmotreli.su/index.php/Knights_of_Honor); [WIKI](https://en.wikipedia.org/wiki/Knights_of_Honor_(video_game)).

- **The Pope.**
  - "The Pope... is the principal of the only unplayable kingdom in the game, The Papal States... When the Pope dies a new one is elected from all available Clerics in all Royal courts from all catholic kingdoms. The stronger the kingdom and the higher the Cleric's level the better the chance... If your cleric gets elected Pope you will be able to excommunicate and call crusades through him... if you abuse this power the Pope can even get angry at you" ([MAN p.57](https://store.steampowered.com/manual/25830)).
  - A 5-star Cleric is needed ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); [GRY papież](https://www.gry-online.pl/poradniki/knights-of-honor/papiez-i-patriarcha/z15705)). Once elevated, a Pope or Patriarch starts ageing and eventually dies ([GRY papież](https://www.gry-online.pl/poradniki/knights-of-honor/papiez-i-patriarcha/z15705); [FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)).
  - POSM: a player-controlled Pope can excommunicate a Catholic kingdom with bad relations with the Vatican. If you try to excommunicate any other kingdom, the Pope leaves your control and excommunicates *you* ([POSM](https://posmotreli.su/index.php/Knights_of_Honor)).
- **Excommunication.** "You then lose all bonuses and other Catholic kingdoms can attack you without penalty, and may even declare a crusade against you" ([MAN p.56](https://store.steampowered.com/manual/25830)). It can be caused by aggressively attacking pious Catholic kingdoms or by refusing a crusade request. Forgiveness costs "A LOT" of gold and piety ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)). Excommunicated or independent kingdoms show flaming religious icons ([MAN p.57](https://store.steampowered.com/manual/25830)).
- **Donating to the Pope** improves relations with all Catholic kingdoms (a papal bull) ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); [IGRO p5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5)).
- **Crusades.**
  - The Pope picks an army or Marshal from any Catholic kingdom and sends it against a non-Catholic or excommunicated kingdom. The Marshal can turn back, displeasing the Pope ([IGRO p5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5)).
  - Accepting loses the Marshal forever. Declining may make him leave *and* get you excommunicated. Destroying the Papacy ends crusades ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)).
  - "Crusader Armies: When your Cleric has been appointed Pope, you can assign your Marshals to be Crusaders" ([MAN p.42](https://store.steampowered.com/manual/25830)).
  - Outcomes: a successful crusade can create a loyal puppet state or plunder a town for gold, and grants Crusader units ([WIKI](https://en.wikipedia.org/wiki/Knights_of_Honor_(video_game))). POSM: success founds a new crusader state on the target's land, or the host dies to the last man ([POSM](https://posmotreli.su/index.php/Knights_of_Honor)).
  - A spy can divert a crusade, or preach one if infiltrated as a Cleric who becomes Pope ([MAN p.54-55](https://store.steampowered.com/manual/25830)).
- **Jihad.** "Only Muslim nations can call a Jihad, which is for defensive purposes only. When a Jihad is called, rebel armies spawn at the Mosques and attack any infidel army within the kingdom's territory" ([MAN p.56](https://store.steampowered.com/manual/25830)). It has a long cooldown ([WIKI](https://en.wikipedia.org/wiki/Knights_of_Honor_(video_game))).
- **Changing state religion.** "You need to have enough provinces of the chosen religion... It also costs you gold and piety. When you do this, your Kingdom Power will drop dramatically and you will have to convert all your provinces... one by one. It is not possible to embrace Paganism" ([MAN p.57](https://store.steampowered.com/manual/25830)). The threshold is **at least 30% of your provinces** in the target religion ([IGRO p5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5)). It can split the kingdom ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); [WIKI](https://en.wikipedia.org/wiki/Knights_of_Honor_(video_game))).
- **Religion and diplomacy.** The "Religious" AI personality prefers dealing with its own religion ([MAN p.49](https://store.steampowered.com/manual/25830)). The Marshal skill Fanatic raises morale against other religions: +1/+3/+6 ([IGRO p7](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p7)). Spies can Spread Heresy (turn a province pagan) or Spread Religion ([MAN p.53](https://store.steampowered.com/manual/25830)).
- **Religious buildings rename by faith**: Church/Mosque, Cathedral/Great Mosque ([IGRO p1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie)). The manual says the same for Monasteries/Mosques ([MAN p.45](https://store.steampowered.com/manual/25830)).

### Inferences
- Model religion as a kingdom-level enum with a modifiers table (gold%, piety%, books%, morale delta, extra expense) plus a per-province religion. Use the GRY numbers as the cleanest table: Catholic +30% gold; Orthodox +30% piety, +10% gold, −morale; independent Orthodox +30% books. Add the FAQ's 20% Byzantine tribute and the Pagan −30% income as candidate values.
- The FAQ's "Orthodox pays 20% to Byzantium" and GRY's "+10% gold" are compatible if both apply, and the manual's "religious fees" expense line fits this. Not verified.

### Gaps
- No numeric costs were found for Jihad, excommunication forgiveness, Pope donations, or changing state religion. The Muslim morale bonus size, the Orthodox morale penalty size, and the papal election weighting are also unknown.
- The frequency of crusade requests and the crusade army composition are not documented.

## 7. Royal family: King, Queen, Princes/Princesses, marriages, succession, claims, Royal Court

### Takeaway
The dynasty is the King, the Queen, and up to **3 sons and 3 daughters**. The King has **5 fixed talents** (Economy, Diplomacy, Warfare, Espionage, Religion; 0-3 levels each) that apply kingdom-wide. Princes and Kings can serve as free knights in the 9-slot **Royal Court**. The player chooses the heir; skipping the eldest risks a fraternal war. Marriages make kingdoms "kin". When a king dies, kin rulers may claim 1-3 provinces, and refusing a claim means war. A childless king's death sends the crown to the most distinguished knight and often causes civil war and secession of unassimilated provinces.

### Cited Findings
- **Royal Court.** Six professions (Marshal, Merchant, Cleric, Landlord, Builder, Spy) and "a maximum of nine knights in the Royal Court" ([MAN p.24](https://store.steampowered.com/manual/25830)). Imprisoned foreign spies and knights occupy your court slots ([MAN p.30](https://store.steampowered.com/manual/25830)). Only Merchants, Landlords, Builders and Clerics can govern, one governor per town ([MAN p.25, 46](https://store.steampowered.com/manual/25830)). Russian names are полководец (Marshal), шпион (Spy), священнослужитель (Cleric), торговец (Merchant), мажордом (Landlord), зодчий (Builder) ([IGRO p1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie)). Knights are immortal to old age ([IGRO p2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2)).
- **King talents.** "Your King can have up to five talents in three different levels of development... fixed and do not change... first shown when a King is but a Prince."
  - Economy: overall income bonus, plus a bonus when he serves as a Merchant.
  - Diplomacy: affects all diplomatic decisions.
  - Warfare: all armies get a morale bonus.
  - Espionage: success chance for all spies.
  - Religion: speeds conversion and improves Clerics.

  Source: [MAN p.32](https://store.steampowered.com/manual/25830). GRY says Warfare matters only when the King personally leads an army ([GRY król](https://www.gry-online.pl/poradniki/knights-of-honor/krol/z556fd)), which **conflicts** with the manual's "all of your armies". IGRO: a King with 0 Diplomacy stars is heard only if he rules a huge, KP-5 kingdom; with fewer than 2 stars, few will sign peace ([IGRO p5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5), [p6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6)).
- **The King as a knight.** He has no upkeep. A King-Marshal gives "a considerable boost" to morale ([MAN p.32](https://store.steampowered.com/manual/25830)). He cannot father children while working in the court, ages, and dies, losing his skills ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)). If the King is educated, each star applies to all his professions ([IGRO p5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5)).
- **Queen and children.** The Queen can bear at most 3 princes and 3 princesses ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); [GRY królowa](https://www.gry-online.pl/poradniki/knights-of-honor/krolowa/z756ff); [IGRO p5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5)). If you delay, the King marries a noblewoman; the FAQ believes her children are less talented ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); [IGRO p5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5)). Player folklore (unverified) says Arab and Slavic princesses are more fertile and big kingdoms have fewer children ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); [GRY król](https://www.gry-online.pl/poradniki/knights-of-honor/krol/z556fd)).
- **Princes as knights.** A Prince "can perform all duties that a regular knight can perform, but without charge" ([MAN p.33](https://store.steampowered.com/manual/25830)). Serving princes do not age until recalled ([GRY książęta](https://www.gry-online.pl/poradniki/knights-of-honor/ksiazeta/zc5700)). A Prince is never an enemy spy ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)). On succession, the other sons become regular knights and daughters leave the game ([POSM](https://posmotreli.su/index.php/Knights_of_Honor)).
- **Succession.** The player picks the heir, marked with a crown. "If you decide to give your kingdom's crown to the youngest son instead, his brothers may become rather angry" ([MAN p.32-33](https://store.steampowered.com/manual/25830)). GRY says a younger heir usually means a fratricidal war and partition ([GRY król](https://www.gry-online.pl/poradniki/knights-of-honor/krol/z556fd)).
- **No heir.** "The royal succession passes to the Royal Court, where the most distinguished knights will contest the crown... the other knights may choose to not accept him... a very good chance that your kingdom will be plunged into a devastating civil war" ([MAN p.33](https://store.steampowered.com/manual/25830)). FAQ: royal-blood knights (ex-princes) go first, then the highest-level knight, and a big kingdom may split ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)). IGRO: the oldest, most experienced general; the patchwork of unassimilated or unconverted lands falls apart ([IGRO p6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6)). POSM: recently conquered or unhappy provinces secede at once ([POSM](https://posmotreli.su/index.php/Knights_of_Honor)).
- **Marriages and claims.**
  - "You can marry your Prince off to a foreign royal family. By doing so, you are entitled to a future claim to their crown in the form of **one to three provinces**... if you don't claim part of the foreign kingdom, your relation with it will rise. Your Prince has to be alive" ([MAN p.33-34](https://store.steampowered.com/manual/25830)).
  - Princesses' husbands "can lay legitimate claim... If you deny them their rights, they will go to war with you" ([MAN p.33](https://store.steampowered.com/manual/25830)).
  - IGRO: claims are at most 3 provinces when the kingdom is big and has male heirs; a small heirless kingdom of 2-3 provinces may pass entirely and without consequences ([IGRO p5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5)).
  - POSM: refusing a claim means instant cancellation of all pacts and war, but neither side loses Kingdom Power ([POSM](https://posmotreli.su/index.php/Knights_of_Honor)).
  - The FAQ warns that a reputation for repeated claiming hurts marriage acceptance (the author's belief) ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)).
- **Marriage acceptance factors** (FAQ): Kingdom Power, relationship, respect, relative province counts, number of backstabbed allies, children on both sides, and the King's Diplomacy. Marrying off princesses is easier than getting brides ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)). Offering gold helps ([IGRO p6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6)).
- **Princess value.** A princess married abroad gives "a hefty bonus on all espionage activities in that kingdom", greater if she becomes Queen ([MAN p.34](https://store.steampowered.com/manual/25830)). A Royal Wedding "makes your kingdoms kin, greatly increasing the relationship" ([MAN p.51](https://store.steampowered.com/manual/25830)).
- **Population mood.** A royal death makes people unhappy; weddings and births make them happy ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); [GRY nastroje](https://www.gry-online.pl/poradniki/knights-of-honor/nastroje/zf570c)).
- **Spies.** Spies can assassinate a king or royal family members, and a spy can become king of an enemy if its king dies without heirs, then "Hand over Crown" to annex everything ([MAN p.53-55](https://store.steampowered.com/manual/25830)).
- **Titles.** Titles vary by culture and religion (Sultan, Emperor, Tzar...) ([MAN p.31](https://store.steampowered.com/manual/25830)).

### Inferences
- **Succession** is: chosen son → (if none) other sons → royal-blood knights → highest-level knight, with a secession roll over provinces weighted by nostalgia, religion mismatch and unhappiness.
- **Claims** fire on a kin king's death and give the claimant 1-3 provinces if accepted. Refusal means war with no KP penalty.

### Gaps
- Birth rates, ageing and lifespan, marriage-proposal scoring and the noblewoman talent penalty are unpublished.
- "Regency" does not appear in any source. Children are simply "babies at first" ([MAN p.31](https://store.steampowered.com/manual/25830)). No regency mechanic was found.

## 8. Kingdom stability: Kingdom Power, size penalties, vassals

### Takeaway
There is no separate "crown authority". **Kingdom Power (KP, −5..+5)** is the game's stability and prestige meter. It adds gold (up to about 185 per 5 s at +5), happiness (about 3% per point, +15 at +5), lower rebellion risk, and better diplomacy. It is bought with gold plus piety, scaled by kingdom size, and lost through dishonourable acts. Size penalties are indirect: war weariness grows with size, KP costs scale, and there are more fronts and rebels. Vassals pay **50% of their total income** to their overlord and cannot run their own diplomacy.

### Cited Findings
- **Definition.** "Kingdom Power is a representation of your kingdom's stability and prosperity... Each level of Kingdom Power will bring you reduced risk of rebellion and additional gold income. You can raise your Kingdom Power at any time by paying a certain amount of gold and piety, based on your kingdom's size and constitution. Dishonorable diplomatic activities on your part will greatly hurt your Kingdom Power... ranges from −5 to +5" ([MAN p.44](https://store.steampowered.com/manual/25830)).
- **Cost and benefits.**
  - Raising KP costs **1000 piety** plus gold depending on the current level ([GRY ekran](https://www.gry-online.pl/poradniki/knights-of-honor/ekran-glowny/z656fe)).
  - IGRO: piety (not more than 1000, the cap) plus money, more for a bigger realm; a one-province kingdom pays "pennies"; max 5 ([IGRO p6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6)).
  - Each KP point is worth 3% of population mood ([IGRO p6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6)); +15 happiness at level 5 ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)); 185 gold per 5 s at +5 ([GRY](https://www.gry-online.pl/poradniki/knights-of-honor/ekonomia-i-religia/z0570d)).
  - Higher KP means more trade deals, easier peace, and less likely to be attacked ([IGRO p6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6); [FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)).
- **What lowers KP.**
  - Breaking a Non-Aggression Pact (penalty) or an Alliance (severe penalty) ([MAN p.51](https://store.steampowered.com/manual/25830)).
  - Breaking off relations ([MAN p.52](https://store.steampowered.com/manual/25830)).
  - Declaring war ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)).
  - Refusing an ally's call to war: IGRO lost **up to 8 points at once** ([IGRO p6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6)). **Conflict:** IGRO also says refusing war *invitations* from non-allies costs nothing; POSM says even refusing an ally's demand does "colossal damage" ([POSM](https://posmotreli.su/index.php/Knights_of_Honor)).
  - Torturing a captured spy: "significant amount" ([MAN p.30](https://store.steampowered.com/manual/25830)); **−1 per torture** ([IGRO p2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2)).
  - Changing state religion: "drop dramatically" ([MAN p.57](https://store.steampowered.com/manual/25830)).
  - Declaring Jihad ([IGRO p5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5)).
  - The spy action "Nasty Gossip" makes a target break all agreements with you, so you avoid the KP loss when attacking ([MAN p.54](https://store.steampowered.com/manual/25830)).
- **Size effects.**
  - War weariness rises with the state's size and the length of its wars ([IGRO p5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5)).
  - "Controlling many provinces brings more income and goods, but larger kingdoms are harder to maintain and defend" ([WIKI](https://en.wikipedia.org/wiki/Knights_of_Honor_(video_game))).
  - KP cost scales with size ([MAN p.44](https://store.steampowered.com/manual/25830)).
  - Bigger kingdoms may have fewer royal births (folklore, [FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)).
- **Vassalage.** "If a kingdom is a vassal, it cannot follow a diplomacy that is different from its patron. The only option a vassal kingdom has is to declare independence, in which case war is declared on the former sovereign. Being a vassal also means paying **50% of one's total income** to the overlord as a constant form of tribute" ([MAN p.50](https://store.steampowered.com/manual/25830)). A winning side can propose vassalage in peace talks ([GRY dyplomacja](https://www.gry-online.pl/poradniki/knights-of-honor/dyplomacja-i-handel/z1570e)). A spy-Merchant's "Arrange Annexation" works on smaller kingdoms or vassals ([MAN p.54](https://store.steampowered.com/manual/25830)). Steam players report vassals reliably vote for their overlord in the Emperor election ([Steam thread](https://steamcommunity.com/app/25830/discussions/0/458604254419301871)).
- **Diplomatic ladder.** Trade Agreement → Non-Aggression (requires trade) → Alliance (requires both). Diplomatic assets are gold, land, royal wedding and vassalage. White peace and tribute are available ([MAN p.50-52](https://store.steampowered.com/manual/25830)). AI ruler personalities: Ungrateful, Ruthless, Militarist, Timid, Greedy, Honourable, Grateful, Religious, Arrogant, Expansionist, Pacifist ([MAN p.49-50](https://store.steampowered.com/manual/25830)). Each AI ruler has three traits ([POSM](https://posmotreli.su/index.php/Knights_of_Honor)).
- **Reunification ("Воссоединение").**
  - IGRO: by uniting all of a nation's historical provinces, "the grateful people collect money and propose renaming the state", e.g. Novgorod → Russia; this works for any country ([IGRO p1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie)).
  - POSM: taking certain provinces and eliminating certain states triggers a rename plus "a mountain of money" plus a KP boost ([POSM](https://posmotreli.su/index.php/Knights_of_Honor)).
  - Wikipedia mentions kingdoms split by religious conflict "must then be reunified" ([WIKI](https://en.wikipedia.org/wiki/Knights_of_Honor_(video_game))).

### Inferences
- **KP formula candidate.** Each KP point gives about +37 gold per 5 s if linear (185 ÷ 5) and +3 happiness percentage points per province. The raise cost is `piety ≈ 1000` (the cap) plus `gold = f(level, provinces)`.
- **Vassal tribute.** At 50% of income, vassalage is a heavy income transfer, so the AI should treat it as a severe concession.

### Gaps
- The KP raise gold formula, the natural KP drift (if any), and the exact KP penalties per action are not documented. Reunification province sets and the reward size were not found.

## 9. Victory conditions: Emperor of Europe election, claiming the title, total conquest, minor victory, loss, scoring

### Takeaway
Officially you win by becoming **Ultimate Emperor of Europe** in one of three ways:

1. **Win a periodic election.** The top 7 kingdoms are ranked; ranks 1-2 are candidates and ranks 3-7 vote.
2. **Claim the title** manually from the Royal Dynasty window, which forces an election. A loss can mean war with those who voted against you.
3. **Conquer every province.**

Fan sources add a fourth: **collecting all 10 Kingdom Advantages gives an optional "minor victory"**, after which you can keep playing. You lose when your last province falls or when you accept someone else's election. A Statistics Screen summarises performance.

### Cited Findings
- **Election.** "Once in a while, the seven most important kingdoms in Europe are ranked. The rulers of the first two kingdoms will become candidates and the five others will be the voters... determined by many factors such as your relationship to the voters... If you are a candidate, you can accept or turn down the nomination. As an elector, you can abstain... The reason behind each vote can be seen in the UI tooltips" ([MAN p.10](https://store.steampowered.com/manual/25830)).
- **Election outcomes.** You win and the game ends; or you lose and either accept (and lose the game) "or you can decline them and begin a war with all who voted for the elected ruler instead of you" ([MAN p.10](https://store.steampowered.com/manual/25830)).
- **Claiming the title.** "You can always try to claim the title of Ultimate Emperor of Europe via the Royal Dynasty window. You then can manually initiate the election" ([MAN p.10](https://store.steampowered.com/manual/25830)). Failing causes "big troubles" ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)). POSM: a failed claim means war with the six strongest powers ([POSM](https://posmotreli.su/index.php/Knights_of_Honor)). **Minor conflict:** the manual implies 5 voters; POSM says six powers.
- **Total victory.** "If you manage to conquer all provinces in Europe, you will automatically become the Ultimate Emperor of Europe" ([MAN p.10](https://store.steampowered.com/manual/25830)).
- **Minor victory.** "Once you have activated all Kingdom Advantages... you will have a chance to claim a minor victory" ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)). IGRO: collecting all 10 gives a minor victory, after which "you'll timidly be offered to continue playing"; the Emperor win ends the game outright ([IGRO p1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie), [p4](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p4)). POSM calls it an "economic (minor) victory; you can continue the game afterwards" ([POSM](https://posmotreli.su/index.php/Knights_of_Honor)). **The 84-page English manual does not mention this victory.** It may have been added in a patch, or it may simply be undocumented.
- **Losing and retiring.** You lose when you lose your last province or accept another's election, and are taken to the Statistics Screen. Retiring at any time also goes to the Statistics Screen ([MAN p.11](https://store.steampowered.com/manual/25830)).
- **Rankings.** "Kingdoms are constantly ranked by power, size, military, economy, trade, happiness and how much they are respected or hated" ([MAN p.18](https://store.steampowered.com/manual/25830)). This ranking feeds the election's top-7 selection.
- **Voting in practice (players).** One player said marrying princesses to secure kinship wins votes. Another: "Vassalage is an assured way to get the vote"; votes come down to "united" versus "harmonious" stance. One reported a bug where all 5 votes were won but the game said the vote was not unanimous and the electors declared war ([Steam thread, 2015](https://steamcommunity.com/app/25830/discussions/0/458604254419301871)). These are anecdotes, and the stance labels are player paraphrase.
- **Periods and difficulty.** Three start periods: Early Medieval ≈1000 AD, High Medieval ≈1200 AD, Late Medieval ≈1350 AD; the kingdom list changes by period. Difficulty is Easy, Normal or Hard. An optional setting pauses the world during battles ([MAN p.9, 15](https://store.steampowered.com/manual/25830)). "Over 100 playable kingdoms" ([WIKI](https://en.wikipedia.org/wiki/Knights_of_Honor_(video_game))). There is no time limit ([WIKI](https://en.wikipedia.org/wiki/Knights_of_Honor_(video_game))).

### Inferences
- **Election model.** Periodic events (period unknown) do `rank top 7 → candidates = rank 1, 2 → each of ranks 3-7 votes by relation, kinship and vassal status → majority wins`. A unanimity rule may apply, per the Steam bug report. The player-initiated claim uses the same routine with failure consequences.

### Gaps
- The election interval, the vote scoring, whether unanimity or a majority is needed, and what the Statistics Screen scores are all unknown. No numeric "score" formula was found.

## 10. Global events: plague, famine, Mongols, rebels, random events

### Takeaway
No source found documents plague, famine or a scripted Mongol/Golden Horde invasion in the original game. A 2005 Igromania reviewer explicitly complained that the game lacks random events. The world's "events" are systemic: rebels, famous rebels and loyalists; mercenary camps appearing; papal elections, crusades and excommunications; Jihad; dynastic deaths with claims and civil wars; new kingdoms forming (rebel-founded, spy-founded, crusader states, splits); reunifications; inflation; and the periodic Emperor election. The Golden Horde exists as a (pagan) kingdom with Mongol cavalry.

### Cited Findings
- **No random-event layer.** "Why did the developers make the game so easy? Couldn't they build in a set of random events?" ([IGRO p6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6), 2005, original Russian: «Неужели нельзя было встроить в игру набор случайных событий?»). Searches for KoH plague or Mongol invasion events returned only Paradox Crusader Kings threads, which are not about this game.
- **Golden Horde** is playable, pagan, has Steppe Cavalry and Mongol Cavalry (the latter only when playing the Horde), and its pagan religion is "the worst"; it is advised to switch religion ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)).
- **Mercenaries.** "From time to time, you will get a message that Mercenaries are camped near one of your towns... hire them for a price much lower than it would cost to produce them yourself... you must bring a Marshal to the camp" ([MAN p.42](https://store.steampowered.com/manual/25830)). Mercenaries cost only gold ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)). Non-native elite units cost double, and healing non-native troops costs double: e.g. boyars as mercenaries cost 1500 for the Irish and 3000 to replenish ([IGRO p3](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p3)).
- **Rebels, famous rebels and loyalists**: see §5 ([MAN p.41](https://store.steampowered.com/manual/25830)). Spies can "Instigate Army Revolt", turning all of a kingdom's armies into rebels ([MAN p.54](https://store.steampowered.com/manual/25830)). Famous rebels can be Marshals who rebelled ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)).
- **New kingdoms** arise from a spy governor claiming independence, a famous rebel taking a town (named after the province), or a split on the death of a childless ruler ([IGRO p6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6)). Crusader states also appear ([POSM](https://posmotreli.su/index.php/Knights_of_Honor)).
- **Diplomatic "events".** AI rulers declare war for money or because a rival financed it, and offering peace back often works ([IGRO p6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6)). The FAQ reports an "unexpected death" message for warlike kings (a player report, unverified) ([FAQ](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)).
- **Rumours window.** It gives partly false intelligence about kingdoms, which is more accurate with an infiltrated spy or a Merchant on a route ([MAN p.21](https://store.steampowered.com/manual/25830); [POSM](https://posmotreli.su/index.php/Knights_of_Honor)).

### Inferences
- For a faithful remake, "global events" should be the systemic generators listed above rather than a scripted event deck. A plague or famine layer would be an addition, not a port.

### Gaps
- It is not confirmed whether patches (up to 1.03) added any random events. No changelog for the 2004-2005 patches was found.
- Whether the Golden Horde behaves as a scripted invader in the ≈1200 or ≈1350 start is undocumented.
