# Credits

This repository is published on its own, not as a GitHub fork, but nothing of
where it comes from is dropped: the whole history is here and every commit keeps
its author. Copyright stays with each of them; the code is GPL-3.0-or-later, as
VIctory is. The trees this one is built from are listed in the
[README](../README.md#credits), with the people whose work came over by hand
(their commits name them).

Everyone with a commit in this history, by number of commits (merge commits
left out; `git shortlog -sn --no-merges` gives it for any revision):

- avatarmanz (245, recorded as `local`)
- Taynan Piza (27)
- fxceless (17)
- Duff (16)
- Marvis (16)
- gomeaw (12)
- feanorsun (10)
- Maraco91 (8)
- Vyacheslav Venglovsky (8)
- 给伊莉雅补魔 (8)
- Manuel Pérez (7)
- TG0000 (7)
- marquezini (7)
- codec_d (6)
- quaternion (6)
- 9hvn9yt2vk-netizen (5)
- Enzo Souza Duarte (5)
- FIocker (5)
- fuzeofficial (5)
- tedin7 (5)
- EatCodeSleep2 (4)
- LF2000 Builder (4)
- Luiz Neves (4)
- Noname0202 (4)
- fever308 (4)
- ifBars (4)
- r4. (4)
- AnoHunted (3)
- BastienRdz (3)
- Tex (3)
- Yoshi-233 (3)
- jaschinski97-ops (3)
- meshahid.973 (3)
- raffclar (3)
- AlanQiang0418 (2)
- Andrea Casale (2)
- BaggyALPHA (2)
- ESAT (2)
- Exorion (2)
- Garu667 (2)
- Henrique Bueno (2)
- Jeremy Goldberg (2)
- KoLolX3 (2)
- Louis Faust (2)
- Pedro Fortunato (2)
- Saitken91 (2)
- UwUCammie (2)
- Vanthys (2)
- Yaekai (2)
- alex (2)
- beloooo (2)
- hophaver (2)
- kripotker (2)
- lameloball2813-ui (2)
- nathanbzrr (2)
- sharan104 (2)
- spacede (2)
- welisonzika14-jpg (2)
- zocram4cc (2)
- Abdellah K. (1)
- Adika713 (1)
- Advait Palve (1)
- AgneyaK (1)
- Aws (1)
- Bartosz (1)
- Bloxive (1)
- Calvix2k (1)
- Carlos Sant'Anna (1)
- Dathinel (1)
- David Palacios (1)
- Devin (1)
- Diego (1)
- Diogo Sousa (1)
- DocBlack89 (1)
- DoubleD17 (1)
- Eduardo Bertozzi (1)
- FictionHub (1)
- Flare (1)
- FrancescoGelosoEterea (1)
- Fuzeofficial (1)
- Giuseppe Rainone (1)
- HailLucifer666 (1)
- Jake (1)
- LUIS LARIOS (1)
- LaunchDoesntCode (1)
- Luiz Gustavo Benicio Neves (1)
- Luiz Otavio Mello de Campos (1)
- Lux-Designs (1)
- Lyrnc (1)
- Maledetto (1)
- Mumogg (1)
- Nixitov (1)
- Nostyxx (1)
- NuraadGit (1)
- Omeya Sawant (1)
- PastiiJay (1)
- RVZO6 (1)
- Senchsus (1)
- SlopComp (1)
- Thomas Askharoun (1)
- Vax (1)
- ZazaJr24 (1)
- alessiodeia (1)
- artor410 (1)
- ashrafsdrop (1)
- avatarmanz (1)
- broccolize (1)
- bvtterbroot (1)
- cwWwWwW (1)
- cxccxc (1)
- divyeshganta (1)
- efsebayern (1)
- fluffyflattershy-afk (1)
- heromike405-arch (1)
- imjustprism (1)
- ismailchaka1 (1)
- itsRevela (1)
- julio (1)
- justrealyme (1)
- lordon1a (1)
- mattkajorinc (1)
- meower (1)
- mgunes1311-lab (1)
- moe-miau (1)
- nino-exe (1)
- oddiums (1)
- pes7 (1)
- pgm1207 (1)
- rayane-creato1r (1)
- ryotdev (1)
- sawetco (1)
- shh (1)
- slatefield (1)
- warmooff-ops (1)

## Trainer: community menus (OdysseyVI 1.1.3B43)

The Txcizware trainer's script features and vehicle names draw on these projects. Nothing of them is
copied as files; what was taken, and from where, is noted in `crates/victory-loader/src/trainer_script.rs`
and `crates/victory-loader/src/trainer_vehicles.rs`.

- **ViceHook / ViceMenu** by Ethan Aldrich (0x000NULL), <https://github.com/0x000NULL/vicehook>, MIT
  License, Copyright (c) 2026 Ethan Aldrich: which features, the commands each uses and how (the
  script-thread tick on "the player's character", the thread choice, waypoint teleport, no-clip...),
  and finding each command's start through the image's function table.
- **GTA VI NativeDB** from ScriptHook VI by modpapi, <https://github.com/modpapi/scripthook-vi>,
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/): the commands' IDs and argument layouts
  (through ViceHook's `natives.h`), and the vehicle model names and keys (`names/vehicles.tsv`).
  Changed: only the commands used are kept, under plain names of ours; only the vehicles are kept.
  The licence covers only the rights its contributors hold in the database, nothing of GTA VI.
- **GHST Trainer** by yrndeen, <https://github.com/yrndeen/ghst-trainer>, GPL-3.0-or-later: the
  vehicles' shown names (its catalogue), accents dropped.
- **Kerosene** by the Kerosene authors (ACDevkit), <https://github.com/ACDevkit/Kerosene>, MIT
  License, Copyright (c) 2026 the Kerosene authors: the vehicle classes (its best guess from the
  names) and getting into a spawned vehicle.
- **Kerosene, more (OdysseyVI 1.1.3B44)**: its people list (`data/peds.txt`), weapon names
  (`src/weapons_default.inc`, from the game's text) and animations (`src/animations_data.inc`, from the
  game's scenario data), kept as data in `trainer_people.rs`, `trainer_weapons.rs`, `trainer_anims.rs`;
  and how its model changer, weapon giving, bodyguards and run speed work (`trainer_spawn.rs`).
- **ViceHook, more (OdysseyVI 1.1.3B44)**: making people through the game's async tasks (its
  `src/spawn.cpp` and `docs/SPAWNING.md`), and running jobs on a fiber.
- **MandyMenu** by Tsuremen, <https://github.com/tsuremen2/MandyMenu>, GPL-3.0-or-later: the model
  name hash (MurmurHash3 x64-128), used to check every vehicle's key.
- **Kerosene, more (OdysseyVI 1.1.3B53)**: its named places (`data/locations.txt`, kept as data in
  `trainer_locations.rs`), its wardrobe catalog (`src/wardrobe_catalog.inc`, from the game's item catalog
  and text, kept as data in `trainer_wardrobe.rs`), and how its wardrobe, freeze-everyone and riot work
  (`trainer_story.rs`).
- **GTA VI Landmarks Data** by gtadb.org and contributors, <https://map.gtadb.org>, CC BY 4.0
  (<https://creativecommons.org/licenses/by/4.0/>): the 1,414 named places' positions, through Kerosene,
  which reformatted them and added regions and categories. OdysseyVI made no further changes to them.
- **GHST Trainer, more (OdysseyVI 1.1.3B53)**: how relationship and criminal status are set (its port of
  VIper's `story` rows: the commands, the criminal tiers and the score search), in `trainer_story.rs`; and
  its controller buttons for the menu (RB + d-pad left).

The MIT licences' text: Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal in the Software without
restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute,
sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions: The above copyright notice and this
permission notice shall be included in all copies or substantial portions of the Software. THE
SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT
LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN
NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
