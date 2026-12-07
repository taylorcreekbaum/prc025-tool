import { describe, expect, it } from "vitest";
import { invalidMessage } from "./Dialog";

const tabs = (...labels: string[]) => labels.map((label) => ({ label }));

describe("the note beside a disabled OK button", () => {
  it("asks for the highlighted field, or fields, when they are in view", () => {
    expect(invalidMessage(new Map([["a", null]]), null, [])).toBe("Correct the highlighted field to continue.");
    expect(
      invalidMessage(
        new Map([
          ["a", "general"],
          ["b", "general"],
        ]),
        "general",
        [],
      ),
    ).toBe("Correct the highlighted fields to continue.");
  });

  it("names the tab when nothing highlighted is in view", () => {
    expect(invalidMessage(new Map([["a", "ratings"]]), "general", tabs("Ratings"))).toBe(
      "Correct the highlighted field on the Ratings tab to continue.",
    );
    expect(
      invalidMessage(
        new Map([
          ["a", "ratings"],
          ["b", "curve"],
          ["c", "notes"],
        ]),
        "general",
        tabs("Ratings", "Curve", "Notes"),
      ),
    ).toBe("Correct the highlighted fields on the Ratings, Curve and Notes tabs to continue.");
  });

  it("says that there is more than what is in view", () => {
    expect(
      invalidMessage(
        new Map([
          ["a", "general"],
          ["b", "curve"],
        ]),
        "general",
        tabs("Curve"),
      ),
    ).toBe("Correct the highlighted fields to continue, also on the Curve tab.");
    // A field above the tabs is in view whichever tab is shown.
    expect(
      invalidMessage(
        new Map<string, string | null>([
          ["a", null],
          ["b", "curve"],
          ["c", "notes"],
        ]),
        "general",
        tabs("Curve", "Notes"),
      ),
    ).toBe("Correct the highlighted fields to continue, also on the Curve and Notes tabs.");
  });
});
