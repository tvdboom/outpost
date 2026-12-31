# Solo Hive balance results

## Strategy timing pass

The Night 10 pass left a gap between the fastest and slowest Hive builds.
The early Royal wins often came from Gravecoils reaching the garrison, while
Air Rush broke through with Ash shroud transports. The solo defender now
fields two more anti-air guns on Nights 5 and 6 and an armor-piercing gun in
the camp on Night 5. The faster builds have to work through this coverage.

The ammo reserve still holds up to 2,000 rounds. The nightly delivery drops
from 1,250 rounds to 900 on Night 8, 550 on Night 9, and 200 on Night 10.
Unused rounds carry forward. The smaller deliveries let sustained ground
assaults exhaust the reserve sooner, including builds that spend their
opening on mass breeding or scavenging.

| Named strategy | Previous median win | Current median win | Current winning nights |
|---|---:|---:|---:|
| Royal | 8 | 9 | 9 |
| Air Rush | 8 | 9 | 8–9 |
| Swarm | 13 | 10 | 10–11 |
| Ground Rush | 14 | 10 | 10–11 |
| Scavenge | 14 | 11 | 10–13 |

Each row covers the same 700 starts before and after the change, with 500
at 20 Hz and 200 at 60 Hz. The playtest policies used the same orders in
both builds. Royal won by Night 7 in 233 previous starts and zero current
starts. Air Rush's win rate by Night 8 fell from 89.3% to 25.9%.
Across all named policies, 86.6% of wins fell on Nights 9–11, up from 47.0%.
Regular Air still has the fastest median at Night 8.

Across 14,356 full campaigns, 82.9% of wins fell on Nights 9–11, up from
48.2% on the matched seeds. The overall median moved from Night 10 to
Night 9 and the winning range narrowed from Nights 6–18 to Nights 7–16.
Royal variants still have a pooled median of Night 8. Their wins by Night 7
fell from 384 to 3 out of 832 starts. Scavenge variants moved from a median
of Night 14 to Night 12, and all 832 won within the Night 18 cap.

The full campaigns and another 14,000 dedicated air and ground rushes
produced zero Night 1 wins and zero timeouts. The air opening used 2,000
seeds per frequency, starting at 700001 at 20 Hz and 710001 at 60 Hz. The
ground opening and the full campaigns reused the Night 10 pass parameters.
All 503 native tests passed. The 320-campaign Outpost control matched all
five previous CSVs byte for byte.

## Night 10 pacing

The target for this pass was a typical victory around Night 10. The previous
defense supplied 450 rounds every night, which let many established colonies
win on Night 6. Raising the ammunition alone pushed the median to Night 8
in the strategy matrix pilots. Early airborne and siege builds could still
overrun the fort while the defenders had ammunition.

That build mobilized its workers as soldiers from Night 3 and brought in
more anti-air guns before adding cannons, a mortar, and turrets. The first
night still started with 450 rounds. The next delivery stocked 2,000 rounds,
and subsequent deliveries added 1,250 rounds to whatever was left, up to 2,000.
An army that keeps the defenders firing can run down that reserve over
multiple assaults.

| Campaign batch | Starts | Won by Night 8, previous → current | Won by Night 9 | Won by Night 10 | Won by Night 11 | Won by Night 12 | Median win |
|---|---:|---:|---:|---:|---:|---:|---:|
| 11 named policies at 20 Hz | 5,500 | 86.4% → 20.2% | 42.9% | 54.9% | 63.8% | 64.7% | 10 |
| 128 variants at 20 Hz | 5,120 | 90.7% → 26.5% | 49.7% | 63.7% | 76.1% | 81.8% | 10 |
| 11 named policies at 60 Hz | 2,200 | 86.4% → 23.3% | 42.5% | 55.0% | 63.8% | 65.1% | 10 |
| 128 variants at 60 Hz | 1,536 | 90.6% → 27.5% | 50.7% | 63.5% | 76.1% | 82.3% | 9 |

Rates use all starts, including the stock policy. The batches reused the
seeds and frequencies below and extended the full campaigns to Night 18.
About 69% of the 13,643 wins occurred from Night 8 through Night 12. All
ten active named policies won within the cap. Thirteen matrix starts and
the 700 stock starts reached the cap.

The 14,356 full campaigns and 10,000 single-night ground rushes produced
zero Night 1 wins and zero timeouts. All 503 native tests passed. The
320-campaign Outpost control matched all five previous CSVs byte for byte.

## Earlier opening balance

The first pass aimed to make a first-night capture rare and give a developed
colony a better chance in the middle of the campaign. The tests used the
normal solo defender, the standard starting colony, and the same orders
players use in the game. Each full campaign ran until a Hive victory, a
timeout, or 16 nights.

### Defender tuning

That build fielded level-five machine guns from the first night and started
each night with 450 ammo instead of 1,000. The starting guns could stop a
small concentrated rush. A larger army could exhaust the stockpile by
keeping the defenders firing.

The previous opening fell to the mutated silt-widow rush in 49 of 500 starts
at 20 Hz and 22 of 200 starts at 60 Hz. Five thousand single-night rushes at
each frequency tested the different starting gun levels.

| Starting machine-gun level | Hive wins at 20 Hz | Hive wins at 60 Hz |
|---|---:|---:|
| 2 | 60 | 72 |
| 3 | 10 | 16 |
| 4 | 3 | 9 |
| 5 | 0 | 0 |

The ammo trials tested 450, 500, 600, and 750 rounds against the named
strategies. The smaller stockpile helped the swarm, culture, and scavenging
builds break through earlier. The final validation used 450 rounds on every
night, including the opening.

### Validation of the first pass

Each before-and-after pair used the same policies, seeds, and frequency. The
rates count every campaign in the batch, including the stock colony that
kept sending its five starting brood.

| Campaign batch | Starts per version | Night 1 wins before → after | Won by Night 6 before → after | Won by Night 8 before → after | Median winning night before → after |
|---|---:|---:|---:|---:|---:|
| 11 named policies at 20 Hz | 5,500 | 49 → 0 | 36.2% → 52.4% | 61.1% → 86.4% | 7 → 6 |
| 128 variants at 20 Hz | 5,120 | 0 → 0 | 35.2% → 66.9% | 63.6% → 90.7% | 8 → 6 |
| 11 named policies at 60 Hz | 2,200 | 22 → 0 | 38.6% → 52.9% | 61.9% → 86.4% | 7 → 6 |

The tuned 20 Hz matrix won on Nights 4–15. All ten active named policies won
by Night 11 in both matched batches. The stock colony reached the cap
without a win on every start. The 60 Hz matrix used 1,536 starts on fresh
seeds, with 1,391 wins by Night 8 and all wins by Night 15.

| Named policy at 20 Hz | Median winning night before → after |
|---|---:|
| Ground rush | 4 → 7 |
| Air rush | 6 → 6 |
| Swarm | 10 → 7 |
| Siege | 5 → 6 |
| Air | 7 → 6 |
| Pincer | 8 → 7 |
| Economy | 7 → 6 |
| Culture | 9 → 7 |
| Royal | 5 → 5 |
| Scavenge | 11 → 8.5 |

That build also repelled 10,000 single-night ground rushes, split
evenly between 20 Hz and 60 Hz. Across all 24,356 tuned starts, the Hive
earned zero Night 1 wins and no runs timed out.

The Outpost control replayed 320 campaigns across its ten named policies
with seeds 410001–410032. All five result CSVs matched byte for byte before
and after the Hive changes.

### Replay parameters for the first pass

Use the [headless playtest instructions](README.md#solo-hive-campaigns) and
the following batches. `--games` sets the number of seeds per policy.

| Strategy | Games per policy | First seed | Hz | Night cap |
|---|---:|---:|---:|---:|
| `all` | 500 | 610001 | 20 | 16 |
| `variants` | 40 | 620001 | 20 | 16 |
| `all` | 200 | 630001 | 60 | 16 |
| `variants` | 12 | 660001 | 60 | 16 |
| `rush` | 5,000 | 640001 | 20 | 1 |
| `rush` | 5,000 | 650001 | 60 | 1 |

The win rates describe the scripted solo builds and the tested campaign
window. The four baseline matrix runs that reached the cap played the
scavenging build. Their matched tuned runs all won.
