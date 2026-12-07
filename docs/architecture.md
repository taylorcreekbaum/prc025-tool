# Architecture

PRC-025 Loadability Studio evaluates load-responsive protective relay settings
against NERC Reliability Standard PRC-025-2 (Generator Relay Loadability) and
produces the evidence Measure M1 asks for.

## Layout

| Path | What it is |
| --- | --- |
| `crates/engine` | Calculation engine. Pure Rust, no I/O, no clock. `model.rs` is the project file format, `result.rs` is the output format. |
| `crates/report` | Evidence report: structured report model, Typst markup, PDF (feature `pdf`), CSV. |
| `crates/wasm` | WebAssembly bindings of the engine for the browser build and UI tests. |
| `app` | Web UI (React + TypeScript + Vite). One-line builder, property dialogs, results, report preview. |
| `app/src-tauri` | Desktop shell (Tauri v2). Calls the native engine and report crates; owns file dialogs. |
| `spec` | PRC-025-2 Table 1 as data and the standard's worked examples as test vectors. |
| `docs/calculation-basis.md` | The calculation method for every option, traced to the standard. |

The UI never calculates. It sends the project to the engine and renders what
comes back, so the screen, the PDF and the exports always show the same
numbers. The engine is the same code natively (desktop) and as WebAssembly
(browser build, UI tests).

TypeScript types in `app/src/engine/bindings` are generated from the Rust
model (`node scripts/gen-types.mjs`); never edit them by hand.

## Engine contract

```rust
pub fn evaluate(project: &Project) -> Evaluation;          // never panics, never fails
pub fn evaluate_json(project_json: &str) -> Result<String, EngineError>;
pub fn new_project() -> Project;                            // empty, schema_version set
pub fn example_projects() -> Vec<ExampleProject>;           // built-in examples
```

`evaluate` is total: bad or missing data becomes diagnostics and `Incomplete`
results, never an error or a panic. Results are deterministic and ordered
(elements in diagram order, options simplest first).

## From diagram to application

1. **Electrical nodes.** Power edges and bus ports are merged (union-find).
   Normally-open breakers do not connect their sides. Series devices
   (breaker, CT, line) have zero impedance for this purpose; transformers
   separate voltage levels.
2. **Relay location.** An element measures at its CT (or, for a trip unit, at
   its breaker). Removing that series device splits the network: the side
   that still reaches a `grid` node is *toward the Transmission system*; the
   other side is *behind the relay*. If the network does not split (parallel
   paths) or both sides reach a grid, the topology is one Table 1 does not
   directly address: the element is evaluated as if all generation in the
   plant flowed through it, marked `ReviewRequired`, and the reason is stated.
3. **Generation behind the relay** is every synchronous generator,
   asynchronous resource and reactive device on the behind side. Loads are
   never subtracted.
4. **Location class.**
   - *UAT*: the device is in series with the high-voltage terminal of a
     transformer whose role is `Uat`, with no generation behind it.
   - *Generator side*: a `Gsu` transformer lies between the relay and the
     grid.
   - *Interconnection*: no `Gsu` lies between the relay and the grid, and
     generation is behind the relay (high side of the GSU, or anywhere along
     the Elements connecting it to the Transmission system, including the
     remote end of a line).
   - Otherwise the element is `NotApplicable` (no generation behind it).
5. **Generation type** is synchronous, asynchronous or combined (hybrid),
   from the units behind the relay.
6. **Applied-on** (`Auto`): on the generator side, an element is a
   *generating unit* relay when it is one of the types Table 1 lists only for
   generating units (51V-R, 51V-C, Option 5b) or when a single unit (or only
   aggregation Elements of dispersed resources) is behind it; it is a *GSU*
   relay when it is a 67, or when several synchronous units are aggregated
   behind it at the GSU low-voltage terminals. The user can override. The
   numbers do not depend on this choice; only the option label does.

## Option mapping

| Location | Type behind | 21 | 50 / 51 | 51V-R | 51V-C | 67 |
| --- | --- | --- | --- | --- | --- | --- |
| Generating unit | synchronous | 1a 1b 1c | 2a 2b 2c | 2a 2b 2c | 3 | 9a 9b 9c |
| Generating unit | asynchronous | 4 | 5a 5b | 5a 5b | 6 | 12 |
| GSU generator side | synchronous | 7a 7b 7c | 8a 8b 8c | 2a 2b 2c | 3 | 9a 9b 9c |
| GSU generator side | asynchronous | 10 | 11 | 5a 5b | 6 | 12 |
| GSU generator side | combined | 7x+10 | 8x+11 | 2x+5a | 3 | 9x+12 |
| UAT high side | any | n/a | 13a 13b | n/a | n/a | 13a 13b |
| Interconnection | synchronous | 14a 14b | 15a 15b | 15a 15b | n/a | 16a 16b |
| Interconnection | asynchronous | 17 | 18 | 18 | n/a | 19 |
| Interconnection | combined | 14x+17 | 15x+18 | 15x+18 | n/a | 16x+19 |

Where Table 1 has no row for a relay type at a location (for example a 67 at
generator terminals, or a 51V on the high side), the nearest row is used and
the result carries a note saying so.

Elements directional toward the generator are `NotApplicable`. Elements with a
claimed exclusion are `Excluded` and reported with the exclusion text and the
entity's justification.

## Option selection

All options whose inputs are present are calculated and reported. The
*governing* option is the most precise available one (c over b over a; 13b
over 13a; 5b over 5a; 14b over 14a ...), unless the entity elects a specific
option on the element. Unavailable options list exactly what is missing so
the UI can say what to enter to unlock them.

## Settings: programmed versus installed

A relay acts on secondary quantities. Each setting is converted in two steps:

1. *Entered unit to relay terminals*, using what is **programmed in the
   relay** (programmed CT and VT ratios, nominal current and voltage, MVA and
   kV base), because that is how the relay interprets the number.
2. *Relay terminals to the primary circuit*, using the **installed** CT and VT
   ratios on the diagram, because that is what the relay is really connected
   to.

Compliance is tested on the result of step 2. When programmed and installed
values differ, both interpretations are reported side by side and a
`ct-ratio-mismatch` / `vt-ratio-mismatch` diagnostic is raised. Instrument
transformers whose ratio basis is `Unverified` raise a caution.

| Entered as | Relay terminals |
| --- | --- |
| secondary A | value |
| primary A | value / programmed CTR |
| multiple of CT rating | value x programmed CT secondary |
| multiple of nominal | value x relay nominal current |
| per unit of base | value x base MVA / (sqrt3 x base kV) / programmed CTR |
| secondary ohms | value |
| primary ohms | value x programmed CTR / programmed VTR |
| per unit / percent ohms | (value x base kV^2 / base MVA) x programmed CTR / programmed VTR |
| secondary V (L-L or L-N) | value |
| primary kV | value x 1000 / programmed VTR |
| per unit / percent of nominal | value x programmed nominal voltage |

Primary current = secondary A x installed CTR (divided by sqrt3 for
delta-connected CTs). Primary ohms = secondary ohms x installed VTR /
installed CTR. Primary kV = secondary V x installed VTR / 1000.

## Reports

The report is built from the `Evaluation`, never recalculated. For every
element it states: identification, location and installed instrument
transformers, the application and how it was derived, the generation behind
the relay with capability sources, the Table 1 option text verbatim, every
calculation step with formula, substitution and result, the setting as
entered / at the relay / in the primary circuit, the limit, the margin and
the result. Excluded and not-applicable elements are listed with reasons.
The one-line diagram is embedded.
