import { describe, expect, it } from "vitest";
import { exchangesVisibility, IDLE_HIDE_MS, remainingIdleMs, type ExchangesVisibilityInput } from "./visibility";

function base(overrides: Partial<ExchangesVisibilityInput> = {}): ExchangesVisibilityInput {
  return {
    hasExchanges: true,
    blocked: false,
    activityShown: false,
    narrow: false,
    active: false,
    lastActivityAtMs: 10_000,
    nowMs: 10_000,
    recalled: false,
    ...overrides,
  };
}

describe("recent exchanges visibility rules", () => {
  it("shows nothing when there are no exchanges", () => {
    expect(exchangesVisibility(base({ hasExchanges: false, recalled: true }))).toEqual({
      present: false,
      list: false,
      opaque: false,
      replacesActivity: false,
    });
  });

  it("yields completely to a confirmation card or a notice, even when recalled", () => {
    expect(exchangesVisibility(base({ blocked: true, recalled: true }))).toEqual({
      present: false,
      list: false,
      opaque: false,
      replacesActivity: false,
    });
  });

  it("yields automatically to Activity and replaces Activity on hover or focus", () => {
    expect(exchangesVisibility(base({ activityShown: true, recalled: false }))).toEqual({
      present: true,
      list: false,
      opaque: false,
      replacesActivity: false,
    });
    expect(exchangesVisibility(base({ activityShown: true, recalled: true }))).toEqual({
      present: true,
      list: true,
      opaque: true,
      replacesActivity: true,
    });
  });

  it("hides automatically on narrow screens (< 1,168 px) and recalls on an opaque ground", () => {
    expect(exchangesVisibility(base({ narrow: true, recalled: false }))).toEqual({
      present: true,
      list: false,
      opaque: true,
      replacesActivity: false,
    });
    expect(exchangesVisibility(base({ narrow: true, recalled: true }))).toEqual({
      present: true,
      list: true,
      opaque: true,
      replacesActivity: false,
    });
  });

  it("fades after 1 minute without a turn or voice, stays while active, and returns on recall", () => {
    expect(remainingIdleMs(10_000, 10_000 + IDLE_HIDE_MS - 1)).toBe(1);
    expect(remainingIdleMs(10_000, 10_000 + IDLE_HIDE_MS)).toBe(0);

    expect(exchangesVisibility(base({ nowMs: 10_000 + IDLE_HIDE_MS - 1 })).list).toBe(true);
    expect(exchangesVisibility(base({ nowMs: 10_000 + IDLE_HIDE_MS })).list).toBe(false);
    // While a turn runs or Jarvis speaks, the minute does not expire.
    expect(exchangesVisibility(base({ active: true, nowMs: 10_000 + IDLE_HIDE_MS * 3 })).list).toBe(true);
    // Recall brings the faded list back.
    expect(exchangesVisibility(base({ nowMs: 10_000 + IDLE_HIDE_MS * 2, recalled: true })).list).toBe(true);
  });
});
