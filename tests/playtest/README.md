# Headless Outpost playtests

From the repository root, build and run the native game with the optional
playtest mode. This command runs 20,000 solo Outpost campaigns with the normal
automated Hive, up to 20 nights per campaign.

```sh
cargo run --locked --release --features playtest --bin outpost -- --playtest --games 2000 --nights 20 --seed 410001 --hz 20 --out target/playtest-rebalanced
```

Summarize the CSVs with Python 3. On Windows, use `py -3` if `python` resolves
to the Microsoft Store alias.

```sh
python tests/playtest/summarize.py target/playtest-rebalanced --curve --checkpoints 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20
```

For the 60 Hz cross-check, use `--games 500 --hz 60 --out target/playtest-rebalanced-60hz`
with the same seed. See [the balance results](BALANCE.md) for the corresponding
clear rates.

Use `--playtest --help` for options. Use `--strategy gunline --games 1 --seed
410001` to replay a particular case at the same tick frequency. The default
20 Hz uses the largest combat substep allowed by the game. Use `--hz 60` for a
test at a typical 60 FPS frame size. Rerunning into the same output directory
replaces its five CSVs.

Use `--strategy variants` to run 2,048 combinations of primary weapons, perimeter
defenses, traps, workforce assignments, and expedition routes. The variants
include full-soldier staffing and buy extra mounts when ammunition is plentiful.
Use `--games 4` for 8,192 campaigns. The `variant` and `seed` columns identify
replays. For instance, pass `--strategy variant-17 --games 1 --seed 180601` to
replay variant 17 with that wave seed.

Use `--strategy expeditions` to test the same combined defense with each route
in turn. These strategies budget for the trip while keeping soldiers, ammo,
and fuel at the fort.

## Browser smoke test

Package the HTML5 build with `just package-web`. The Playwright check selects
Outpost, buys a machine gun, and verifies that the game clears Night 1 and
writes a Day 2 autosave. Run it from the repository root with `playwright` and
`cbor-x` on the Node module path. For example, on Windows use PowerShell.

```powershell
npm.cmd install --prefix target/playwright-check --no-save playwright cbor-x
$env:NODE_PATH = (Resolve-Path target/playwright-check/node_modules).Path
node tests/playtest/browser.cjs
```

The script uses Microsoft Edge on Windows and Playwright's installed Chromium
on other platforms. Set `PLAYWRIGHT_CHANNEL` to select another Chromium channel.

## What plays each game

Each campaign starts from the normal solo Outpost opening. The harness sends the
same Outpost orders as the UI and calls the same night-start, combat, and dawn
logic. It renders no window and loads no assets or saves. Seeding the normal
automated Hive gives each strategy the same randomized wave plans for a seed,
up to the last night both reach. Combat and expedition randomness proceed through
the usual game code and can diverge as strategies change what happens.

Strategies make their preparation decisions in daylight, then spend five
simulated seconds on day patrol and departure or return movement before dusk.
Active strategies can set firing controls at dusk and check supplies once per
simulated second. They use no upcoming wave information.

| Strategy | Behavior |
|---|---|
| Stock | Unchanged starting assignments and gear. Begins each night. |
| Starter | Repairs walls, adds machine guns, and buys emergency ammo when possible. |
| Perimeter | Opens with a moat, then works toward fences, walls, and barriers. |
| Gunline | Rushes cannon construction, then researches gun range and heavier weapons. |
| Infantry | Holds mounted fire, staffs more soldiers, and researches bazookas and marines. |
| Combined | Mixes production, recruitment, soldiers, guns, and a moat. |
| Fortress | Opens with metal walls and prioritizes stone walls and engineers. |
| Electric | Opens with a powered fence and tries to upgrade and maintain it. |
| Logistics | Prioritizes armorers and ammunition research, holds machine gun fire, and budgets for emergency ammo. |
| Salvage | Pairs ammunition and infantry priorities with road scout expeditions. |

These policies sample specific playstyles. Their results describe the tested
openings and the tested build of solo Outpost. Human tactics, LAN, Hive-side
balance, and difficulty beyond the nights reached need separate evidence.

## Outputs

- `games.csv` records nights cleared and the terminal outcome per strategy and seed.
  A campaign ending with `cleared` reached the requested cap. A `timeout` spent
  240 simulated seconds in one night and is counted separately from a defeat.
- `nights.csv` records the duration, casualties, resources, purchases, wall
  breaches, supported mounts, and expedition returns. Low ammo records the first
  in-combat tick below 12 ammo. End-of-night supplies subtract regular production
  and expedition rewards. End fuel also reflects any fuel spent on dawn broadcasts.
- `research.csv` records the first night a project was owned, regardless of how it
  was acquired.
- `enemies.csv` and `weapons.csv` aggregate the game's Night Report across seeds,
  including defeated and timed-out games. Enemy rows show game appearances, kills,
  and credited damage and casualties. Weapon damage includes infantry and traps.

## Solo Hive campaigns

`--side hive` starts the normal player colony against the solo Outpost AI.
The Hive policies use the game's purchase, research, workforce, wave planning,
scavenging, and combat orders. They can act twice per simulated second at night.
Seeds control combat randomness and assault discoveries and choose a starting
attack direction for policies that set one. Use the same seeds when comparing
balance changes.

```sh
cargo run --locked --release --features playtest --bin outpost -- --playtest --side hive --games 500 --nights 18 --seed 610001 --out target/playtest-hive
python tests/playtest/summarize.py target/playtest-hive --curve --checkpoints 1 4 6 8 9 10 11 12 14 18
```

| Policy | Approach |
|---|---|
| Stock | Sends the five starting brood each night without spending resources. |
| Rush | Mutates silt widows immediately and packs them into one wave and tunnel. |
| Air rush | Unlocks and mutates cinder lances immediately and concentrates the attack. |
| Swarm | Breeds light ground brood, then researches faster and larger waves. |
| Siege | Works toward armored and burrowing brood and moves away from the reinforced side. |
| Air | Spreads flying brood across the four tunnels and progresses to heavy fliers. |
| Pincer | Sends mixed ground and flying brood through opposing tunnels. |
| Economy | Grows the colony and expands the Hatchery before buying heavier brood. |
| Culture | Saves resin for Acid Burst and Rebirth and uses Rally during the attack. |
| Royal | Works toward a crown tarantula and attacks away from the reinforced side. |
| Scavenge | Sends crews for supplies and discoveries while building a mixed army. |

`--strategy variants` plays 128 combinations of eight research and brood
builds, four tunnel patterns, two night command policies, and two worker growth
priorities. For example, `--games 32` plays 4,096 campaigns. To replay a
specific game, set `--strategy variant-N` with its variant number, `--games 1`,
and its seed and frequency. The default Hive output directory is
`target/playtest-hive`. See the [solo Hive balance results](HIVE_BALANCE.md)
for the measured win curves.

- `games.csv` records each campaign's first victory, the night cap, or a timeout
  after 240 simulated seconds in one assault. The base game continues through
  dawns until the Hive wins.
- `nights.csv` records the size and breeding cost of the deployed army, colony
  population, remaining Outpost population and ammunition, fort integrity,
  breaches, night orders, and culture casts.
