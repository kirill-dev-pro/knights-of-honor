# Knights of Honor (2004): Knights, Royal Court, Diplomacy, Trade, Espionage, Clergy, Rebels

Scope: original 2004 Black Sea Studios game only (Sunflowers EU / Paradox NA); Knights of Honor II: Sovereign material discarded. Version notes: the official manual describes the release build; the 2009 IGN FAQ describes patch 1.05; the Steam build is reported as 1.04 by one user ([Steam](https://steamcommunity.com/app/25830/discussions/0/1621724915766715144/)).

Source key (used throughout; every claim below carries its own link):
- **MAN** = official English manual, 84-page PDF served by Steam ([store.steampowered.com/manual/25830](https://store.steampowered.com/manual/25830)). Primary source. Page numbers given as "MAN p.N".
- **IGN** = "Knights of Honor - FAQ/guide" by TheBaka123, 2009, written for v1.05 ([IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460); read via [archive.org copy](https://web.archive.org/web/2015/http://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)). Contains numbers apparently lifted from the game's def files.
- **FAQ06** = "Knights of Honor FAQ v0.6" by TheShiningNight, 2005 ([cheathappens mirror](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); [cheatbook mirror](https://www.cheatbook.de/wfiles/knightsofhonor.htm)). Earlier version of the same author family as IGN.
- **GRY** = Polish gry-online.pl guide (2004), which quotes English in-game button/action names ([index](https://www.gry-online.pl/poradniki/knights-of-honor/)).
- **IGRO** = Igromania guide by "Dash", republished on StopGame.ru, Russian ([p.1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie)). Source of Russian terms. Caveat: the author played the licensed Russian disc ("Новый Диск", title «Рыцари чести»), so the Russian terms are probably the localized UI terms. I could not confirm them against the game's text files.
- **VOJ** = Lord Boreal's Newbie Guide, vojska.net ([link](http://www.vojska.net/eng/games/knights-of-honor/guide/)).

---

## 1. Royal Court / Royal Council: slots, hiring, costs and wages, levels, death and aging, loyalty, betrayal

### Takeaway
The court has a hard cap of **9 knight slots** shared by six professions. Hired knights cost about **1000 gold** up front (guides; the manual gives no figure) plus a **progressive per-profession upkeep**. Merchants and royal family members pay no upkeep. Non-Marshal knights level from 0 to 5 stars for **1000 books per star**. Marshals level only through battle experience (up to 18 skill stars). Hired knights never age, but any hire may secretly be an enemy spy.

### Cited Findings

**Slots and structure**
- "Each kingdom can have a maximum of nine knights in the Royal Court"; knights "can have six different professions". The court is the nine slots at the top of the Strategic and Political views, and slot colours show the profession — [MAN p.24](https://store.steampowered.com/manual/25830)
- Each profession has no separate cap: "There's no limit to the number of Knights in a given office, but there can only ever be nine Knights at any one time" — [Gaming Nexus review, 2005](http://www.gamingnexus.com/Article/Knights-of-Honor/Item697.aspx)
- CONFLICT: GameWatcher says "a maximum of ten at any one time" and calls knights "marshals once you promote them" — [GameWatcher](https://www.gamewatcher.com/knights-of-honor/review). This contradicts MAN p.24 (nine) and every other source, so treat it as an error.
- Imprisoned foreign spies and knights **occupy a slot in your Royal Court** — [MAN p.30](https://store.steampowered.com/manual/25830). You need free slots to imprison enemy marshals — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- A campaign always starts with one Marshal, who is guaranteed not to be an enemy spy — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460); [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)

**Hiring flow (MAN p.24)**
1. Click an empty slot. 2. Either click a Prince/King, or click the **Promote** icon to hire a knight. 3. Choose the profession — [MAN p.24](https://store.steampowered.com/manual/25830)
- A hired knight stays in his class for life ("Однажды нанятый герой остается в этом классе до конца своей жизни") — [IGRO p.1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie). Princes and Kings can be recalled and reassigned to other professions — [MAN p.25](https://store.steampowered.com/manual/25830); [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)
- When recruiting marshals, you pick from a province list with the capital at the top — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460). A knight's nationality follows the region (e.g. marshals hired in Valencia are "spanish" if the region file is edited) — [IGN, Modding §3](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)

**Costs**

| Item | Value | Source |
|---|---|---|
| Hire a non-royal knight | 1000 gold | [GRY Marszałek](https://www.gry-online.pl/poradniki/knights-of-honor/marszalek/ze5702) ("1000 sztuk złota + regularna pensja co 5 sekund (kilkadziesiąt sztuk złota)"); [IGRO p.1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie) ("всего за 1000 монет"); [VOJ](http://www.vojska.net/eng/games/knights-of-honor/guide/) ("This will cost £1000") |
| Wage (upkeep) | "several dozen" gold per 5-second economic tick | [GRY Marszałek](https://www.gry-online.pl/poradniki/knights-of-honor/marszalek/ze5702) |
| Upkeep scaling | "The upkeep is progressive, so for each additional knight in a profession, you will pay more. This means that having three Marshals will cost almost twice as much as having a Marshal, a Cleric and a Spy." | [MAN p.43](https://store.steampowered.com/manual/25830) |
| Merchants | No upkeep: "With the exception of Merchants, all knights have an upkeep cost." | [MAN p.24](https://store.steampowered.com/manual/25830); also [GRY Ekonomia](https://www.gry-online.pl/poradniki/knights-of-honor/ekonomia-i-religia/z0570d) ("Płacić trzeba wszystkim specjalistom z naboru za wyjątkiem kupców") |
| Prince/King as knight | Free (no hire cost, no upkeep) | [MAN p.24, p.33](https://store.steampowered.com/manual/25830); [VOJ](http://www.vojska.net/eng/games/knights-of-honor/guide/) |
| Education | 1000 books per star | [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460); [GRY Kupiec/Mnich](https://www.gry-online.pl/poradniki/knights-of-honor/kupiec/zf5703) ("kosztuje zawsze 1000 książek"); [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2); [VOJ](http://www.vojska.net/eng/games/knights-of-honor/guide/) |
| Book and piety stockpile cap | 1000 each | [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460); [IGRO p.1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie) |

- Gaming Nexus states the same scaling: "each additional type of Knight costs more than the previous, so hiring six Merchants can become prohibitive" — [Gaming Nexus](http://www.gamingnexus.com/Article/Knights-of-Honor/Item697.aspx). This contradicts MAN p.24, which says Merchants have no upkeep. The scaling may apply to the hire price rather than upkeep; this is unverified.
- A French Paradox-forum post (seen only as a search snippet, not read in full) mentions a late "counter-espionage" option that makes recruiting an enemy spy nearly impossible, costing roughly 4,000–5,000 per knight. It may be mod or AI-patch content — [Paradox forum thread](https://forum.paradoxplaza.com/forum/threads/knights-of-honor.191805/page-5) (unverified)
- Wealth screen expense lines: Wages, Exotic Goods, Vassal Tributes, Inflation — [GRY Ekonomia](https://www.gry-online.pl/poradniki/knights-of-honor/ekonomia-i-religia/z0570d)

**Levels and experience**
- Clerics, Merchants, Spies, Builders and Landlords can be educated with books up to **5 levels**, shown as stars above the head. More stars mean a bigger governing bonus or a higher success chance — [MAN p.25](https://store.steampowered.com/manual/25830)
- Marshals cannot be educated with books — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460); [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt). Marshals gain experience in battle, with bonus experience for "special achievements, like conquering a province or winning a battle". Each experience level gives one star to spend on a new skill or a skill upgrade — [MAN p.26](https://store.steampowered.com/manual/25830)
- Marshals: maximum 6 skills × 3 levels, so **18 stars** — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460); [MAN p.26](https://store.steampowered.com/manual/25830)
- Knights also gain stars from successful actions: a successful conversion "гарантированная звезда" (guaranteed star) — [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2). VOJ agrees: "Every successful conversion they undertake will grant them one star" — [VOJ](http://www.vojska.net/eng/games/knights-of-honor/guide/)
- Spies "slowly and automatically gain experience once [they have] successfully infiltrated a foreign Royal Court", and gain it much faster on mission success — [MAN p.29](https://store.steampowered.com/manual/25830). Spies can be book-educated only before being sent out — [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2)

**Aging and death**
- Hired knights do not age ("Герои бессмертны... самые ценные бойцы запросто переживают 5–6 поколений государей") — [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2); [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)
- Princes assigned as knights become immune to aging and draw no pay until recalled ("staną się odporni na starzenie") — [GRY Książęta](https://www.gry-online.pl/poradniki/knights-of-honor/ksiazeta/zc5700). The King, and the heir if he is used, still age and die — [Steam thread](https://steamcommunity.com/app/25830/discussions/0/2254559285362407969/)
- A Cleric who becomes Pope or Patriarch loses immortality and begins to age — [MAN p.56–57](https://store.steampowered.com/manual/25830); [GRY Papież](https://www.gry-online.pl/poradniki/knights-of-honor/papiez-i-patriarcha/z15705)
- Death routes: Marshals die or are captured in battle. Spies are captured or executed on failed missions. Other knights die only if the town they govern is taken — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460). Clerics can be lynched during conversions — [VOJ](http://www.vojska.net/eng/games/knights-of-honor/guide/); [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2)
- King age stages: Juvenile → Very Young → Young → Aging → Middle-Age → Aged → Old → Venerable → Death. A new king's age is randomized at accession — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- A king used aggressively in war seemed to die early with an "unexpected death" message (single reader anecdote) — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)

**Exile and recall**
- "A dismissed knight disappears and will never return", while a Prince or King is Called Back to the Throne Room and "will keep the experience they have gained" — [MAN p.25](https://store.steampowered.com/manual/25830)
- A governor's transfer between towns takes time while he "hands over" the post; the first appointment is instant — [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2). A recalled governor returns to court "after some time" — [GRY Mnich](https://www.gry-online.pl/poradniki/knights-of-honor/mnich/z05704)

**Loyalty and betrayal**
- Any hired knight may be an enemy Spy: "beware! The same can happen to you, possibly leaving you to unwittingly hire a Spy as a knight" — [MAN p.29](https://store.steampowered.com/manual/25830). Royal princes are "never spies" ("среди них никогда не будет шпионов") — [IGRO p.5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5)
- CONFLICT: one Steam player says his heir prince turned out to be an enemy spy on becoming king, and his whole court defected — [Steam](https://steamcommunity.com/app/25830/discussions/0/1696046342859774478/). This anecdote contradicts IGRO and is unverified.
- Spontaneous desertion: IGRO once saw a knight desert, possibly tied to his marriage (single anecdote) — [IGRO p.5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5)
- On a heirless death the "most distinguished knights" contest the crown; "the other knights may choose to not accept him as their liege, and will rebel" — [MAN p.33](https://store.steampowered.com/manual/25830). See §8.
- Late game, "9 out of 10 newly hired Knights are enemy spies" (player opinion) — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt). Cheat `showspies` reveals enemy spies in your court — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)

**Russian and Polish names of the professions**

| English (MAN) | Russian (IGRO) | Polish (GRY) |
|---|---|---|
| Knight (generic) | герой | rycerz / specjalista |
| Royal Court | (двор; IGRO says «герои») | Dwór królewski |
| Marshal | полководец (also «маршал» for crusade leaders) | Marszałek |
| Merchant | торговец | Kupiec |
| Cleric | священнослужитель («он же миссионер») | Mnich |
| Landlord | мажордом | Rządca ziemski |
| Builder | зодчий | Budowniczy |
| Spy | шпион | Szpieg |
| Governor | наместник / губернатор | zarządca |
| Kingdom Power | сила державы | potęga królestwa |

Sources: [IGRO p.1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie), [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2), [IGRO p.6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6), [GRY Szpieg](https://www.gry-online.pl/poradniki/knights-of-honor/szpieg/z45708)

### Inferences
- A workable cost model: `hire = 1000g` for non-royals; `upkeep(profession) = base × f(n_in_profession)`, convex in n; Merchants have upkeep 0. Merchants' cost is plausibly the opportunity cost of a slot. The manual's "3 Marshals ≈ 2× (Marshal + Cleric + Spy)" fits upkeep(n) of roughly 1, 2, 3 units for the 1st, 2nd and 3rd knight of a profession (1+2+3 = 6 vs 3×1 = 3). This is an inference, not a datum.
- The 5-second tick (GRY) is the base economic tick; all "per turn" numbers in IGRO are per tick.

### Gaps
- Exact wage values and the progression formula were not found. The defs (`defs/Misc/econst.in2` is named by a Steam user) were not available. Reading them would need a legitimate local install ([Steam thread naming econst.in2](https://steamcommunity.com/app/25830/discussions/0/1621724915766715144/)).
- Whether the 1000-gold hire price is flat or scales with existing knights is unconfirmed (Gaming Nexus vs MAN p.24 wording).
- No source documents a numeric loyalty stat for knights; loyalty appears binary (is or is not a foreign spy).

---

## 2. Knight classes: role, placement, abilities, skills, how skills are gained

### Takeaway
Six professions are distinguished by **where they act**. The Marshal acts on the map as an army leader. Merchants work a trade route or govern. The Spy works abroad or idles at home as counter-espionage. Clerics, Landlords and Builders only work as governors. The King and Princes can fill any profession for free. Only Marshals have a skill tree (23 skills, max 6 per marshal, 3 levels each); the others have a single 0–5 star level.

### Cited Findings

**Profession overview**

| Profession | Where placed | Core function | Action buttons (English UI names) | Sources |
|---|---|---|---|---|
| Marshal | Map unit; leads an army of ≤9 squads + ≤4 siege engines, plus his own 10-man Knight Guard | Only knight who can lead armies and conquer; gains battle XP and skills | (army commands) March, Camp, Fortify, Siege, Board Ship, Build Ship, Land, Stop, Attack | [MAN p.26, p.34, p.64](https://store.steampowered.com/manual/25830); [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460) |
| Merchant | Trade route to a kingdom with a Trade Agreement, OR governor | Gold from trade or import of a Trade Good; as governor, more town gold | Govern province, Trade with kingdom, Educate Merchant, Exile | [MAN p.29](https://store.steampowered.com/manual/25830); [GRY Kupiec](https://www.gry-online.pl/poradniki/knights-of-honor/kupiec/zf5703) |
| Cleric | Governor only ("will need to be assigned to govern a province, or else he will do nothing") | Piety and books; Convert province; Adopt population; can become Pope or Patriarch | Recall Knight, Convert province, Adopt population, Educate cleric, Exile | [GRY Mnich](https://www.gry-online.pl/poradniki/knights-of-honor/mnich/z05704); [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); [MAN p.29, p.46](https://store.steampowered.com/manual/25830) |
| Landlord | Governor only | Food, population growth and cap, siege endurance | Govern province / Recall knight, Educate landlord, Exile | [GRY Rządca](https://www.gry-online.pl/poradniki/knights-of-honor/rzadca-ziemski/z25706); [MAN p.29](https://store.steampowered.com/manual/25830) |
| Builder | Governor only | Workers, so faster construction and village growth | Govern province / Recall knight, Educate, Exile | [GRY Budowniczy](https://www.gry-online.pl/poradniki/knights-of-honor/budowniczy/z35707); [MAN p.30](https://store.steampowered.com/manual/25830) |
| Spy | Sent to infiltrate a foreign court, OR idle at home | Espionage actions abroad; counter-espionage at home | Send to (infiltrate), Recall, Fire/Exile | [MAN p.29, p.53–55](https://store.steampowered.com/manual/25830); [Steam](https://steamcommunity.com/app/25830/discussions/0/364039785169136011/) |

- Governors: "You can assign all types of knights to be governors in your towns, with the exception of Marshals and Spies. A town can only have one governor... Some of the game's functionality will be available to the knights only if they are governors" (e.g. conversion) — [MAN p.46](https://store.steampowered.com/manual/25830)
- Governors join town-defence battles but use town guards instead of knight guards and have no military skills — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- A captured Marshal can be left in prison or ransomed. Captured enemy Marshals can be freed, ransomed or executed — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460); [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2) (release / execute, which worsens relations / sell for gold)

**King and Princes as knights**
- The King can perform any profession and gets extra bonuses: as Marshal his armies get "a considerable boost to their morale"; if he personally enters battle, units who see him get additional morale — [MAN p.32](https://store.steampowered.com/manual/25830)
- A working King cannot father children while away from court (FAQ claim) — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); [GRY Król](https://www.gry-online.pl/poradniki/knights-of-honor/krol/z556fd)
- A Prince "can perform all duties that a regular knight can perform, but without charge". His talents act as his skill in the post (a prince with Espionage talent makes a good spy) — [MAN p.33](https://store.steampowered.com/manual/25830); [GRY Książęta](https://www.gry-online.pl/poradniki/knights-of-honor/ksiazeta/zc5700)
- Educating the King raises all his talents by one star at once (IGRO claim) — [IGRO p.5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5)
- Princesses cannot be knights; "Only men can be used as spies" (player statement) — [Steam](https://steamcommunity.com/app/25830/discussions/0/2254559285362407969/)

**King Talents (five, 0–3 stars, fixed at birth)**

| Talent (EN) | Russian (IGRO) | Polish (GRY) | Effect | Sources |
|---|---|---|---|---|
| Economy | экономика | Zmysł ekonomiczny | Kingdom income bonus, better as Merchant; about +10 gold per 5 s per star (≈+10/+20/+30) | [MAN p.32](https://store.steampowered.com/manual/25830); [GRY Ekonomia](https://www.gry-online.pl/poradniki/knights-of-honor/ekonomia-i-religia/z0570d) |
| Diplomacy | политика | Zmysł dyplomatyczny | Affects all diplomatic decisions; proposals accepted more easily. IGN adds "relationships improved over time" | [MAN p.32](https://store.steampowered.com/manual/25830); [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460) |
| Warfare | стратегия | Zmysł taktyczny | MAN: "All of your armies receive a morale bonus". CONFLICT: GRY says it matters ONLY when the King leads as Marshal | [MAN p.32](https://store.steampowered.com/manual/25830); [GRY Król](https://www.gry-online.pl/poradniki/knights-of-honor/krol/z556fd) |
| Espionage | разведка | Szpiegostwo | Raises success chance for all spies, including counter-espionage and infiltration speed | [MAN p.32](https://store.steampowered.com/manual/25830); [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460) |
| Religion | религия | Pobożność | Speeds conversion and improves Clerics | [MAN p.32](https://store.steampowered.com/manual/25830) |

- With 0 Diplomacy stars, only a huge kingdom at +5 Kingdom Power gets listened to (opinion) — [IGRO p.5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5). Patch 1.05 "King's bonus reduced" — [IGN §VIII](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)

**Marshal skills (complete list, 23)**
Gained only through battle XP: one star per level; a skill or skill level costs one star; skills cannot be unlearned — [MAN p.26](https://store.steampowered.com/manual/25830); [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460). The skill menu opens by sending the marshal to a castle and clicking the arrow beside his portrait — [GRY Marszałek](https://www.gry-online.pl/poradniki/knights-of-honor/marszalek/ze5702). Values L1/L2/L3 come from [GRY Marszałek](https://www.gry-online.pl/poradniki/knights-of-honor/marszalek/ze5702) and [IGRO p.7](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p7), which agree with each other. IGN (v1.05) differences are noted.

| EN name (MAN spelling) | RU (IGRO) | L1 / L2 / L3 effect | Notes / conflicts |
|---|---|---|---|
| Leadership | Отец солдат | army morale +1 / +2 / +3 | |
| Dread | Внушает трепет | enemy morale −1 / −2 / −3 | |
| Sword Mastery | Мастер меча | sword units XP +50% / +100% / +200% | IGN swaps sword and ranged wording (typo); IGN adds a reduced XP penalty on refill |
| Archery Master(y) | Мастер лука | ranged XP +50/100/200%; arrows +20/30/50%; at L3 no friendly fire | IGN: at L3 friendly-fire damage halved. Patch 1.05: "Archer Mastery skill now does not prevent friendly fire" |
| Cavalry Master(y) | Всадник | mounted XP +50 / 100 / 200% | |
| Spear Mastery | Мастер копья | spear XP +50 / 100 / 200% | |
| Learning | Сметливый | marshal XP +20% / +50% / +100% | CONFLICT: IGN gives +50/100/200% |
| Engineering | Инженер | L1 ballistas and rams; L2 catapults; L3 trebuchets | Without it, only laddermen ([FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)) |
| Ballistics | Знаток баллистики | siege and ranged damage +25% / +50% / +100% | CONFLICT: IGN (v1.05) gives +10/20/40%; patch 1.05 "Balistic skill bonus decreased from 200% to 40%" |
| Strategist | Стратег | strategic march speed +10% / +20% / +50% | |
| Healer | Целитель | recover 20% / 40% / 70% of losses | IGN: only if victorious |
| Conqueror | Завоеватель | morale +1 / +2 / +3 on enemy territory | |
| Admiral | Адмирал | sea battle +25/50/100%; fleet morale +2/+3/+4; can build ships anywhere on the coast | IGN adds sea speed +10/20/50%. GRY lists only morale +1/2/3 |
| Enforcer | Вымогатель | plunder speed +20/50/100%; loot +700 / +1000 / +2000 gold | |
| Tactics | Тактик | +50% / +100% / +200% attack and defence in camp assault, river crossing and landings; L1 unlocks fortified camp (it shoots arrows) | |
| Jousting | Мастер ристалищ | Knight Guard melee +10% / +30% / +50% | |
| Endurance | Выносливость | stamina +10% / +20% / +30% | |
| Night Stalker | Крадущийся в ночи | night attack +10% / +30% / +50% | |
| Logistics | Хозяйственник | food consumption −10% / −20% / −50% | |
| Siegecraft | Мастер осады | siege losses −10% / −20% / −50% | GRY words it as "+10/20/50% siege effectiveness"; IGN says "reduces siege attrition damage" |
| Iron Fist ("Fist" in MAN) | Стальной кулак | attack vs rebels +10% / +30% / +50% | |
| Manoeuvre | Мастер маневра | battle movement +5% / +8% / +12% | |
| Fanatic | Фанатик | morale vs other religions +1 / +3 / +6 | |

- Marshals gain XP "whether he wins or loses (as long as he survives)" — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt). IGN adds "as long as he killed some foes and survives" — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- Rebel leaders do not learn skills; they gain attack bonus per star — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)

**Non-Marshal "skills"**: a single 0–5 star level; there are no named skill trees. Per-star governor effects are tabulated in §3 — [MAN p.25](https://store.steampowered.com/manual/25830)

**Special statuses reachable by knights**: Pope (5-star Catholic Cleric, by election), Patriarch (5-star non-royal Orthodox Cleric, on declaring independence), Crusader (Marshal chosen by the Pope), Puppet King and Rebel leader (infiltrated spies) — [MAN p.53–57](https://store.steampowered.com/manual/25830)

### Inferences
- For implementation, class = {Marshal: map unit + skill tree}, {Merchant: route or governor}, {Cleric, Landlord, Builder: governor only}, {Spy: abroad or idle}. One `level 0..5` field covers all non-marshals; Marshals carry `stars_unspent` and `skills[6] = (id, level 1..3)`.
- The many conflicting skill numbers come from patch 1.03 → 1.05 rebalancing. IGRO and GRY (both 2004) reflect pre-1.05 values; IGN reflects 1.05.

### Gaps
- The XP-per-level curve for Marshals and the XP awarded per battle or conquest were not found.
- Exact landlord and builder governing values beyond the IGN table (below) were not found.

---

## 3. Governors: per-class bonuses by star level

### Takeaway
Governing is a per-province bonus that scales with stars. Merchants add gold, Clerics add piety and books (and enable conversion and adoption), Landlords add food, growth and siege endurance, and Builders add workers. Only one governor per town is allowed. Experienced players often rate Merchant-governor and Landlord weak compared with trade routes and Marshals.

### Cited Findings
Per-star bonuses as given by [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460) (v1.05; values look def-file derived; the "(?)" is in the original):

| Stars | Merchant governor | Cleric governor | Landlord governor | Builder governor |
|---|---|---|---|---|
| 0 | +1 gold | +1 piety, +1 book | +1 food | +1 worker |
| 1 | +2 gold | +2 piety | +2 food | +2 workers |
| 2 | +3 gold | +3 piety, +3 books with Library | +3 food | +3 workers, upgrades 120% faster |
| 3 | +1 gold in all villages | +1 piety in all monasteries | +1 food in all farms; birthrate +200% | +1 worker in all villages; upgrades 150% faster |
| 4 | +4 gold | +1 piety, +20 happiness (?) | +2 food in all farms; max population +150% | +4 workers |
| 5 | +1 gold in all rural areas; +3 per Trade Good made in town | +2 piety in all monasteries; +10 books with University | sieges endured twice as long | +2 workers in all villages |

- Merchant governor "increases your gold income"; Landlord "allows you to have more population... which means a higher tax income"; Builder: "how many workers will depend on the builder level" — [MAN p.29–30](https://store.steampowered.com/manual/25830)
- A governing Cleric writes about 1 book per tick ("будет писать за 1 книге за ход") — [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2)
- A Patriarch as governor "will perform his duties far better than an ordinary Cleric" — [MAN p.57](https://store.steampowered.com/manual/25830)
- A Builder also accelerates village development, i.e. village upgrades to level 3 (max) — [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2); [IGRO p.1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie) (max village level 3)
- GRY calls merchant governing "mało przydatna" (barely useful) versus trade — [GRY Kupiec](https://www.gry-online.pl/poradniki/knights-of-honor/kupiec/zf5703). A Steam player says Landlords and Builders are rarely worth a slot — [Steam "Governors suck?"](https://steamcommunity.com/app/25830/discussions/0/558752451195728061/)
- A newly conquered province should get a Cleric governor to adopt the population — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- The governor is shown on the town screen opposite the deployed Marshal — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460). Hotkeys A/T sort the town list alphabetically or by capture time when assigning a governor — [MAN p.65](https://store.steampowered.com/manual/25830)

### Inferences
- Bonuses alternate between flat town bonuses (even stars) and per-rural-tile bonuses (stars 3 and 5). That suggests the defs hold a `level → {base_bonus, villages_bonus, ...}` table in the same notation as `buildings.in2` (`base_bonus`, `villages_bonus`, `zones_bonus`), which IGN shows elsewhere.

### Gaps
- The Spy and Marshal cannot govern ([MAN p.46](https://store.steampowered.com/manual/25830)), so no table applies to them.
- The "+20 happiness (?)" at Cleric 4★ is flagged as uncertain by the IGN author himself.

---

## 4. Trade: merchants, agreements, routes, income, imports, commerce buildings

### Takeaway
Trade needs a **Trade Agreement**, which is also the first rung of the diplomacy ladder, plus **one Merchant per route**. The Merchant trades either for gold or to import one Trade Good the partner produces. Income depends on the merchant's stars, the King's Economy talent, the partner's size and wealth ("Trade Potential"), the relationship, distance, the partner's goods, and your markets and merchant guilds. Silk Route doubles it. Exotic Goods come only through an Admiralty.

### Cited Findings
- Trade agreement: "enables you to trade with a given kingdom. It establishes a trade route... If you assign a Merchant to this route, he can either trade for gold or import goods" — [MAN p.51](https://store.steampowered.com/manual/25830)
- Importing: if you cannot produce a Trade Good, find a producer through the Province Feature and Goods filter, sign a Trade Agreement, and "send a Merchant to import the needed product" — [MAN p.48](https://store.steampowered.com/manual/25830)
- "jeden kupiec może obsługiwać tylko jeden szlak handlowy" (one merchant per route) — [GRY Dyplomacja i handel](https://www.gry-online.pl/poradniki/knights-of-honor/dyplomacja-i-handel/z1570e)
- The Economic Information screen has a **"Trade Potential"** field: the maximum gold obtainable from trade with that kingdom — [GRY Dyplomacja i handel](https://www.gry-online.pl/poradniki/knights-of-honor/dyplomacja-i-handel/z1570e). Hovering over a Merchant shows that route's income — [MAN p.43](https://store.steampowered.com/manual/25830)
- Income factors: "the skill of your Merchant, how developed the counterpart is, the relationship between you [and] that country, what Trade Goods and Exotic Goods they have, and the number of markets and merchant guilds built" — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460). FAQ06 adds "how powerful your counterpart is" and the King's Economy — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)
- Distance: "distance as well as how rich the trade partner is determines how valuable the route is" — [GameWatcher](https://www.gamewatcher.com/knights-of-honor/review). Farther partners pay more ("выбирайте тех, кто подальше. Доходы от них будут побольше") — [IGRO p.6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6). GRY recommends distant, high-potential partners but explains it by their being slower to become war targets — [GRY](https://www.gry-online.pl/poradniki/knights-of-honor/dyplomacja-i-handel/z1570e)
- Big kingdoms gain little from trading with small ones — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt). Early game "only 4 nations that are high gold trade value" (player claim) — [Steam](https://steamcommunity.com/app/25830/discussions/0/558752451195728061/)
- **Silk Route** advantage "Doubles the income of all Merchants"; requires Horses, Wool, Hides, Honey, Wax, Linen, Silk, Ivory — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460); RU «Шелковый путь» — [IGRO p.4](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p4)
- Patch 1.05: "Merchants' income reduced" — [IGN §VIII](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- Breaking trade ("Cease trading") ruins relations — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460); [GRY](https://www.gry-online.pl/poradniki/knights-of-honor/dyplomacja-i-handel/z1570e)
- An active trade route raises rumour accuracy about the partner and "may affect the chance of spies being exposed" — [MAN p.21](https://store.steampowered.com/manual/25830); [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- Exotic Goods (Gemstones, Silk, Ebony, Ivory, Spices, Sugar, Amber) can be imported only by towns with an **Admiralty**, via the town's anchor icon, and cost money; all 7 need at least 7 coastal provinces — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460); [MAN p.48](https://store.steampowered.com/manual/25830). One per port town after paying **5000 gold** — [IGRO p.1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie). They show as a recurring "Exotic Goods" expense line — [GRY Ekonomia](https://www.gry-online.pl/poradniki/knights-of-honor/ekonomia-i-religia/z0570d)
- Trade Goods (19): Wine, Wax, Honey, Linen, Ink, Dyes, Clothes, Silver, Parchment, Horses, Wool, Hides, Leather, Meat, Salt, Statues, Columns, Tackling, Illustrated Books — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- Coastal villages earn gold from trade — [MAN p.46](https://store.steampowered.com/manual/25830)
- Income sources on the wealth screen: Tax Income, Town Tributes, Trade Routes, Vassal Tributes, King Bonus, Religion, Kingdom Power (+5 KP ≈ 185 gold per 5 s) — [GRY Ekonomia](https://www.gry-online.pl/poradniki/knights-of-honor/ekonomia-i-religia/z0570d)
- Inflation: MAN says it appears "when the gold in your treasury is much greater than the gross income" — [MAN p.43](https://store.steampowered.com/manual/25830). GRY gives a threshold of about 28,000 ± 2,000 gold — [GRY](https://www.gry-online.pl/poradniki/knights-of-honor/ekonomia-i-religia/z0570d). Late game (income >2000/tick) inflation makes merchants marginal — [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2)
- AI may demand tribute before signing a trade agreement — [Worthplaying](https://worthplaying.com/article/2004/12/11/reviews/21154/)
- Commerce buildings named in sources: Market, Merchant Guild (hard requirements, only about 4–5 buildable in Europe), Taxcollector's Office (800 gold, +1 gold base, −1 happiness), Admiralty — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460); [IGRO p.1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie)
- Spy-Merchant actions **Sabotage Trade Route** and **Steal Gold** target this system — [MAN p.54](https://store.steampowered.com/manual/25830)

### Inferences
- A defensible re-implementation: `route_gold = f(partner_trade_potential) × g(relationship) × h(distance) × (1 + a·merchant_stars + b·king_economy) × (Silk Route ? 2 : 1)`, capped by Trade Potential. Trade Potential likely derives from the partner's provinces, goods and markets or guilds. This is a design inference.

### Gaps
- No exact trade formula, Trade Potential formula or import upkeep figures were found.

---

## 5. Espionage: infiltration, actions by host profession, detection, capture, puppet kings

### Takeaway
A Spy is sent to a target court and waits until the target hires a knight; each hire may be him, faster with more stars. He then acts with the **profession the enemy gave him**, which defines his action menu. Success depends on spy stars, the King's Espionage talent, an enemy idle counter-spy, Secret Order (+10%), and your princess married into that court. Failure means capture, then ransom or abandonment; the captor may torture, which costs Kingdom Power.

### Cited Findings

**Infiltration**
- "Every time the enemy hires a knight in his court, there is a chance that this knight will be your Spy. The more experienced he is, the faster this will happen. However, it is possible that the court may choose to wait some time before assigning new knights." An eye icon shows under the portrait while infiltrating; on success "you will be notified" and the icon changes to the assumed profession — [MAN p.53](https://store.steampowered.com/manual/25830)
- Mechanic per IGRO: the spy "pushes aside the queue of knights ready for hire and becomes first in that queue" ("распихивает очередь героев, готовых к найму, и становится первым") — [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2)
- Infiltration is faster with higher spy skill and King Espionage, and "will take forever if the enemy court is full" — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460). AI courts often hire below 9 or churn knights, which gives openings — [GRY Szpieg](https://www.gry-online.pl/poradniki/knights-of-honor/szpieg/z45708)
- Most likely host profession is Marshal "since marshals die often and they recruit new guys". The AI rarely hires Landlords or Builders — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460); [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)
- A spy may stay dormant indefinitely, obeying the host until activated ("мина замедленного действия") — [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2). He remains undetected as long as he does not attempt schemes — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)
- A spy infiltrated in a court improves "Valuable Rumours" accuracy (spy reports) — [MAN p.21](https://store.steampowered.com/manual/25830); [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- If your spy is hired as a Spy by the target, the target can send him to infiltrate you; per IGRO he "returns home awaiting orders" — [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2)

**Action table** (English names from [MAN p.53–55](https://store.steampowered.com/manual/25830), cross-checked with [GRY Szpieg](https://www.gry-online.pl/poradniki/knights-of-honor/szpieg/z45708) and [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460))

| Host profession / state | Action | Effect (MAN wording unless noted) |
|---|---|---|
| Marshal | **Peace Persuasion** | "The spy will persuade the other ruler to offer you peace." |
| Marshal | **Instigate Army Revolt** | "turn all of the other kingdom's armies into rebel armies which then start to fight their former ruler." Rebel marshals become Famous Rebels ([IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2)) |
| Marshal who is Crusader | **Divert Crusade** | redirect the crusade against someone else |
| Marshal who is rebel | **Invade** | order the rebel army to invade a specific province |
| Merchant | **Steal Gold** | steal from the host treasury ("steal all of that Kingdom's treasure" — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); amount unspecified) |
| Merchant (trading) | **Sabotage Trade Route** | the host's trading partner cancels its trade agreement |
| Merchant | **Arrange Annexation** | annex ALL host lands; only if host is smaller than you or your vassal (IGN adds: must share borders) |
| Cleric (not governing) | **Propagate Culture** | raises nostalgia in all **border** provinces of the host (GRY: all provinces; IGRO: requires a common border) |
| Cleric (governing) | **Spread Heresy** | governed province becomes Pagan |
| Cleric (governing) | **Spread Religion** | governed province adopts your religion |
| Cleric who is Pope | **Excommunicate** | excommunicate a kingdom for you |
| Cleric infiltrated into the Papacy and elected Pope | **Preach Crusade** | call a crusade against a kingdom |
| Builder / Landlord / Merchant / Cleric (governing) | **Hand over Town** | town passes to you without a fight; IGRO says it can also be surrendered to your besiegers |
| Builder / Landlord / Merchant / Cleric (governing) | **Claim Independency** | province secedes; the spy becomes king of a new kingdom whose "relationship towards you will be very good" |
| Spy (idle) | **Assassinate King** | attempt to kill the ruler (hardest) |
| Spy (idle) | **Assassinate Royal Family** | attempt to kill a royal (prince or princess; princess easier than prince per [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)) |
| Spy | **Nasty Gossip** | the host breaks all agreements with you, so you can attack without the KP drop of breaking agreements yourself. IGN calls it "ruin relationships" |
| Puppet King | **Declare War** | the puppet declares war on another kingdom |
| Puppet King | **Hand over Crown** | all the puppet's lands fall to your kingdom |

- How a spy becomes King: either via Claim Independency, or when the host king "dies and there are no heirs" and the spy wins the court contest — [MAN p.53](https://store.steampowered.com/manual/25830); [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460). After independence, "через некоторое время у шпиона восстанавливается лояльность" (after some time loyalty recovers) and you can order him to hand over the crown — [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2)
- Combo: marry a princess to a king, then assassinate him to trigger land claims — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2). A claim also arises when the other ruler dies "of natural causes or covert action by one of your spies" — [MAN p.51](https://store.steampowered.com/manual/25830)

**Success modifiers**
- Spy skill level; King's Espionage talent; whether the enemy court has a spy; "Trading merchants and foreign princesses married into both courts may also affect the results" — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- Princess: "When you marry off a Princess, you will get a hefty bonus on all espionage activities in that kingdom. The bonus increases greatly should the Princess become Queen" — [MAN p.34](https://store.steampowered.com/manual/25830). The Queen gives "better chances for espionage on your behalf" — [MAN p.33](https://store.steampowered.com/manual/25830)
- **Secret Order** advantage: spies' success +10%; requires Silver, Parchment, Ink, Wine, Clothes, Gemstones (RU «Тайный орден») — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460); [IGRO p.4](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p4)
- Mission difficulty: assassinating a King is "extremely hard"; gossip is easy — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt). Army revolt has low odds even at 5★ ("но и у него они не очень-то высоки") — [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2)
- Re-sending a spy into a court where he just committed a crime gets him caught "for previous crimes" — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)

**Counter-espionage and detection**
- "You can protect your court from enemy spies by keeping a spy unassigned. Only when staying in the court will he actively search for enemy spies and inform you of their presence. The more experienced he is, the greater the chances are that he will detect foreign spies" — [MAN p.55](https://store.steampowered.com/manual/25830)
- A 5★ home spy "will catch any Spy attempting to do harmful schemes" (player claim) — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt). The King himself can be the home spy (3★ Espionage recommended) — [GRY Król](https://www.gry-online.pl/poradniki/knights-of-honor/krol/z556fd)

**Capture and prisoners**
- A failed or revealed spy "may be captured... you will either have to ransom him out or deny any connection with him" — [MAN p.55](https://store.steampowered.com/manual/25830)
- The captor may release, kill or hold for ransom. If the spy's origin is unknown he can be tortured, which "may kill the Spy", worsens relations with his kingdom and drops "Kingdom Power by a significant amount" — [MAN p.30](https://store.steampowered.com/manual/25830). Each torture costs −1 Kingdom Power — [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2). After torture reveals the sender you can "officially declare war on the spy's kingdom" — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- An ally once offered "a huge sum for his safe return" (ransom flow) — [Worthplaying](https://worthplaying.com/article/2004/12/11/reviews/21154/)
- After an Army Revolt the troops still exist and can be re-hired by a marshal "like mercenaries, but free" (player memory; unverified) — [Steam](https://steamcommunity.com/app/25830/discussions/0/2254559285362407969/)

### Inferences
- The model is "sleeper agents in a hiring pool". `P(next hire is spy_k) ∝ stars_k × king_espionage_k`, gated by the target hiring at all; `P(success) = base(action) + w1·stars + w2·king_esp + princess/queen bonus + SecretOrder 10% − w3·defender_idle_spy_stars`. The weights are unknown.

### Gaps
- No numeric base chances per action, steal-gold amount, or detection formula were found. Whether a royal prince can ever be a foreign spy is disputed (IGRO "never" vs a Steam anecdote).

---

## 6. Clergy: clerics, books, piety, conversion, adoption, crusades, Pope and Patriarch

### Takeaway
Clerics act only as governors. **Adopt Population** costs 1000 books and wipes conquest nostalgia. **Convert Province** costs piety (about 1000) plus gold, is risky, and is easier with stars, a high Religion talent, and demolished rival churches. A 5★ Cleric can be elected **Pope** (Catholic: excommunicate, crusades) or made **Patriarch** (Orthodox independence from Byzantium). Muslims have **Jihad**; Pagans have nothing and cannot hire Clerics.

### Cited Findings
- Convert province: only while governing — [MAN p.46](https://store.steampowered.com/manual/25830). It costs 1000 piety plus some gold, depending on your religion's strength vs the province's; it takes time, can fail and can kill the cleric; use ≥2★ clerics; success gives a guaranteed star — [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2). Demolish Churches or Mosques first because they make conversion harder — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- Adopt population: 1000 books (IGN and IGRO). Effect: "erases the −10 Nostalgia unhappiness immediately" — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460). CONFLICT: GRY says nostalgia "spada o około 20 punktów" (falls by about 20) — [GRY Mnich](https://www.gry-online.pl/poradniki/knights-of-honor/mnich/z05704); VOJ says "by a few points". It can cost less than 1000 if loyalty to the old ruler has decayed through building or repeated changes of hands; after adoption, Loyalists appear only if you lose the province — [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2). RU: ассимиляция (adopt), обращение (convert), ностальгия
- Different religion: about −10 happiness in the province (player) — [Steam](https://steamcommunity.com/app/25830/discussions/0/558752451195728061/); qualitatively in [MAN p.57](https://store.steampowered.com/manual/25830)

**Religion modifiers**

| Religion state | Gold | Books | Piety | Morale | Special | Sources |
|---|---|---|---|---|---|---|
| Catholic | +30% | 0 | 0 | 0 | Donate to Pope (1000 piety + much gold; improves relations with all Catholics); crusades | [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460); [GRY](https://www.gry-online.pl/poradniki/knights-of-honor/ekonomia-i-religia/z0570d) |
| Catholic, excommunicated | 0 | 0 | 0 | −2 | Ask forgiveness (same as donate) | [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460) |
| Orthodox, subordinate to Byzantium | +10% | 0 | +30% | −3 | Pays Byzantium | [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460); [MAN p.56](https://store.steampowered.com/manual/25830) |
| Orthodox, independent | 0 | +30% | 0 | 0 | Needs a living Patriarch | [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460); [MAN p.56](https://store.steampowered.com/manual/25830) |
| Muslim | 0 | 0 | 0 | +3 | Jihad | [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460) |
| Pagan | −30% | 0 | no piety | +2 | Cannot hire Clerics | [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460); [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt) |

- The orthodox tribute to Byzantium is "20%" per FAQ06 (unverified figure). Byzantium gets "a constant payment from all subordinated Orthodox kingdoms" — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); [MAN p.56](https://store.steampowered.com/manual/25830)
- **Pope**: on the Pope's death, "a new one is elected from all available Clerics in all Royal courts from all catholic kingdoms. The stronger the kingdom and the higher the Cleric's level the better the chance". If yours, you can excommunicate and call crusades, but abuse angers the Pope — [MAN p.57](https://store.steampowered.com/manual/25830). The Papal States is "the only unplayable kingdom" — [MAN p.57](https://store.steampowered.com/manual/25830). Needs 5★ — [GRY Papież](https://www.gry-online.pl/poradniki/knights-of-honor/papiez-i-patriarcha/z15705)
- The Pope may leave your court and excommunicate you if abused — [VOJ](http://www.vojska.net/eng/games/knights-of-honor/guide/). Excommunication: lose bonuses; Catholics attack without penalty; crusades possible — [MAN p.56](https://store.steampowered.com/manual/25830). Aggressively attacking pious Catholic kingdoms gets you excommunicated — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460). In practice it is "смерть": neighbours pile in — [IGRO p.5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5)
- **Crusades**: the Pope picks a Marshal (any Catholic kingdom's) to lead a crusade against non-Catholic or excommunicated kingdoms. Pre-1.05, accepting meant losing him forever. In 1.05 his army is left in a camp to be re-taken for free. Declining with a highly skilled marshal risks excommunication. A successful crusader can sack and move on, or make the captured town a new kingdom vassal to you. The crusade can be called off; the Crusader army marches uncontrollably — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460); [MAN p.42](https://store.steampowered.com/manual/25830). Capturing Rome destroys the Papacy and ends crusades and donations; all Catholics declare war. A Catholic player can restore it — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- **Patriarch / Claim Independency** (fist icon): needs a 5★ Cleric who is not royal. Byzantium immediately declares war. Kneeling again restores peace but the Patriarch vanishes. On the Patriarch's death without a 5★ replacement, the church reverts to subordination — [MAN p.56](https://store.steampowered.com/manual/25830); [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- **Jihad** (two-scimitars icon): "rebel armies spawn at the Mosques and attack any infidel army within the kingdom's territory"; defensive only — [MAN p.56](https://store.steampowered.com/manual/25830). It costs gold and piety, stops piety income and lowers KP — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt); [IGRO p.5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5); [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- **Change state religion**: needs "enough provinces" of that religion; costs gold and piety; Kingdom Power drops "dramatically"; Paganism cannot be adopted — [MAN p.57](https://store.steampowered.com/manual/25830). The threshold is ≥30% of provinces — [IGRO p.5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5). Pagan provinces of other religions auto-revert over time. AI pagan kings with a "Religious" personality adopt a religion — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- Piety uses: taking over a town's authority, raising Kingdom Power, conversion, donations — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- Excommunicated or independent states show flaming religious icons — [MAN p.57](https://store.steampowered.com/manual/25830)

### Inferences
- Clergy splits into two resource sinks: books (Adopt; education) and piety (Convert; Kingdom Power; donations). Both are capped at 1000, so each action is roughly "one full bar". A port can model Convert as a timed job with `P(success)` rising with cleric stars and the King's Religion talent, and falling with rival religious buildings, plus `P(death)` on failure.
- Pope election = a weighted lottery over all 5★ Catholic court clerics, with weight ∝ kingdom strength × cleric level (MAN wording).

### Gaps
- Conversion success formula and death probability were not found. Exact Pope-donation gold cost is unknown ("lots of gold").

---

## 7. Diplomacy: actions, relations, AI personality, betrayal and reputation, vassals, the Emperor title

### Takeaway
Diplomacy runs through an **Audience Window** opened from a ruler's portrait, with **Offer** and **Demand**. Agreements form a strict ladder: **Trade → Non-Aggression → Alliance**. The tradeable "assets" are Gold, Land, Royal Wedding and Vassalage. War allows only peace talks (White Peace or Tribute). Breaking pacts costs Kingdom Power. Vassals pay 50% of income and lose their own foreign policy. The game is won by **Ultimate Emperor** election (top 7 kingdoms: 2 candidates, 5 electors) or by claiming the title.

### Cited Findings

**Action matrix** ([MAN p.51–52](https://store.steampowered.com/manual/25830))

| Current stance | Options |
|---|---|
| At peace | Offer gift (gold or land); propose Royal Wedding; propose Trade Agreement; Demand an attack on another kingdom; Demand they break off relations with another kingdom; Break off all relations (KP drop); Declare War |
| Existing Trade Agreement | As at peace, plus offer Pact of Non-Aggression |
| Existing Pact of Non-Aggression | As above, plus offer Alliance Pact (breaking agreements drops KP) |
| Existing Alliance Pact | Invoke alliance to make the ally attack someone you are at war with |
| You are a vassal | Only option: declare independence (automatic war with overlord) |
| At war | Only a peace proposal: **White Peace** or **Tribute** (offer or demand one or several assets) |

- IGN's version adds Demand gold or land at peace, and at war Demand tribute including "attack or break agreements with another kingdom"; the losing side can offer vassalage — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460). GRY lists treaties as Peace, Non-Agression, Trade Rights, Royal Marriage, Alliance, plus Vassalage offered via peace — [GRY Dyplomacja](https://www.gry-online.pl/poradniki/knights-of-honor/dyplomacja-i-handel/z1570e)
- Diplomatic assets: **Gold** (preset amounts, more pleases more); **Land** (you can give all but one province; you can demand land unless they have one left; a capital cannot be offered or demanded per [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)); **Royal Wedding** (makes kingdoms kin, a large relation boost, creates claim rights); **Vassalage** — [MAN p.51–52](https://store.steampowered.com/manual/25830)
- Prerequisites: NAP requires a Trade Agreement; Alliance requires Trade + NAP. Breaking a NAP: KP penalty and "all kingdoms will regard you as less trustworthy". Breaking an Alliance: "severe penalty" and "much less trustworthy" — [MAN p.51](https://store.steampowered.com/manual/25830)
- You cannot invade without declaring war first; conquering an enemy makes his friends dislike you — [MAN p.48](https://store.steampowered.com/manual/25830). Attacking a kingdom makes its allies hate you and its enemies like you — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- Declining an ally's call to attack breaks the pact; unfavourable acts against kin and allies are "unhonourable" and cost KP — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460). IGRO lost up to 8 KP at once for refusing alliance war calls. CONFLICT: IGRO also says declining a non-ally's war invitation costs nothing — [IGRO p.6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6)
- Alliance benefits: free movement through each other's lands and requesting military help — [GRY](https://www.gry-online.pl/poradniki/knights-of-honor/dyplomacja-i-handel/z1570e). An invoked ally (Norway) sent an army within minutes — [Worthplaying](https://worthplaying.com/article/2004/12/11/reviews/21154/)
- "Bribe other countries to attack your enemies" exists (gold plus Demand attack) — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)

**Relationship and reputation**
- "The relationship is the foundation of all politics... will change dynamically with every action you take and sometimes even without your involvement. Other kings' decisions mostly depend on their relations with you." A good relation does not imply peace; a poor relation plus an offence probably means war — [MAN p.50](https://store.steampowered.com/manual/25830)
- Royal marriage acceptance depends on Kingdom Power, relationship, respect, relative province count, number of backstabbed allies, number of children on both sides, and the King's Diplomacy — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)
- Kingdom Power (−5..+5) affects AI respect and trade or peace acceptance; dishonourable acts "greatly hurt" it — [MAN p.44](https://store.steampowered.com/manual/25830); [IGRO p.6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6). A rejected marriage land claim lowers KP — [VOJ](http://www.vojska.net/eng/games/knights-of-honor/guide/)
- Same-religion kingdoms keep at least lukewarm relations; starting relations vary between games — [Worthplaying](https://worthplaying.com/article/2004/12/11/reviews/21154/)
- Players name top relation states "harmonious" and "united" (exact UI wording unverified). Harmonious is reached via marriage or high-value gifts — [Steam "Winning Vote"](https://steamcommunity.com/app/25830/discussions/0/458604254419301871/); [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- Stances shown: at war, at peace, kin, trading, non-aggression, allied — [MAN p.50](https://store.steampowered.com/manual/25830)

**AI personalities** (each ruler has traits shown on the political panel; they drive diplomatic and military decisions) — [MAN p.49–50](https://store.steampowered.com/manual/25830)

| Trait | Behaviour |
|---|---|
| Ungrateful | asks for more tribute rather than doing good deeds |
| Ruthless | breaks agreements and promises; plunders more |
| Militarist | goes to war; reluctant to accept peace |
| Timid | underestimates himself; easier to persuade; meeker language |
| Greedy | buys cheap, sells dear; negotiates terms |
| Honourable | keeps promises; more upset by broken promises |
| Grateful | improves relations with gift-givers and do-gooders |
| Religious | focuses on religion; prefers co-religionists |
| Arrogant | overestimates himself; less afraid; rude |
| Expansionist | pays more for land, rarely gives land; upset by losing land |
| Pacifist | quick to accept peace; hesitates to go to war |

- Personalities are random at game start or on accession, so a "pacifist Temujin" is possible — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- Difficulty: on Hard the AI is more aggressive and more hostile as you grow. AI income is 125% (Normal) or 150% (Hard). The top-5 AI kingdoms get +10/+20 defence on home soil — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- AI behaviours seen: wars "financed" by your enemies; AI usually accepts an immediate peace counter-offer; letters from rulers explaining war declarations — [IGRO p.6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6). Early-game gold demands are often paid — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)

**Vassals**
- "If a kingdom is a vassal, it cannot follow a diplomacy that is different from its patron. The only option... is to declare independence, in which case war is declared on the former sovereign. Being a vassal also means paying 50% of one's total income to the overlord" — [MAN p.50](https://store.steampowered.com/manual/25830). CONFLICT/nuance: GRY says the vassal tribute "depends on the vassal's power" — [GRY Ekonomia](https://www.gry-online.pl/poradniki/knights-of-honor/ekonomia-i-religia/z0570d)
- Starting vassal ties are defined in `maps/europe/map/vassals.ini` (`[1000_vassal_of]` etc.) — [IGN Modding](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- Spy-Merchant "Arrange Annexation" works on vassals — [MAN p.54](https://store.steampowered.com/manual/25830)

**Marriage claims**
- Marrying your Prince into a foreign house gives a claim of **1–3 provinces** when their king dies; your Prince must be alive. If you don't claim, your relation with them rises. If they claim from you and you refuse, they go to war — [MAN p.33](https://store.steampowered.com/manual/25830)
- A small heirless kingdom can pass entirely — [IGRO p.5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5)

**Ultimate Emperor of Europe**
- "Once in a while, the seven most important kingdoms in Europe are ranked. The rulers of the first two kingdoms will become candidates and the five others will be the voters." Candidates can accept or decline nomination; electors can abstain; tooltips show each vote's reason. The loser either accepts, losing the game, or declines and goes to war "with all who voted for the elected ruler" — [MAN p.10](https://store.steampowered.com/manual/25830)
- Claim the title any time from the Royal Dynasty window (manual election). Total conquest also wins — [MAN p.10, p.18](https://store.steampowered.com/manual/25830). A failed claim leads to war with the largest nations — [Steam](https://steamcommunity.com/app/25830/discussions/0/458604254419301871/)
- Patch 1.05: "the nominees' votes no longer count. People will vote for you when they are either your vassals or allies or kin (need good relationships too)" — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- CONFLICT (player reports): a claim needs "2/3rds of the votes (6 kings will vote, meaning you'll need 4)"; another player says "7 electors... 5 is the event" — [Steam](https://steamcommunity.com/app/25830/discussions/0/458604254419301871/). These differ from MAN (5 voters at a scheduled election); the claim vote may use a different elector set.
- Kingdom Rankings rank power, size, military, economy, trade, happiness and respect or hatred — [MAN p.18](https://store.steampowered.com/manual/25830)
- Minor victory: all 10 Kingdom Advantages — [Gaming Nexus](http://www.gamingnexus.com/Article/Knights-of-Honor/Item697.aspx)

### Inferences
- The treaty ladder (Trade → NAP → Alliance) together with escalating KP penalties for breaking each rung is the core "honour" economy. Nasty Gossip exists as the clean exit from it.
- Election voting is effectively a function of vassal / ally / kin status plus relationship (post-1.05). Re-implementing it as `vote = argmax over candidates of (vassal_bonus + kin_bonus + ally_bonus + relation)` matches all reports; the weights are unknown.

### Gaps
- No numeric relationship scale, per-action relation deltas, KP penalty amounts per broken treaty, or vote-weight formula were found.

---

## 8. Rebels and pretenders

### Takeaway
There are four rebel types. **Rebels** (peasants) come from high Rebellion Risk. **Loyalists** come from conquest nostalgia and carry the old ruler's banner. **Famous Rebels** are rebels who survived, or marshals from an Army Revolt; they gain stars, elite squads and can take towns to found kingdoms. Succession **pretenders** are elder princes passed over for a younger heir, or court knights after a heirless death. Kingdoms also fragment on heirless deaths and re-form via scripted "unite" quests.

### Cited Findings
- Rebels "spawn in provinces where the Rebellion Risk has become unbearably high", led by a Rebel, with no banner and dressed in white, usually Peasants. Left alone, they may assault a town and claim independence. After a while one becomes a **Famous Rebel**, harder to beat, who attacks neighbouring provinces. Rebels disappear when risk falls or when killed — [MAN p.41](https://store.steampowered.com/manual/25830)
- **Loyalists**: spawn after conquest when nostalgia is strong; carry a white flag plus the old ruler's banner; uncontrollable; disappear when nostalgia decreases or when killed. Nostalgia decays gradually while you are at peace with everyone — [MAN p.41–42](https://store.steampowered.com/manual/25830). They appear when nostalgia is about −10 and have better squads than peasants — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460). Loyalists in a province you lost help you and vanish when you retake it — [IGRO p.5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5)
- **Famous rebels**: −10 happiness per famous rebel in a province. On each star an elite squad (the best units the kingdom can build) joins them. They get attack bonus per star instead of skills. With enough stars they attack towns and form new kingdoms — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460). Marshals from an Army Revolt become famous rebels — [IGRO p.2](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p2). A new kingdom takes its name from the first captured province — [IGRO p.6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6); [Steam](https://steamcommunity.com/app/25830/discussions/0/1732089092440266979/)
- **Religious rebels**: Jihad spawns rebel armies at mosques — [MAN p.56](https://store.steampowered.com/manual/25830)
- Rebellion risk computation: each happiness factor shows a percentage (green = happy, red = unhappy); risk = unhappy% − happy% (e.g. 25% − 20% = 5%). Rebels can still spawn below 0, rarely — [GRY Nastroje](https://www.gry-online.pl/poradniki/knights-of-honor/nastroje/zf570c). MAN: "If the risk is negative, you need not worry" — [MAN p.45](https://store.steampowered.com/manual/25830)
- Happiness factors: Kingdom Power (+15 at +5 per IGN; "каждое очко силы державы равно 3% настроений" per [IGRO p.6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6)); Dynasty events; Famous Rebels; Town development (Inn +2, Taxcollector −1, Quarry −2, Silver Mine −2); Religion; Taxes (none +5, double −5); Wars (battles, plunder, nostalgia, war exhaustion) — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460); [GRY Nastroje](https://www.gry-online.pl/poradniki/knights-of-honor/nastroje/zf570c). War exhaustion grows with kingdom size and war length — [IGRO p.5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5)
- Triggers: a monarch's death or entering a new war often sparks peasant revolts even in happy provinces — [IGRO p.5](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p5)
- **Pretender, elder prince**: choosing a younger son makes "his brothers... rather angry" — [MAN p.33](https://store.steampowered.com/manual/25830). "the rightful first born may rebel against you and fight for his right to be King" — [VOJ](http://www.vojska.net/eng/games/knights-of-honor/guide/). Usually ends in fratricidal war and partition — [GRY Król](https://www.gry-online.pl/poradniki/knights-of-honor/krol/z556fd)
- **Heirless succession**: the crown passes to the most distinguished knights, then probable civil war — [MAN p.33](https://store.steampowered.com/manual/25830). Factors: experience level, time served, governor or not, royal blood. A former prince beats normal knights; an 18★ Marshal often wins over 5★ knights — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460). A large kingdom is likely to split, especially with low happiness and high nostalgia — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460); [IGRO p.6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6). One player was reduced to one town — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)
- **Independence** without fighting can occur on a king's death if rebellion risk is high — [Steam](https://steamcommunity.com/app/25830/discussions/0/1732089092440266979/)
- **Scripted unification quests** (`defs/quests/unite_<country>.ini`): when conditions are met (owned realms, required religion, kingdoms not existing, period), the kingdom is renamed, listed provinces "join", and relations change (e.g. war with France for England). Examples: Unite Scotland, Ireland, England, France, Spain, Germany, Italy, Byzantia, Ottomans, Golden Horde, Aragon, Almohads, Serbia, Bulgaria, Russia — [IGN §VII.6](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460) (caveat: the Russia entry includes joke text, "Communism" and "Poop", so the transcription is not fully faithful). Revived kingdoms can take your provinces via a "big riots in neighbouring country" message — [IGN §VII.7](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460). Example: uniting all of Novgorod's lands prompts a rename to Russia — [IGRO p.1](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie)
- Quest file schema: `[info] event_id=event_unite, affect, reward, periods, calc_for_kingdoms`; `[conditions] has_realms, kingdoms_not_exist, religion_is`; `[answer_1] rename_kingdom, add_gold, add_power` — [IGN Modding](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- When your king is murdered by a spy, claimed foreign territories may restore their old countries (single claim) — [Steam](https://steamcommunity.com/app/25830/discussions/0/1732089092440266979/)
- Cheat `bsnorebels` disables rebels — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)

### Inferences
- Rebel lifecycle as a state machine: `Rebel(peasants)` → (survives / plunders) → `FamousRebel(stars++, +elite squad per star, +attack% per star)` → (captures town) → `NewKingdom(name = province)`. Loyalists are a separate spawn keyed to per-province nostalgia toward a specific former owner. Both despawn when their driver (risk or nostalgia) drops.

### Gaps
- Rebel spawn timers, famous-rebel star thresholds and the separatist logic on heirless death were not found as numbers.

---

## 9. Mongols / Golden Horde and other scripted or invader factions

### Takeaway
I found **no evidence of a scripted Mongol invasion event** in the 2004 game. The Golden Horde is an ordinary (pagan) kingdom present in the High and Late periods, with a unification quest from the Khazars in the Early period. Other system-driven actors are the unplayable Papacy (crusades), Byzantium (Orthodox overlord), Jihad spawns, mercenaries and rebels.

### Cited Findings
- Starting-period availability (VOJ table): Golden Horde: High and Late; Cumans: High; Khazars: Early; Pechnegs: Early; Kazan: Early and High; Ilkhanids: Late; Mameluks: Late; Ottomans: Late; Seljuk Turks: High and Late; Byzantia: Early and Late — [VOJ](http://www.vojska.net/eng/games/knights-of-honor/guide/)
- The Golden Horde is Pagan (−30% income, no piety, no clerics) and has Steppe Cavalry — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt). Steppe Cavalry is the special unit of the Golden Horde and Cumans — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460). "The Mongol Cavalry: Only hireable when you play with the Golden Horde" — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)
- Quest "Unite Golden Horde": counts for Khazars; Early period; needs realms Perjaslavl, Voronezh, Yedisan, Crimea — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- Rulers like "Temujin (Genghis Khan)" appear with random personalities — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- One `vassals.ini` example shows "Muscovy = Golden Horde" under `[1000_vassal_of]`. It sits inside the author's modified file, so it may not be vanilla — [IGN Modding](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- New kingdoms do not appear on a timeline; the period choice is fixed and kingdoms emerge only through rebels, quests and splits — [Steam](https://steamcommunity.com/app/25830/discussions/0/1732089092440266979/)
- Papacy: unplayable; calls crusades; can be destroyed by taking Rome — [MAN p.57](https://store.steampowered.com/manual/25830); [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460). Pre-1.05 bug let the Papacy expand — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- **Mercenaries**: camps spawn near towns with a message; hire with a Marshal at below production cost; no food or recruit cost — [MAN p.42](https://store.steampowered.com/manual/25830); [IGRO p.4](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p4). IGRO says they come from squads of a killed marshal — [IGRO p.4](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p4). Since 1.05 they are visible on the minimap — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)

### Inferences
- Steppe pressure is emergent (aggressive AI plus pagan penalties), not scripted. A port can treat the Horde as a normal AI faction with a "Militarist/Expansionist" personality bias if desired. That bias is a design choice, not documented.

### Gaps
- I could not confirm the absence of a scripted Mongol wave from def files (`defs/quests` beyond unite quests). Absence is based on no source mentioning one.

---

## 10. Messages / advisor system

### Takeaway
There is no "advisor" character. Events reach the player through a resizable **Log** of messages about other kingdoms, a column of **event icons** on the right (battles and finished constructions), **audience and letter pop-ups** from foreign rulers, and **notification pop-ups** (infiltration success, mercenaries, deaths and successions, captures, elections). The **Royal Library** (F1) is the in-game help.

### Cited Findings
- "Log: Here you see all messages concerning other kingdoms. You can enlarge and reduce this window." The HUD screenshot labels a right-side strip "Battles and finished constructions" — [MAN p.17](https://store.steampowered.com/manual/25830)
- Backspace: "Jumping between war events" — [MAN p.65](https://store.steampowered.com/manual/25830). F1 opens the Royal Library (online help); F5–F10 open Dynasty, Wealth, Advantages, Province Overview, Rankings, and toggle Political View; D opens the Audience Window — [MAN p.64–65](https://store.steampowered.com/manual/25830)
- Notifications in MAN: mercenaries camped near a town ([p.42](https://store.steampowered.com/manual/25830)); successful infiltration "you will be notified" ([p.53](https://store.steampowered.com/manual/25830)); the home counter-spy "inform[s] you of their presence" ([p.55](https://store.steampowered.com/manual/25830)); election screen with per-vote tooltip reasons ([p.10](https://store.steampowered.com/manual/25830))
- Known message texts: "your king died quite unexpectedly and the rightful heir became new king" / "the chosen heir became new king"; the king "simply can't have children" / "already too old to father any children"; spies caught "for previous crimes"; "big riots in neighbouring country... so you had to give up the province" — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460). An "unexpected death" note — [FAQ06](https://www.cheathappens.com/text/knightshonorfaq.zip.txt)
- Rulers write letters (e.g. a sultan pleading an empty treasury as the reason for war) — [IGRO p.6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6). The game says "You will be inundated with requests or threats from fellow rulers, as well as numerous agreements and perhaps even special missions" — [MAN p.9](https://store.steampowered.com/manual/25830). AI proposals include tribute for trade and marriage demands — [Worthplaying](https://worthplaying.com/article/2004/12/11/reviews/21154/)
- Captured-spy dialogs: torture, ransom, imprison, execute; the sender "shame-facedly" admits and offers a ransom — [Worthplaying](https://worthplaying.com/article/2004/12/11/reviews/21154/); [MAN p.30](https://store.steampowered.com/manual/25830)
- Knight state icons appear under court portraits (eye = infiltrating, governor icon, prison bars) — [MAN p.25, p.29, p.53](https://store.steampowered.com/manual/25830)
- Message flood management: slow the game when "flooded with many messages". Speed range 0.3–10 via −, +, * keys — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460). CONFLICT: IGRO says game speed cannot be changed ("Раз скорость игры изменить невозможно") — [IGRO p.6](https://stopgame.ru/show/11362/knights_of_honor_prohozhdenie/p6). Possibly the Russian build or an early version. The Royal Library pauses the game but menus still work — [IGN](https://www.ign.com/faqs/2009/knights-of-honor-faqguide-950460)
- Knights speak profession-specific voice lines ("a spy speaks darkly", merchants talk about gold) — [Worthplaying](https://worthplaying.com/article/2004/12/11/reviews/21154/)

### Inferences
- Three channels are enough to reproduce the original: (1) passive Log text feed (world news); (2) clickable event icons for own battles and completed builds; (3) modal decision pop-ups (audiences, letters, claims, prisoners, elections, Pope requests), many of which allow a counter-offer.

### Gaps
- No catalogue of message icon types, pop-up categories or log filters was found. The manual's HUD figure is the only official description. Screenshots of the original UI would be needed to pin down icon sets.
