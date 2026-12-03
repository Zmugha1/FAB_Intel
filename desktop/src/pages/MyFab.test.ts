import { describe, expect, it } from "vitest";
import { isOpen, voiceLines } from "./MyFab";

describe("My FAB Intel", () => {
  it("reads her preferred and avoided words and keeps only her own answers", () => {
    const voice = voiceLines({
      path: "x",
      answer: [
        { question: "L1.1:preferred", status: "hers, boxed", text: "SYNTHETIC term; what it means" },
        { question: "L1.1:avoid", status: "hers, boxed", text: "SYNTHETIC bad; SYNTHETIC good" },
        { question: "L2.1", status: "hers", text: "SYNTHETIC steps", source: "N23" },
        { question: "L3.5", status: "decide later", text: "" },
      ],
    });
    expect(voice.preferred).toEqual([["SYNTHETIC term", "what it means"]]);
    expect(voice.avoid).toEqual([["SYNTHETIC bad", "SYNTHETIC good"]]);
    expect(voice.quotes.map((q) => q.id)).toEqual(["L2.1"]);
  });

  it("treats decide later, learn from logs, open and conflicts as still to decide", () => {
    expect(["decide later", "learn from logs", "open", "conflict"].every(isOpen)).toBe(true);
    expect(isOpen("hers")).toBe(false);
  });
});
