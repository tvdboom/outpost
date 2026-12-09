# Outpost

Outpost is an asymmetric siege game set at a woodland fort. Play as the survivors or command the Hive that surrounds them. Each side prepares during the day and fights over the same outpost at night. The Hive wins when the garrison falls, and the Outpost wins by clearing the seventh night.

## Play on Windows

From the repository root, run `just run` or `cargo run`. Once the dependencies are cached, `cargo run --offline` builds and launches without internet access. Select **Single Player**, choose **Outpost** or **Hive**, and prepare for the first night. The computer plays the opposing faction. Select **Begin Night** when ready.

## Play on LAN

1. Both players open the desktop build and select **Multiplayer**.
2. One player selects **Host Game**. The second player enters the host address shown in the lobby and selects **Join Game**. The default port is TCP 27471.
3. Each player selects a faction. The host selects **Start Game** once both slots are filled.
4. Select **Ready for Night** when your preparations are complete. A change to your faction's preparations clears your readiness. Night starts as soon as both players are ready.

The host runs combat at 1× and streams the live battlefield to the other player. Single-player saves and speed controls are available in solo games. The browser build supports solo play.

## Commanding the Hive

- **Foraging chamber.** Assign workers to collect Biomass, Resin, or Essence at dawn. Spend Resin to grow nests, which provide more workers and raise daily brooding capacity.
- **Hatchery.** Set how many of each creature to brood every day and choose its approach. Assignments carry over from day to day. The Hatchery shows how many creatures the Hive can afford for the coming night and spends that Biomass at dusk. Spend Essence here to level each creature type up to level five and increase its health and damage.
- **Evolution chamber.** Research brood families, swarm-wide adaptations, and colony improvements.
- **Assault tunnels.** See where tonight's creatures will emerge.
- **Night orders.** Brood hatch automatically. Spend up to two orders to redirect the next creature, spawn it early, or rally the swarm for five seconds.
- **Brood abilities.** Root grubs and slate centipedes emerge near the perimeter. Spring crickets leap over moats and stakes. Venom ticks and bombardiers attack from range. Brood spiders release wood ants when killed. Rhino beetles protect nearby creatures, pulse cicadas hurry them, and crown tarantulas do both. Wasps, dragonflies, and moths fly over the perimeter to attack soldiers.

| Control | Action |
| --- | --- |
| Mouse drag, WASD, or arrow keys | Pan the map |
| Mouse wheel | Zoom around the cursor |
| Home | Return to the outpost |
| Hover over an enemy | View its portrait, live health, combat stats, and counters |
| M | Open the enemy overview. Solo combat pauses while it is open at night. Press M, S, or Esc to close it. |
| Hover over a mount | Install or remove its weapon by day. Adjust its firing controls by night. |
| Click a building | Open its controls. The Armory shows upgrade levels for all eight weapon types. |
| Enter or **Begin Night** | Start a solo night or toggle LAN readiness |
| Space or the night timer's pause button | Toggle solo combat pause while keeping the map available for inspection |
| Ctrl+Left / Right | Halve or double solo combat speed, from 0.25× to 8× |
| Esc | Cancel placement, close a panel, or open and close the in-game menu |
| Ctrl+↑ | Add 10,000 each of ammo, fuel, scrap, and research points plus 10 people. Raise the next night by one level. |
| Ctrl+Shift+↑ | Apply the same bonuses and instantly complete every Workshop technology for free. |

During combat, the cheat adds resources immediately and applies the extra night level at dawn.

During the day, choose **Save Game** in the in-game menu. Use the system save dialog to name the binary `.outpost` file and choose where it goes. The game resumes when the dialog closes. Choose **Load Game** from the main menu and select your save file to resume. Older `.ron` saves can also be opened from this dialog.

Turn on **Autosave** in either settings menu to save at the start of each day, including Day 1 of a new campaign. On Windows, **Load Game** opens the default saves folder at `%LOCALAPPDATA%\Outpost\Saves`, where the most recent automatic save is kept as `Autosave.outpost`.

## Play on phones and tablets

Build the browser edition with Rust, Python 3, and the version of the wasm-bindgen CLI listed under the wasm-bindgen package in Cargo.lock. Run these commands from the repository root.

~~~sh
rustup target add wasm32-unknown-unknown
just package-web
python -m http.server 8000 --directory target/web
~~~

Without Just, run `python web/build.py` in place of `just package-web`.

Open http://localhost:8000 on your computer, or use the computer’s LAN address and port 8000 from a phone on the same network. Select **Play Outpost** to enable game audio. You can also serve target/web with a static HTTPS host. **Save Game** uses the browser’s save dialog when available and downloads the file otherwise. **Load Game** opens the browser’s file chooser. **Load Autosave** resumes the most recent automatic save stored for that browser and site. Saves from earlier browser builds are available under **Older Browser Saves** when present.

| Touch control | Action |
| --- | --- |
| Drag the battlefield | Pan the map |
| Pinch with two fingers | Zoom the map |
| Tap a building, mount, or visible enemy | Open its controls or inspect its stats |
| **Recenter** | Return to the outpost |
| **Menu** | Pause, save, open settings, or leave the battle |
| **Battle** at night | Pause or resume combat, adjust speed, or buy supplies |
| **Finish** while placing defenses | Exit placement mode |

## Defending the outpost

- **Weapons.** Machine guns are available to build from day one. The outpost starts with four, one on each wall. Research the other weapons' blueprints at the workshop before building them. **Cannon** unlocks **Explosive ordnance**, which opens **Bazookas** and **Blast engineering**. Researching **Blast engineering** unlocks **Mortar**, then **Mortar** unlocks **Missile launcher**. Machine guns, cannons, flamethrowers, and anti-air guns use wall mounts. Artillery and turrets can use wall mounts or camp emplacements. Mortars and missile launchers use camp emplacements. Their salvos fire in one direction and engage targets within blast range of that line, up to the salvo size and available ammo. After **Flamethrower**, research **Field emplacements** to unlock two exterior mounts per side. These mounts accept machine guns, anti-air guns, and flamethrowers.
- **Armory.** The Armory shows weapon stats through level 5. Machine guns gain 4 damage and 45 range per level. Artillery gains 140 range and 10 percentage points of armor penetration. Anti-air guns gain damage and fire rate, and flamethrowers gain damage and flame radius. Cannons, mortars, and turrets gain 34% of their base damage and 24 range per level. Missile launchers gain 24 range per level and can fire up to 3, 4, 6, 8, or 10 missiles per salvo at levels 1 through 5. Their damage per missile stays the same.
- **Firing controls.** Machine guns adjust in whole shots per second. Artillery can hold fire or fire 1, 2, or 3 shots per second. Higher rates spend ammo faster. Cannons trade accuracy for range. Flamethrowers adjust from 1× to 3× range in 0.5× steps, starting at about 8 fuel per second while firing. Doubling range uses four times the fuel, and tripling it uses eight times the fuel. Anti-air guns and turrets can target **Closest** or **Strongest** by maximum health. Anti-air guns also offer **Armored** to target the enemy with the most armor. Turrets offer **Density** to favor groups. Mortar sliders select up to five shells per salvo. Missile launcher sliders select up to the limit for their level. **Hold fire** is the first option for every weapon.
- **Air defense.** Anti-air guns deal 1.8× base damage against flying brood. **Air only** reserves shots for flyers. **Air + ground** can also target ground brood at 55% damage and 65% range. Mounted machine guns and cannons engage ground targets. Other weapons can target either.
- **Fortifications.** Repair and reinforce the wall or convert it from wood to metal, then stone. Upgrade the outer fence from simple to tall to reinforced, electrify it, or dig a water moat to slow attackers. Hover over a circular wall marker to build a guard tower or searchlight during the day. On touchscreens, tap the marker. Guard towers extend night vision, inherit the wall material, and extend mounted-gun range when active. Inspect a built tower to read its description or sell it for half its build cost during the day. Research Searchlight Design to unlock searchlights. Each wall has two marked positions for towers or lights. A wall with two searchlights can also hold one guard tower alongside a light. Searchlights spend fuel to reveal brood beyond normal night vision and slow them by 8%. Weapons can target revealed brood within their own firing range.
- **Traps.** Pick a trap from the Engineering depot and click visible, dry ground clear of other defenses to place it. Press Esc to finish. When placing mines or using the night defense panel, choose **Small**, **Medium**, or **Large** to set the minimum enemy size that triggers every mine. **Never** keeps mines inactive. Enemy details show each enemy's size. Wooden stakes hold enemies in place until they break. In the Workshop's Utility tree, **Salvage sorting** unlocks two projects. **Trap capacity** raises the trap limit from 24 to 36. Researching **Metal barriers** converts all wooden stakes for free and lets you build new metal barriers for 28 scrap each.
- **Shelter.** Assign Researchers, Engineers, Armorers, and Scouts to produce research points, scrap, ammo, and fuel. All other survivors serve as soldiers. The camp can keep recruiting as its population grows.
- **Soldiers.** Soldiers patrol after dark and reinforce the busiest wall section one at a time as brood approach. When the wall breaks, soldiers leave their patrols and watchtowers to take up firing positions near the gaps. They split between breaches and move to reinforce the gaps with enemies. Brood that get inside chase and attack the soldiers. Injured soldiers show health bars, and casualties reduce the outpost's population. Research **Bazookas** in the Weapons tree after **Explosive Ordnance** to equip one launcher per four soldiers, rounded up. Each rocket uses three ammo and damages nearby brood on impact. **Marines** follows **Bazookas** and upgrades all soldiers to 150 health and 50% more damage with either weapon. Up to two soldiers per watchtower automatically take their posts at night and fire farther from the platforms.
- **Expeditions.** Road scouts take 1–2 days, salvage convoys take 2–3 days, and deep recon takes 3–4 days. Each uses available patrol soldiers, ammo, and fuel. Only one expedition can be away at a time. Send the next after the crew returns or its scheduled return passes. Expeditions can find resources, technology, and recruits, return with casualties, or go missing. Research Jeep in the Utility tree to park a Jeep by the garage and send expeditions out in it automatically. The Jeep cuts one day off each trip, with a minimum duration of one day. Expeditions arrive at dawn once the wave is clear.
- **Research.** Spend research points and scrap at the Research workshop. Scroll sideways to discover later projects. Weapons unlocks construction and improves weapon performance. In Utility, **Workshop methods** improves research output and unlocks one upgrade each for ammo, fuel, and scrap production. **Jeep** unlocks **Route mapping**, which leads to **Field recovery** for bonus technology from expeditions. Utility also includes searchlights and survivor recruitment.

Wall sections take damage independently. Nearby ground brood converge on an open breach. The Hive wins when the last soldier falls or the brood enters an undefended outpost.

## Art and audio

The menu, lobby flow, and controls follow Stellarion's approach. Outpost's scenes, fort structures, and Hive creatures were created for this prototype. The weapon sprites, muzzle flashes, explosions, and corresponding sound files were copied from Fortress for the local prototype. Fortress credits 3HST for the weapon sprites and points to [Bill Doors’ Turret Collection Retexture](https://steamcommunity.com/sharedfiles/filedetails/?id=2915717417). Confirm the applicable art and audio permissions before redistributing these files.

## Checks

Run `just --list` to see the development commands. `just ci` runs formatting, Clippy, tests, asset verification, the browser compile check, and the native package layout check. `just package-native` writes `target/outpost-native.zip`.

The asset recipes use Python with NumPy and Pillow. Set `OUTPOST_JOBS` to change the default of 12 Cargo jobs. Python recipes use `py -3` on Windows and `python3` elsewhere. Set `OUTPOST_PYTHON` to use a different interpreter.

Without Just, run `cargo fmt --all -- --check` and `cargo test --offline` after dependencies are cached.
