import { describe, expect, it } from "vitest";
import { CHROME_RULES, MARK_RULES, PLOT_TOKENS, SERIES_HUES, plotStyleSheet, standaloneStyleSheet } from "./style";

const tokenNames = new Set(PLOT_TOKENS.map((token) => token.name));
const tokensUsed = (rules: string) => [...rules.matchAll(/var\(--plot-([a-z0-9-]+)\)/g)].map((match) => match[1] ?? "");

describe("the style sheet of the plots", () => {
  it("uses no colour that is not a token: every rule of a mark takes its colours from the tokens", () => {
    for (const rules of [MARK_RULES, CHROME_RULES]) {
      expect(rules).not.toMatch(/#[0-9a-fA-F]{3,8}\b/);
      expect(rules).not.toMatch(/\brgba?\(/);
      for (const name of tokensUsed(rules)) expect(tokenNames.has(name), name).toBe(true);
    }
  });

  it("defines every token for the light and for the dark theme, under the attribute the application sets", () => {
    const sheet = plotStyleSheet();
    expect(sheet).toContain('.plot{--plot-font:inherit;');
    expect(sheet).toContain(':root[data-theme="dark"] .plot{--plot-font:inherit;');
    for (const token of PLOT_TOKENS) {
      expect(sheet).toContain(`--plot-${token.name}:${token.light}`);
      expect(sheet).toContain(`--plot-${token.name}:${token.dark}`);
    }
  });

  it("takes surface, text, grid and status colours from the variables of the application, with a fallback", () => {
    const byName = new Map(PLOT_TOKENS.map((token) => [token.name, token]));
    const expected: Record<string, string> = {
      surface: "--surface",
      ink: "--text",
      "ink-muted": "--text-muted",
      grid: "--border",
      frame: "--border-strong",
      focus: "--focus",
      danger: "--danger",
    };
    for (const [name, variable] of Object.entries(expected)) {
      const token = byName.get(name);
      expect(token?.light.startsWith(`var(${variable}, #`), name).toBe(true);
      expect(token?.dark.startsWith(`var(${variable}, #`), name).toBe(true);
    }
  });

  it("paints the three kinds of line with the hues that were validated for each surface", () => {
    const value = (name: string, mode: "light" | "dark") => PLOT_TOKENS.find((token) => token.name === name)?.[mode];
    expect([value("series-1", "light"), value("series-2", "light"), value("series-3", "light")]).toEqual([...SERIES_HUES.light.hues]);
    expect([value("series-1", "dark"), value("series-2", "dark"), value("series-3", "dark")]).toEqual([...SERIES_HUES.dark.hues]);
    expect(new Set([...SERIES_HUES.light.hues, ...SERIES_HUES.dark.hues]).size).toBe(6);
  });

  it("tells every kind of line from every other by its pattern, not by its colour alone", () => {
    const rule = (name: string) => new RegExp(`\\.${name}\\{([^}]*)\\}`).exec(MARK_RULES)?.[1] ?? "";
    const pattern = (name: string) => /stroke-dasharray:([^;}]+)/.exec(rule(name))?.[1] ?? "solid";
    const width = (name: string) => /stroke-width:([^;}]+)/.exec(rule(name))?.[1] ?? "";
    const lines = ["plot-rx-characteristic", "plot-rx-mta", "plot-rx-blinder", "plot-rx-encroachment", "plot-rx-limit", "plot-rx-ray"];
    const looks = lines.map((name) => `${pattern(name)} / ${width(name)}`);
    expect(new Set(lines.map(pattern)).size).toBe(lines.length);
    expect(new Set(looks).size).toBe(lines.length);
    expect(pattern("plot-rx-characteristic")).toBe("solid");
    // The operating region is the only fill.
    expect(rule("plot-rx-region")).toContain("stroke:none");
    for (const name of lines) expect(rule(name)).toContain("fill:none");
  });

  it("gives the two load marks different fills as well as different shapes", () => {
    expect(MARK_RULES).toContain(".plot-rx-quiet .plot-mark{fill:var(--plot-surface);stroke:var(--plot-ink)");
    expect(MARK_RULES).toContain(".plot-rx-operating .plot-mark{fill:var(--plot-danger)");
  });
});

describe("the style sheet of an exported drawing", () => {
  const sheet = standaloneStyleSheet();

  it("holds the rules of the marks with every colour written out", () => {
    expect(sheet).not.toContain("var(");
    expect(sheet).toContain(".plot-rx-characteristic{fill:none;stroke:#0b62c4;stroke-width:2");
    expect(sheet).toContain(".plot-rx-blinder{fill:none;stroke:#c2570c");
    expect(sheet).toContain(".plot-rx-encroachment{fill:none;stroke:#008f74");
    expect(sheet).toContain(".plot-surface{fill:#ffffff}");
    expect(sheet.split("\n")).toHaveLength(MARK_RULES.split("\n").length);
  });

  it("needs no token that only the page has", () => {
    for (const name of tokensUsed(MARK_RULES)) {
      expect(PLOT_TOKENS.find((token) => token.name === name)?.standalone, name).not.toBeNull();
    }
  });

  it("does not carry the rules of the tool bar, the legend of the page or the table", () => {
    expect(sheet).not.toContain(".plot-toolbar");
    expect(sheet).not.toContain(".plot-table");
    expect(sheet).not.toContain(".plot-readout");
  });
});
