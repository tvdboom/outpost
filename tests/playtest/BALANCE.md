# Solo Outpost balance results

## Rifle and fuel costs

A soldier fires one 21-damage shot per second for one ammo. The level-one
machine gun fires two 24-damage shots per second by default for six ammo
per second. The flamethrower can deliver 60 area damage every 0.42 seconds
at minimum power, spending two fuel per burst. Longer shots can take more
time because a mount waits for its previous flame to clear.

The starting solo yields are 43 ammo per Armorer and 8 fuel per Scout.
One day's output from one worker covers 14 default machine-gun shots
(336 damage) or four basic flame bursts (240 damage to a single target).
With another target halfway to the edge of the blast, those four bursts
can deal about 422 damage in total before armor. Fire loses effectiveness
quickly against armor. Emergency purchases cost 75 scrap for 100 ammo or
90 scrap for 100 fuel, so buying fuel favors short bursts against groups.

Fuel costs for area defenses aim for roughly 30 base damage per fuel on
one target, with additional value from groups and time spent in the fire.
A fire trap prepays two fuel per use for 12 uses. A single contact burns
for 2.8 seconds at 19 damage per second, and the six-second fire refreshes
the burn. A shock trap prepays one fuel per use for 20 uses, dealing 36
damage and slowing targets for 2.4 seconds. The electric fence already
spends two fuel per second even when idle and deals 37 damage per second
to each enemy in contact. Its price stays the same, as do the searchlight
and broadcast costs.

Expedition fuel budgets include the chance of losing the crew. The
expected net fuel below accounts for missing trips and the full range of
cache sizes, before the 25% Route mapping discount.

| Route | Fuel to depart | Fuel on a successful return | Expected net fuel per trip |
|---|---:|---:|---:|
| Road scouts | 36 | 36–84 | +19.5 |
| Salvage convoy | 80 | 108–252 | +74.8 |
| Deep recon | 180 | 252–588 | +143.4 |

### Infantry damage and range

The ten named strategies each played the same seeds before and after the
infantry changes, 410001–410050 at 20 Hz and 410001–410030 at 60 Hz.
Each column counts campaigns that cleared that night.

| Infantry settings | Rate | Night 1 | Night 4 | Night 5 | Night 8 |
|---|---:|---:|---:|---:|---:|
| Previous | 20 Hz | 500 | 387 | 322 | 232 |
| Reduced damage and range | 20 Hz | 500 | 354 | 284 | 182 |
| Previous | 60 Hz | 300 | 237 | 191 | 139 |
| Reduced damage and range | 60 Hz | 300 | 210 | 169 | 106 |

Rifle damage dropped from 23 to 21 and range from 25.6 to 23.6 m.
Bazooka damage dropped from 82 to 74 and range from 33.8 to 31.4 m.
Marines keep their 50% damage bonus. Ammo prices and firing rates stayed
the same. At the same reduced ranges, 20 rifle damage and 72 bazooka
damage left the infantry strategy with no Night 8 clears in 50 starts at 20 Hz.

### Earlier ammo price comparison

These runs predate the infantry damage and range reductions and used 23 damage per rifle shot.
The ten named strategies played 100 games each at 20 Hz, using seeds
410001–410100 and a 12-night cap. All three runs used the same wave seeds
and starting resources from revision `d9518aa`. The two price tests include
the new rifle cadence, machine-gun damage, and fuel costs.

| Cost per projectile before firing settings | Night 1 | Night 4 | Night 8 | Night 12 |
|---|---:|---:|---:|---:|
| Previous prices | 1,000 | 705 | 507 | 235 |
| One ammo per 23 damage, rounded up | 1,000 | 772 | 422 | 109 |
| One ammo for the first 23 damage, then one per additional 46, rounded up | 1,000 | 796 | 475 | 217 |

The last row uses the selected prices. Charging the full rifle rate for
heavy projectiles left the gunline strategy with only one Night 12 clear
in 100 starts. The lower extra cost raised that to 42. A separate 60 Hz
check with 100 starts cleared Night 1 in every game and Night 8 in 46.
The named strategies did not field turrets or flamethrowers in these
runs. The practice wave and the one-worker combat test cover those weapons.

The expedition strategies ran 30 games per route at 20 Hz, starting with
seed 410001. With the new prices, 27 scout, 19 convoy, and 25 recon
campaigns cleared Night 12. All routes returned crews, though deep recon
returned only eight times across those campaigns.

## Earlier results for clearing-wide hatches

The Hive starts releasing enemies sooner and mixes close hatches with
releases across the clearing. Levels 1–3 have independent counts that keep
growing as heavier brood enter. Night 18 schedules 51 level-one, 13 level-two,
and 12 level-three individuals before its swarm packs.

In the first 4,096 campaigns across 2,048 builds, 338 cleared Night 4 and none
cleared Night 5. On Night 4, 330 defeats ended with more than 70 ammo and four
or fewer weapons. The balance pass reduced individual solo brood durability
and strike damage as waves grew, raised solo Engineer output from 22 to 26
scrap per dawn, and tested an ammo-aware purchasing policy. The machine gun
costs one ammo at one shot per second. The flamethrower costs one fuel per
burst at minimum power. Higher rates and power settings cost more.

The final build cleared the following checkpoints. Rates use all campaign
starts. The specialist matrix includes deliberately narrow weapon builds and
full-soldier staffing. The ten named policies include mixed defenses,
perimeter builds, weapons, infantry, logistics, and scouting.

| Batch | Starts | Night 1 | Night 4 | Night 12 | Night 18 | Night 24 |
|---|---:|---:|---:|---:|---:|---:|
| Specialist matrix, 20 Hz | 4,096 | 100.0% | 40.8% | 1.5% | 8 clears | 6 clears |
| Ten named policies, 20 Hz | 2,500 | 2,499 clears | 69.9% | 26.2% | 20.2% | 338 clears |
| Specialist matrix, 60 Hz | 2,048 | 100.0% | 45.3% | 2.0% | 4 clears | 4 clears |

The 60 Hz batch used a separate wave seed. Both frame sizes showed heavier
attrition in the specialist builds. The mixed defense had the highest Night 24
clear rate among the named policies, at 98.0%. Its closest alternatives were
Logistics at 17.2% and Salvage at 14.8%.

Replays traced several timeouts to ground brood getting stranded in the corners
of the clearing. Field hatches now require a path toward the fort, and brood
follow decreasing route costs when detouring around obstacles. All five stalled
replays finished, including two mixed defenses that then cleared Night 24.
In the matched named-policy batch, timeouts fell from 230 to 117. Timeouts
with ammunition remaining fell from 158 to 36. Every specialist timeout in the
final batches exhausted its ammunition.

### Expeditions

Convoy and recon now cost 45 ammo and 64 fuel, and 95 ammo and 144 fuel,
respectively. They have larger crews, longer trips, and more risk than scouts.
Their supply hauls are three and seven times a scout's haul.

In 900 campaigns with a matched mixed defense, all three routes returned
crews. The policy budgeted for the trip and reserved a home garrison.

| Route | Starts | Successful returns across all nights | Night 24 clear rate |
|---|---:|---:|---:|
| Road scouts | 300 | 4,011 | 89.7% |
| Salvage convoy | 300 | 1,771 | 79.0% |
| Deep recon | 300 | 815 | 90.7% |

The specialist builds that dispatched deep recon lost before their crews
returned. Deep recon worked when the fort could field a reserve garrison and
spare supplies for several nights.

## Earlier balance pass

- Ammo and scrap production multiply by the assigned workforce. Each Armorer
  produces 43 ammo and each Engineer produces 22 scrap before research bonuses.
  An empty department produces zero.
- Solo Hive waves introduce stronger brood over more nights. Small swarms
  enter gradually, and the health and strike damage of solo brood are set by
  the night's wave. The Crown tarantula can first appear on Night 12. Past Night
  14, larger and heavier waves continue escalating.
- The enemy overview uses solo stats for the current night. The live enemy
  tooltip shows that individual enemy's actual health and damage.

The tuning target was a falling share of all starts through Night 12, with
roughly similar percentage-point losses each night. A strategy may lose more
heavily on a particular matchup. The batch includes basic openings as well as
garrison, perimeter, weapons, expedition, and economy specialists.

## Validation on the rebalanced game

The main batch played 20,000 campaigns from seeds 410001–412000 at 20 Hz,
with 2,000 starts per strategy and a 20-night cap. It processed 180,593 nights
in 245 seconds on 14 workers. The percentages use all campaign starts.

| Night | Clears | Clear rate | Drop from prior night |
|---:|---:|---:|---:|
| 1 | 19,954 | 99.8% | |
| 2 | 18,432 | 92.2% | 7.6 pp |
| 3 | 16,849 | 84.2% | 7.9 pp |
| 4 | 15,094 | 75.5% | 8.8 pp |
| 5 | 14,014 | 70.1% | 5.4 pp |
| 6 | 12,403 | 62.0% | 8.1 pp |
| 7 | 11,005 | 55.0% | 7.0 pp |
| 8 | 9,855 | 49.3% | 5.8 pp |
| 9 | 8,583 | 42.9% | 6.4 pp |
| 10 | 7,265 | 36.3% | 6.6 pp |
| 11 | 6,140 | 30.7% | 5.6 pp |
| 12 | 4,267 | 21.3% | 9.4 pp |
| 13 | 3,025 | 15.1% | 6.2 pp |
| 14 | 2,641 | 13.2% | 1.9 pp |
| 15 | 2,509 | 12.5% | 0.7 pp |
| 16 | 2,406 | 12.0% | 0.5 pp |
| 17 | 2,277 | 11.4% | 0.6 pp |
| 18 | 2,063 | 10.3% | 1.1 pp |
| 19 | 1,811 | 9.1% | 1.3 pp |
| 20 | 1,470 | 7.3% | 1.7 pp |

The average loss from Night 2 through Night 12 was 7.1 percentage points per
night. The curve tapers after Night 13 as a few strategies account for most
remaining campaigns. Night 3 clearers killed a median of 36 brood, down from
91 in the baseline. In the new batch, 7,560 campaigns reached Bazookas, 6,507
reached Marines, and 6,221 reached Mortar research.

| Strategy | Night 6 clear rate | Night 12 clears | Night 20 clears |
|---|---:|---:|---:|
| Stock | 4.8% | 0 | 0 |
| Starter | 9.4% | 0 | 0 |
| Perimeter | 56.9% | 248 | 0 |
| Gunline | 93.2% | 0 | 0 |
| Infantry | 68.2% | 780 | 39 |
| Combined | 90.0% | 494 | 0 |
| Fortress | 47.5% | 866 | 800 |
| Electric | 57.6% | 202 | 0 |
| Logistics | 98.5% | 819 | 242 |
| Salvage | 94.0% | 858 | 389 |

The main batch ended with 16,889 defeats, 1,470 campaigns clearing the cap,
and 1,641 fights still unresolved at the 240-second limit. Those timeouts
count as uncleared nights in the table. The median timed-out fight had one
hostile left, and 767 had zero ammo. The clear rates describe the behavior
observed within the time limit. The long tail after Night 13 and the
unresolved fights are the main remaining issues in this sample.

### Frame-size check

The same build played 5,000 more campaigns at 60 Hz with the first 500 seeds per
strategy. At Night 12, 1,194 cleared at 60 Hz (23.9%) and 1,112 cleared in the
matched 20 Hz sample (22.2%). Clear rates at 60 Hz fell by 5.6 to 9.1 percentage
points per night from Night 2 through Night 12. The second batch had 421
timeouts and 414 clears through Night 20.

The test suite passed all 282 tests, including a dawn with zero assigned
Armorers and Engineers in both solo and LAN. Clippy and the browser build check
passed.

## Baseline before the rebalance

The original campaign was too steep for the tested openings. Night 1 cleared in
10,110 of 10,240 campaigns. Only 1,698 cleared Night 3, two cleared Night 4,
and zero cleared Night 5. The strongest openings stockpiled ammunition or sent
road scouts. Both still ran into the surge in wave size on Nights 3 and 4.

### Survival by strategy

Each percentage uses all 1,024 starts for that strategy. The main run used
seeds 100001–101024, 60 Hz simulation steps, and a 20-night cap. It processed
30,177 nights in 45 seconds with 12 workers, after compilation.

| Strategy | Cleared Night 1 | Cleared Night 2 | Cleared Night 3 | Night 4 clears |
|---|---:|---:|---:|---:|
| Stock | 100.0% | 74.8% | 0.1% | 0 |
| Starter | 100.0% | 64.9% | 0.0% | 0 |
| Perimeter | 100.0% | 65.2% | 9.6% | 0 |
| Gunline | 99.9% | 81.1% | 15.7% | 0 |
| Infantry | 100.0% | 99.9% | 12.2% | 0 |
| Combined | 100.0% | 84.7% | 18.3% | 0 |
| Fortress | 87.4% | 65.6% | 0.1% | 0 |
| Electric | 100.0% | 67.7% | 15.8% | 0 |
| Logistics | 100.0% | 99.6% | 47.0% | 0 |
| Salvage | 100.0% | 90.1% | 47.1% | 2 |

Salvage seeds 100056 and 100902 reached Night 5. The first 256 seeds per
strategy were also played at 20 Hz. In that paired sample, Logistics cleared
Night 3 in 113 games at 60 Hz and 108 at 20 Hz. Salvage cleared 115 and 114,
respectively, with one Night 4 clear at each frequency.

### What the baseline exposed

1. **Spread out the Night 3–4 swarm ramp.** Cleared Night 2 runs killed a
   median of 29 enemies. Cleared Night 3 runs killed a median of 91. The solo
   wave generator adds Dust mite and Needle thrips pairs on Night 3, and combat
   spawning also starts multiplying some low-tier hatches and bringing some in
   closer to the fort. A wall section was open at the end of 8,112 of the 8,127
   Night 3 attempts. Try removing one swarm pair from Night 3 first and shifting
   part of the Night 4 increase to later nights. Night 2 casualties are worth
   checking by seed. Hooktails and Ditchvaults accounted for 85% of credited
   soldier kills that night.
2. **Make early ammunition and a counter to groups affordable together.**
   Logistics and Salvage entered Night 3 with median stocks of 369 and 382 ammo,
   compared with 231 for Infantry. They cleared substantially more often, yet
   366 of their 972 Night 3 defeats still ended with at least 12 ammo in stock.
   Across all strategies, 76% of Night 4 attempts went below 12 ammo.
   Consider a small early dawn ammo allowance or a cheaper first emergency batch,
   then check whether survivors can afford the research and construction for a
   group-damage weapon. The Gunline strategy unlocked cannons by Night 2 in
   1,023 campaigns and still cleared Night 3 only 161 times.
3. **Check the progression gates once more campaigns reach them.** Bazookas,
   Marines, Mortar, and Missile launcher research had zero completions in the
   main batch. Balance beyond the opening remains unmeasured.

Eleven main-run games stayed in Night 3 for 240 simulated seconds. All had zero
ammo, less than the 75 scrap price of emergency ammo, and at least one hostile
remaining. Check for an ammunition stalemate with seed 100503 and Gunline at
60 Hz. That run had seven soldiers, zero combat casualties, and one remaining
enemy at the time limit.

### Scope and verification

The 60 Hz results evaluate the current working tree's solo rules and ten
scripted strategies. Each gets the same wave seeds, five seconds of simulated
day preparation movement, and at most one resupply decision per second. How
far human tactics can reach remains an open question.

The five output CSVs matched byte for byte when the same 240 campaigns ran
with one worker and eight workers. The existing combat test suite passed all
149 tests. See [the runner instructions](README.md) to reproduce the batch.
