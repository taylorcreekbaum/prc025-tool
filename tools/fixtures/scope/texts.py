"""Titles, sources and notes of the scope fixtures. A decimal number in a
title or a note must be a number of the expected block (gen.py checks it)."""

COMMON = (" No reason of 'not supported' is raised, no override is entered and no Error is"
          " listed.")

TEXTS = {
    "scope-a-single-unit": {
        "title": "Arrangement (a): one synchronous unit on its own GSU, with relays at every"
                 " location Table 1 names for it",
        "source": "Architecture 1.3, arrangement (a); the unit, the GSU and the instrument"
                  " transformers at the generator of the worked examples of PRC-025-2, pages 59"
                  " to 109 (spec/examples, S1 to S4)",
        "notes": "The unit of the standard's examples with a unit auxiliary transformer on its"
                 " generator bus and one line to the grid. The relay at the unit terminals has"
                 " the unit alone behind it (architecture 6, row 8): syncGenerator, Options 1a to"
                 " 1c for the 21 and 2a to 2c for the 51V-R. The relay on the low-voltage side of"
                 " the GSU carries the whole generator zone (row 9): gsuSync, Options 7a to 9c."
                 " The relay on the feeder of the UAT has no generating unit behind it (row 4):"
                 " Options 13a and 13b for the 50 and the 51, and the measurement is usable. The"
                 " relays on the high-voltage side of the GSU and at both ends of the line reach"
                 " the grid without passing a GSU (row 6): interconnectionSync, Options 14a to"
                 " 16b. The field-forcing results are entered, so every option is available; the"
                 " relay at the remote end of the line needs the simulation at the remote end"
                 " (architecture 8.7) and has it. The two results on the line are of one case:"
                 " 438.2 Mvar at 351.2 kV at the high-voltage side of the GSU are 395.0 Mvar at"
                 " 341.8 kV at the remote end of the 18-mile line, during field-forcing; the"
                 " 0.85 per unit of Table 1 is the voltage at the remote end before"
                 " field-forcing. The simulated voltage at the generator bus is entered as"
                 " 21.758 kV, the 0.989 per unit of page 65 on 22 kV, which the standard prints"
                 " as 21.76 kV. Compared with spec/examples: the reach limit"
                 " of Option 1a along the maximum torque angle, 7.793 ohm secondary, is the value"
                 " printed on page 60, and the limit of Options 2a, 8a and 9a, 8.598 A secondary,"
                 " that of pages 68 and 85. Option 1c gives 11.625 ohm, the limit the"
                 " standard prints with two decimals on page 67. Option 1b differs from the"
                 " printed value in the fourth digit: the standard carries rounded intermediate"
                 " values (pages 61 to 74), the tool does not (architecture 8.5, architecture"
                 " 9.4). For the overcurrent options the limit of the tool is below the printed"
                 " one, because the standard divides by 1.73 where the tool uses the square"
                 " root of 3 (pages 72, 74 and 104 to 106): 8.171 A against 8.178 A at the relay"
                 " for Options 2b, 8b and 9b, 6.614 A against 6.622 A for Options 2c, 8c and 9c,"
                 " 6.548 A against 6.56 A for Options 15a and 16a. A pickup between the two"
                 " values meets the comparison of the tool and is below the value the example"
                 " prints. Option 14a gives the"
                 " limit of page 100 in primary ohms and another one in relay ohms, because"
                 " this plant has a voltage transformer of another ratio at the high-voltage"
                 " bus. The simulation at the high-voltage side and the unit"
                 " auxiliary transformer are this plant's own: Options 13a to 13b and 14b to 16b"
                 " are no example of the standard. Every element is Compliant." + COMMON,
        # Values the standard prints and values entered in the project,
        # quoted beside those of the tool.
        "printed": ["0.989", "21.76", "1.73", "8.178", "6.622", "6.56", "438.2", "395.0"],
    },
    "scope-b-1x1-shared-bus": {
        "title": "Arrangement (b): 1x1 combined cycle with both units on one generator bus and"
                 " one GSU",
        "source": "Architecture 1.3, arrangement (b); architecture 7, worked plants, 1x1 on one"
                  " GSU",
        "notes": "CTG and STG on one generator bus. The steam turbine runs only with the"
                 " combustion turbine: the dependence is entered and nothing else, and the states"
                 " 1x1 and Simple cycle CTG are generated (architecture 7). The relay of the CTG"
                 " is on its neutral-side CTs and measures its unit (architecture 5.3); the relay"
                 " of the STG is at its terminals. Both have one unit of two behind them (row 8):"
                 " syncGenerator. The 21 of the CTG is evaluated for 1x1 and for Simple cycle"
                 " CTG, because the calculated voltage of Option 1b reads both units through"
                 " the GSU; its 51V-C under Option 3 reads its own unit only, and one"
                 " configuration stands for both states. The elements of the STG are evaluated"
                 " for 1x1 alone, the only state with the STG in service. The relay on the"
                 " low-voltage side of the GSU carries both units (row 9): gsuSync, two"
                 " configurations, and 1x1 governs. The relays on the high-voltage side and on"
                 " the line are interconnectionSync. No simulation and no measurement of the UAT"
                 " are entered: the c options, Options 14b to 16b and Option 13b are"
                 " missingInputs and the verdicts rest on the other options. The settings are"
                 " entered in primary ohms, primary amperes and multiples of the CT rating."
                 " Every element is Compliant." + COMMON,
    },
    "scope-c-1x1-separate-gsu": {
        "title": "Arrangement (c): 1x1 combined cycle, each unit on its own GSU, one"
                 " high-voltage bus",
        "source": "Architecture 1.3, arrangement (c); architecture 6, row 8 and rule 2",
        "notes": "The CTG has a generator bus with the UAT of the plant; the STG is the only"
                 " unit on its GSU and its relay sits between the unit and the GSU. That relay"
                 " has the unit alone behind it (row 8): its 21 and its 51V-C keep the unit"
                 " rows, Options 1a to 1c and 3, and its 67 is evaluated as gsuSync under"
                 " Options 9a to 9c, the rows Table 1 writes for a 67 at a GSU (architecture 6,"
                 " rule 2); applicationRule is 8 for all three. The relay at the CTG terminals"
                 " is syncGenerator, the relay on the low-voltage side of GSU 1 is gsuSync (row"
                 " 9). Each generator zone holds one unit, so the elements of the CTG side are"
                 " evaluated once, with the CTG in service (Simple cycle CTG, which also stands"
                 " for 1x1), and those of the STG side once, for 1x1. The line relay has both"
                 " units behind it and is evaluated for 1x1 and for Simple cycle CTG. The c"
                 " options, Options 14b to 16b and 13b are missingInputs: no simulation and no"
                 " UAT measurement are entered. Every element is Compliant." + COMMON,
    },
    "scope-d-common-hv-bus": {
        "title": "Arrangement (d): three independent units, each on its own GSU, on one"
                 " high-voltage bus",
        "source": "Architecture 1.3, arrangement (d); architecture 7, items 3 and 9",
        "notes": "No dependence is entered: every unit is a group of its own with the states"
                 " in service and out of service. A relay behind one GSU is evaluated for its"
                 " unit in service; the relay on the line has the three units behind it and is"
                 " evaluated for the seven combinations with at least one of them in service,"
                 " all three in service first, and that one governs. The relay of G2 is on its"
                 " neutral-side CTs. The relays of G1 and G2 are set in per unit of the relay"
                 " base (reach, pickup and control voltage), the others in secondary quantities."
                 " The station service transformer on the bus of G1 serves all three units: its"
                 " measurement is taken with the three units at their Real Power basis, it is"
                 " usable, and Options 13a and 13b are both available. The c options and"
                 " Options 14b to 16b are missingInputs. Every element is Compliant." + COMMON,
    },
    "scope-e-separate-interconnections": {
        "title": "Arrangement (e): two units, each with its own GSU and its own line to the grid",
        "source": "Architecture 1.3, arrangement (e); architecture 8.1 (nominal voltage)",
        "notes": "Two units with nothing in common but the site: each has a GSU, a line and a"
                 " grid symbol of its own, at two system voltages. Every element has one unit"
                 " behind it and is evaluated for that unit in service; the nominal voltage of"
                 " an interconnection element is that of its own high-voltage bus (architecture"
                 " 8.1). The CT on the high-voltage side of GSU 2 is connected on a tap of its"
                 " winding; the relay is programmed with the ratio of that tap, so no Warning is"
                 " raised (a programmed ratio other than the installed one is the subject of"
                 " m09-basis-record). Every element is Compliant." + COMMON,
    },
    "scope-f-2x1": {
        "title": "Arrangement (f): 2x1 combined cycle and the six generated states",
        "source": "Architecture 1.3, arrangement (f); architecture 7, worked plants, 2x1",
        "notes": "CTG1 and CTG2 on GSU-A, the STG with the UAT on GSU-B. The STG runs only with"
                 " CTG1 or CTG2: the dependence is entered and no change, so the six states of"
                 " the block are generated and evaluated (architecture 7): Simple cycle CTG1,"
                 " Simple cycle CTG2, Simple cycle CTG1 + CTG2, 1x1 with CTG1, 1x1 with CTG2"
                 " and 2x1. The configurations of every element are those of the table of the"
                 " worked plants: an element at CTG1 is evaluated for Simple cycle CTG1 + CTG2"
                 " and Simple cycle CTG1, each also standing for the states that differ only in"
                 " the STG; an element at the STG once; the tie line for all six, and 2x1"
                 " governs there. The 21 of CTG1 and the 21 of CTG2 have the same reach and"
                 " meet Options 1a and 1b in both of their configurations; the configuration"
                 " with one combustion turbine alone on GSU-A governs Option 1b, because the"
                 " calculated voltage at the generator bus is lower there (architecture 7, item"
                 " 10). A reach that holds with both turbines in service and fails with one is"
                 " the subject of m14-reach-set-in-the-wrong-configuration. Every element is"
                 " Compliant." + COMMON,
    },
    "scope-g-asynchronous-one-symbol": {
        "title": "Arrangement (g): wind plant drawn with one resource symbol",
        "source": "Architecture 1.3, arrangement (g); architecture 6, checks; architecture 8.2"
                  " (load tap changer)",
        "notes": "Forty turbines drawn as one symbol behind an equivalent turbine transformer and"
                 " collector feeder, a capacitor bank and a STATCOM on the collector bus, a main"
                 " transformer with a load tap changer on its high-voltage winding. With one"
                 " symbol the relay on the equivalent feeder carries the whole generator zone,"
                 " like the relay on the low-voltage side of the main transformer (row 11):"
                 " gsuAsync, Options 10 to 12, and Option 5b is in no cell. The relays on the"
                 " high-voltage side and on the line are interconnectionAsync, Options 17 to"
                 " 19. The voltage on the generator side is the nominal voltage through the"
                 " ratio with the tap changer at the end of its range that gives the lowest"
                 " voltage, 31.364 kV. The reactive devices behind an element are in its"
                 " criterion (architecture 5.6): the feeder relay has none behind it, the"
                 " relays at the main transformer have both. The elements at the main"
                 " transformer and on the line carry the same settings as in"
                 " scope-g-asynchronous-by-feeder and get the same application and the same"
                 " limits. The plant has no unit auxiliary transformer: the loss of the"
                 " station service of a wind plant takes no generating unit out of service"
                 " (architecture 4.2), so no relay of this plant is held against Option 13a"
                 " or 13b. Every element is Compliant." + COMMON,
    },
    "scope-g-asynchronous-by-feeder": {
        "title": "Arrangement (g): the same wind plant drawn by collector feeder",
        "source": "Architecture 1.3, arrangement (g); architecture 6, checks; architecture 14"
                  " (Option 5b)",
        "notes": "The plant of scope-g-asynchronous-one-symbol drawn with its three collector"
                 " feeders. A feeder relay has one symbol of three behind it (row 10):"
                 " asyncGenerator, Option 4 for the 21, Options 5a and 5b for the 50 and the 51,"
                 " Option 6 for the 51V-C. Option 5b is calculated for the time elements: the"
                 " capability curve of the turbines, the low side of the pickup tolerance and"
                 " both terms of the time tolerance are entered; for the instantaneous element"
                 " no tolerance is entered and Option 5b is missingInputs. The resource symbols"
                 " are in service together (architecture 7, item 5): every element is evaluated"
                 " for one configuration. The relays at the main transformer and on the line"
                 " have the same application and the same limits as in the drawing with one"
                 " symbol: gsuAsync with Options 10 to 12, interconnectionAsync with Options 17"
                 " to 19. Every element is Compliant." + COMMON,
    },
    "scope-h-hybrid-shared-bus": {
        "title": "Arrangement (h): gas turbine and battery storage on one generator bus and one"
                 " GSU",
        "source": "Architecture 1.3, arrangement (h); architecture 6, rows 7, 8 and 10;"
                  " architecture 9.4 (hybrid rule)",
        "notes": "A synchronous unit and a battery storage system behind its own transformer on"
                 " one generator bus. The relay of G1 has the synchronous unit behind it (row"
                 " 8): syncGenerator; the storage is a relevant unit for Options 1b and 2b,"
                 " whose voltage is calculated from the flow of the whole zone, so the element"
                 " is evaluated with and without it. The relay on the storage feeder is"
                 " asyncGenerator (row 10), Options 5a and 5b, both calculated. The relay on"
                 " the low-voltage side of the GSU has both types behind it (row 7): gsuHybrid,"
                 " each option the pair of a synchronous and an asynchronous option; the"
                 " criterion is the vector sum of 115 % of the synchronous and 130 % of the"
                 " asynchronous part and the voltage that of the synchronous option, also in"
                 " the configuration with the storage alone (architecture 9.4). The relays on"
                 " the high-voltage side and on the line are interconnectionHybrid. Three"
                 " configurations: both in service, G1 alone, the storage alone; both in"
                 " service governs. The c options and the b options of the interconnection are"
                 " missingInputs. Every element is Compliant." + COMMON,
    },
    "scope-h-hybrid-separate-gsu": {
        "title": "Arrangement (h): synchronous unit and solar plant on separate GSUs with a"
                 " common high-voltage bus",
        "source": "Architecture 1.3, arrangement (h); architecture 6, rows 6, 9 and 11",
        "notes": "Each type of generation has a generator zone of its own, so the hybrid rule"
                 " applies on the line only. The relays of G1 and of GSU 1 are syncGenerator and"
                 " gsuSync; the relay on the low-voltage side of GSU 2 carries the solar plant"
                 " (row 11): gsuAsync, Options 11 and 12. On the high-voltage side each"
                 " transformer relay has one type behind it: interconnectionSync at GSU 1,"
                 " interconnectionAsync at GSU 2. The line relay has both: interconnectionHybrid,"
                 " Options 14a+17 and 16a+19 calculated, and it is evaluated for both in"
                 " service, G1 alone and the solar plant alone. The UAT of G1 has no"
                 " measurement: Option 13a decides. Every element is Compliant." + COMMON,
    },
    "scope-three-winding-gsu-two-units": {
        "title": "Two units on the low-voltage windings of a three-winding GSU",
        "source": "Architecture 1.3, supported arrangements, three-winding GSU; architecture 8.5 and 8.6",
        "notes": "G1 and G2 on the two low-voltage windings of one GSU, each with its relay"
                 " at the unit; a UAT on the bus of G1. A relay at a unit has its unit alone"
                 " behind it (row"
                 " 8): syncGenerator. The calculated voltage of Options 1b and 2b is found on"
                 " the star equivalent of the transformer with both units feeding it, so the"
                 " other unit is relevant and the element is evaluated with both in service and"
                 " with its own unit alone; under Option 3 the 51V-C of G2 reads its own unit"
                 " only. The elements on the generator side list the register entry"
                 " three-winding-star-equivalent, which extends Table 1, and carry the mark;"
                 " the elements on the high-voltage side and on the line do not have the"
                 " transformer between them and the grid and carry no mark (architecture 5.5)."
                 " The relay between the bus of G1 and its winding carries all that enters the"
                 " winding, the unit with the UAT tap (row 9): gsuSync, Options 7a to 8c, with"
                 " the voltages of the unit relay and with the mark. The 51 of the UAT has no"
                 " generating unit behind it (row 4): Option 13a, and no mark, because Options"
                 " 13a and 13b read no voltage through the GSU (architecture 8.6). No"
                 " measurement and no simulation are entered: Option 13b, the c options and"
                 " Options 14b to 16b are missingInputs."
                 " Every element is Compliant." + COMMON,
    },
    "m12-setting-equal-to-its-limit": {
        "title": "A setting equal to its limit does not pass, whatever the last binary place"
                 " of the arithmetic",
        "source": "Architecture 10.2 (a setting equal to its limit) and architecture 9.4"
                  " (numerical policy); PRC-025-2, Table 1, Options 3 and 13b",
        "notes": "One unit on a 13.8 kV generator bus with a voltage transformer of 14 400/120 V."
                 " The limit of Option 3 is 75 % of the generator bus voltage, 10.35 kV, which"
                 " is 86.25 V at the relay and 75 % of the nominal voltage of the relay. The"
                 " 51V-C of relay R-G1A is set at 86.25 V and that of relay R-G1B at 75 % of"
                 " nominal: each equals the limit. Table 1 asks for a setting below the limit,"
                 " so Option 3 is not met, the margin is 0.0 % and both elements are"
                 " NonCompliant. In double precision the limit comes out one binary place above"
                 " the converted setting; that difference decides nothing (architecture 10.2)."
                 " The bound on the setting is the next value below: 86.24 V and 74.99 %. The 51"
                 " of the UAT is set at 3.5 A at the relay, 420.0 A primary, which is 150 % of"
                 " the measured 280 A: it equals the limit of Option 13b, the option is not met"
                 " with a margin of 0.0 % and the bound is 3.501 A. Option 13a is not met"
                 " either, so the element is NonCompliant." + COMMON,
    },
    "m14-reach-set-in-the-wrong-configuration": {
        "title": "A reach that holds with both combustion turbines in service fails with one"
                 " alone: the most restrictive configuration governs",
        "source": "Architecture 7, item 10, and architecture 10.3; the plant of scope-f-2x1 with"
                  " the relays of the two combustion turbines",
        "notes": "The 2x1 block of scope-f-2x1: CTG1 and CTG2 on GSU-A, the STG on GSU-B, the six"
                 " generated states. The 21 of CTG1 is NonCompliant, meets-no-option. Its reach"
                 " was chosen under Option 1b with both combustion turbines in service, where"
                 " it has a margin of 2.6 %. With CTG1 alone on GSU-A the calculated voltage at"
                 " the generator bus is lower, the limit is smaller, and the same reach fails"
                 " Option 1b by 11.1 %: that configuration governs the option (architecture"
                 " 7, item 10). Option 1a is not met either (-5.3 %) and Option 1c has no"
                 " simulation. The 21 of CTG2, with a shorter reach, meets Options 1a and 1b"
                 " in both configurations. Every other element is Compliant." + COMMON,
    },
    "m16-hybrid-pairs-with-a-simulated-option": {
        "title": "The six hybrid pairs with a simulated option: with the resources alone in"
                 " service the asynchronous criterion is used at the simulated voltage and the"
                 " simulated Reactive Power is not added",
        "source": "Owner's answers of 2026-12-24 (hybrid plant with a field-forcing simulation);"
                  " architecture 8.7 and 9.4; PRC-025-2, Attachment 1 (hybrid rule) and Table 1,"
                  " Options 7c, 8c, 9c, 10 to 12, 14b, 15b, 16b and 17 to 19; the plant of"
                  " scope-h-hybrid-shared-bus",
        "notes": "The gas turbine G1 and the battery storage of scope-h-hybrid-shared-bus on one"
                 " generator bus, with the relays that carry both types of generation: on the"
                 " low-voltage side of the GSU (row 7, gsuHybrid: pairs 7+10 for the 21, 8+11 for"
                 " the 51, 9+12 for the 67) and on the high-voltage side and the line (row 6,"
                 " interconnectionHybrid: pairs 14+17, 15+18, 16+19). Each element is evaluated"
                 " for three configurations: both in service, G1 alone and the battery storage"
                 " alone. Each element holds three simulation results at the place of the relay:"
                 " one entered for the configuration with both in service, one entered for the"
                 " battery storage alone, and one entered without a configuration, by which the"
                 " user states that it bounds every other configuration (input"
                 " simulation-bounds-every-configuration). With both in"
                 " service the criterion is the vector sum of 115 % of the Real Power of G1 with"
                 " the simulated Reactive Power, 46 Mvar at the generator bus and 41 Mvar at the"
                 " high-voltage side, and 130 % of the storage at its rated power factor, at the"
                 " simulated voltage of 13.25 kV or 121.4 kV. With G1 alone the second result"
                 " gives the Reactive Power and the voltage, 13.1 kV or 120.6 kV. With the"
                 " battery storage alone no synchronous unit is in service: the criterion is the"
                 " asynchronous part alone, 130 % of the storage, the voltage is the simulated"
                 " voltage of the result entered for that configuration, 12.42 kV or 118.2 kV, and"
                 " no simulated Reactive Power is added. That result was simulated with the"
                 " storage alone: it holds 0 Mvar and started from 0 MW of synchronous units, and"
                 " the Real Power it started from is checked against a sum of 0 MW, not against"
                 " the 50 MW of G1, which is out of service. A result with 0 Mvar is used for no"
                 " configuration with a synchronous unit in service (architecture 8.7). The"
                 " register entry hybrid-voltage-of-synchronous-option is"
                 " listed on every element. The six pairs with a simulated option are"
                 " calculated: 7c+10, 8c+11, 9c+12, 14b+17, 15b+18 and 16b+19; in each the"
                 " configuration with both in service governs. Every element is"
                 " Compliant." + COMMON,
    },
}
