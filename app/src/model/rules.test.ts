import { describe, expect, it } from "vitest";
import { edge, node, project } from "../test/fixtures";
import { checkConnection, nextBusPort, resolveBusPort } from "./rules";

const p = project(
  [
    node("bus", "bus", 0, 0),
    node("bus2", "bus", 0, 300),
    node("g", "syncGenerator", 0, 100),
    node("cb", "breaker", 100, 100),
    node("ct", "ct", 200, 100),
    node("ct2", "ct", 200, 300),
    node("vt", "vt", 300, 100),
    node("r", "relay", 400, 100),
    node("r2", "relay", 400, 300),
  ],
  [edge("e1", ["cb", "a"], ["bus", "p0"]), edge("s1", ["ct", "s"], ["r", "i"], "signal")],
);
const ref = (n: string, port: string) => ({ node: n, port });
const ok = (from: [string, string], to: [string, string]) => checkConnection(p, ref(...from), ref(...to));

describe("connection rules", () => {
  it("connects power to power", () => {
    const check = ok(["g", "t"], ["cb", "b"]);
    expect(check).toMatchObject({ ok: true, kind: "power" });
    expect(ok(["ct", "a"], ["cb", "b"]).ok).toBe(true);
    expect(ok(["vt", "p"], ["bus", "bus"]).ok).toBe(true);
    expect(ok(["bus", "bus"], ["bus2", "bus"]).ok).toBe(true);
  });

  it("refuses power to signal in either direction", () => {
    expect(ok(["g", "t"], ["r", "i"]).ok).toBe(false);
    expect(ok(["ct", "s"], ["cb", "a"]).ok).toBe(false);
    expect(ok(["bus", "bus"], ["vt", "s"]).ok).toBe(false);
    expect(ok(["r", "v"], ["vt", "p"]).ok).toBe(false);
  });

  it("wires a CT secondary only to a relay current input", () => {
    expect(ok(["ct2", "s"], ["r", "i"])).toMatchObject({ ok: true, kind: "signal" });
    expect(ok(["ct2", "s"], ["r", "v"]).ok).toBe(false);
    expect(ok(["ct2", "s"], ["ct", "s"]).ok).toBe(false);
    expect(ok(["ct2", "s"], ["vt", "s"]).ok).toBe(false);
  });

  it("wires a VT secondary only to a relay voltage input", () => {
    expect(ok(["vt", "s"], ["r", "v"])).toMatchObject({ ok: true, kind: "signal" });
    expect(ok(["vt", "s"], ["r", "i"]).ok).toBe(false);
  });

  it("refuses relay to relay", () => {
    expect(ok(["r", "i"], ["r2", "i"]).ok).toBe(false);
    expect(ok(["r", "i"], ["r2", "v"]).ok).toBe(false);
  });

  it("stores signal wires from the instrument transformer to the relay, whichever way they were drawn", () => {
    const drawnBackwards = ok(["r2", "i"], ["ct2", "s"]);
    expect(drawnBackwards).toEqual({
      ok: true,
      kind: "signal",
      from: { node: "ct2", port: "s" },
      to: { node: "r2", port: "i" },
    });
  });

  it("refuses a connection from a component to itself", () => {
    expect(ok(["cb", "a"], ["cb", "b"]).ok).toBe(false);
    expect(ok(["cb", "a"], ["cb", "a"]).ok).toBe(false);
    expect(ok(["bus", "bus"], ["bus", "bus"]).ok).toBe(false);
  });

  it("refuses a second wire between the same two ports, in either direction", () => {
    expect(ok(["ct", "s"], ["r", "i"]).ok).toBe(false);
    expect(ok(["r", "i"], ["ct", "s"]).ok).toBe(false);
    // Any port of a bus is the same electrical node.
    expect(ok(["cb", "a"], ["bus", "bus"]).ok).toBe(false);
    expect(ok(["bus", "p7"], ["cb", "a"]).ok).toBe(false);
  });

  it("lets several wires share one port", () => {
    expect(ok(["cb", "a"], ["g", "t"]).ok).toBe(true);
    expect(ok(["ct2", "s"], ["r", "i"]).ok).toBe(true);
    expect(ok(["cb", "b"], ["bus", "bus"]).ok).toBe(true);
  });

  it("refuses unknown components and ports with a reason", () => {
    expect(ok(["nope", "t"], ["g", "t"])).toMatchObject({ ok: false });
    const unknownPort = ok(["g", "zz"], ["cb", "a"]);
    expect(unknownPort.ok).toBe(false);
    if (!unknownPort.ok) expect(unknownPort.reason.length).toBeGreaterThan(0);
  });

  it("leaves the wire being reconnected out of the duplicate check", () => {
    expect(checkConnection(p, ref("cb", "a"), ref("bus", "bus"), "e1").ok).toBe(true);
  });
});

describe("bus ports", () => {
  it("gives each new bus connection the next free pN", () => {
    expect(nextBusPort(p.edges, "bus")).toBe("p1");
    expect(nextBusPort(p.edges, "bus2")).toBe("p0");
    const more = [...p.edges, edge("e2", ["bus", "p1"], ["g", "t"]), edge("e3", ["bus", "p3"], ["ct", "a"])];
    expect(nextBusPort(more, "bus")).toBe("p2");
  });

  it("resolves the bus zone to a concrete port and leaves other ends alone", () => {
    expect(resolveBusPort(p, ref("bus", "bus"))).toEqual({ node: "bus", port: "p1" });
    expect(resolveBusPort(p, ref("bus", "p5"))).toEqual({ node: "bus", port: "p5" });
    expect(resolveBusPort(p, ref("bus", "p0"))).toEqual({ node: "bus", port: "p1" });
    expect(resolveBusPort(p, ref("bus", "p0"), "e1")).toEqual({ node: "bus", port: "p0" });
    expect(resolveBusPort(p, ref("g", "t"))).toEqual({ node: "g", port: "t" });
  });
});
