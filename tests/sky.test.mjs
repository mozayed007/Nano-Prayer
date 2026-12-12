import { expect, test } from "bun:test";
import { skyAt, skyDay } from "../src/lib/sky.ts";

const cairo = { latitude: 30.0444, longitude: 31.2357 };
const at = (time) => skyAt(new Date("2026-12-23T" + time + ":00+02:00"), cairo);

test("Cairo progresses from dawn to solar noon to dusk and night", () => {
  const dawn = at("06:15");
  const morning = at("08:30");
  const noon = at("11:56");
  const afternoon = at("15:00");
  const dusk = at("17:25");
  const night = at("21:00");
  expect([dawn, morning, noon, afternoon, dusk, night].map(s => s.sun.visible))
    .toEqual([false, true, true, true, false, false]);
  expect(morning.sun.x).toBeLessThan(noon.sun.x);
  expect(afternoon.sun.x).toBeGreaterThan(noon.sun.x);
  expect(noon.sun.y).toBeLessThan(Math.min(morning.sun.y, afternoon.sun.y));
  expect(dawn.glow).not.toEqual(dusk.glow);
  expect(night.stars).toBe(1);
  expect(noon.stars).toBe(0);
});

test("the moon can be absent at night or above the horizon by day", () => {
  const night = skyAt(new Date("2026-12-12T03:00:00+02:00"), cairo);
  const noon = skyAt(new Date("2026-12-12T12:00:00+02:00"), cairo);
  expect(night.moon.visible).toBeFalse();
  expect(noon.moon.visible).toBeTrue();
  expect(noon.moon.phase).toBe("Waxing crescent");
  expect(noon.moon.fraction).toBeLessThan(0.2);
  expect(at("21:00").moon.fraction).toBeGreaterThan(0.95);
  expect(at("21:00").moon.y).toBeLessThan(at("18:00").moon.y);
});

test("city coordinates determine the sky at the same instant", () => {
  const now = new Date("2026-12-12T10:00:00Z");
  expect(skyAt(now, cairo).sun.visible).toBeTrue();
  expect(skyAt(now, { latitude: 34.05, longitude: -118.24 }).sun.visible).toBeFalse();
});

test("polar summers and winters need no sunrise or sunset event", () => {
  const tromso = { latitude: 69.65, longitude: 18.96 };
  const summer = skyAt(new Date("2026-06-21T00:00Z"), tromso);
  const winter = skyAt(new Date("2026-12-21T12:00Z"), tromso);
  expect(summer.sun.visible).toBeTrue();
  expect(winter.sun.visible).toBeFalse();
  for (const scene of [summer, winter]) {
    expect(scene.top).not.toContain("NaN");
    expect(Number.isFinite(scene.moon.rotation)).toBeTrue();
  }
});

test("the preview covers Cairo's date even when UTC is still yesterday", () => {
  const day = skyDay(new Date("2026-12-22T22:03Z"), "Africa/Cairo", cairo);
  expect(day.current - day.first).toBe(3);
  expect(new Date(day.first * 60_000).toISOString()).toBe("2026-12-22T22:00:00.000Z");
  expect(day.last - day.first + 1).toBe(1440);
  expect(day.shortcuts.map(({ name }) => name)).toEqual([
    "dawn", "sunrise", "solarNoon", "sunset", "dusk", "night",
  ]);
  const noon = day.shortcuts.find(event => event.name === "solarNoon");
  const { sun } = skyAt(new Date(noon.minute * 60_000), cairo);
  expect(Math.abs(sun.x - 201)).toBeLessThan(1);
  for (const { name, minute } of day.shortcuts) {
    const scene = skyAt(new Date(minute * 60_000), cairo);
    expect(scene.sun.visible).toBe(["sunrise", "solarNoon", "sunset"].includes(name));
  }
});

test("preview follows both New York clock changes without inventing or losing minutes", () => {
  const city = { latitude: 40.71, longitude: -74.01 };
  const spring = skyDay(new Date("2026-03-08T12:00Z"), "America/New_York", city);
  const autumn = skyDay(new Date("2026-11-01T12:00Z"), "America/New_York", city);
  expect(spring.last - spring.first + 1).toBe(23 * 60);
  expect(autumn.last - autumn.first + 1).toBe(25 * 60);
  expect(new Date(autumn.last * 60_000).toISOString()).toBe("2026-11-02T04:59:00.000Z");
});

test("preview omits nonexistent solar events in the midnight sun", () => {
  const day = skyDay(new Date("2026-06-21T12:00Z"), "Europe/Oslo", { latitude: 69.65, longitude: 18.96 });
  expect(day.shortcuts.map(event => event.name)).toEqual(["solarNoon"]);
});
