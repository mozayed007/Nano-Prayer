import { getMoonIllumination, getMoonPosition, getPosition, getTimes, type Position } from "suncalc";
import type { Coordinates } from "./types";

const phases = [
  "New moon", "Waxing crescent", "First quarter", "Waxing gibbous",
  "Full moon", "Waning gibbous", "Last quarter", "Waning crescent",
];

// Top, sky, horizon, distant ridge, distant buildings, foreground, windows.
type Palette = [string, string, string, string, string, string, string];
const night: Palette = ["#0b1535", "#24356a", "#756d9e", "#373967", "#252c51", "#101832", "#ffd48a"];
const predawn: Palette = ["#152249", "#52548a", "#ea9fa4", "#685888", "#393965", "#1c2241", "#ffda9e"];
const dawn: Palette = ["#33396a", "#9d78a5", "#ffcf97", "#ad7892", "#694e79", "#302c50", "#ffdc96"];
const morning: Palette = ["#154568", "#54a1be", "#ffe1ab", "#809db0", "#486f89", "#1e425f", "#c4d7d5"];
const noon: Palette = ["#0c416f", "#308bd2", "#bce8ff", "#6ba6cb", "#3d729e", "#163e61", "#98bfd6"];
const afternoon: Palette = ["#224065", "#6195be", "#ffd190", "#a68789", "#645c76", "#32364e", "#f3ce94"];
const sunset: Palette = ["#402c60", "#b45779", "#ffaf55", "#a65873", "#59345d", "#29203e", "#ffce7a"];
const dusk: Palette = ["#1b1c48", "#594288", "#ff826b", "#754477", "#422d60", "#1c1a3b", "#ffcd85"];

function ramp(value: number, start: number, end: number) {
  return Math.max(0, Math.min(1, (value - start) / (end - start)));
}

function blend(a: Palette, b: Palette, amount: number): Palette {
  if (amount === 0) return a;
  if (amount === 1) return b;
  return a.map((color, i) => "color-mix(in srgb, " + color + ", " + b[i] + " " + amount * 100 + "%)") as Palette;
}

function palette(altitude: number, hoursFromNoon: number) {
  const rising = hoursFromNoon < 0;
  const twilight = rising ? predawn : dusk;
  const horizon = rising ? dawn : sunset;
  if (altitude < -6) return blend(night, twilight, ramp(altitude, -18, -6));
  if (altitude < 1) return blend(twilight, horizon, ramp(altitude, -6, 1));
  const daylight = blend(rising ? morning : afternoon, noon, ramp(Math.abs(hoursFromNoon), 4, 1));
  return blend(horizon, daylight, ramp(altitude, 1, 17));
}

// Project the local east/up components onto the opening between the domes.
// This stays continuous through north and at the zenith in either hemisphere.
function project({ altitude, azimuth }: Position, horizon: number) {
  const radians = Math.PI / 180;
  const east = Math.cos(altitude * radians) * Math.sin(azimuth * radians);
  return {
    x: 201 - 96 * east,
    y: 151 - 119 * Math.sin(altitude * radians),
    visible: altitude >= horizon,
  };
}

export function skyAt(now: Date, { latitude, longitude }: Coordinates) {
  const sun = getPosition(now, latitude, longitude);
  const moon = getMoonPosition(now, latitude, longitude);
  const light = getMoonIllumination(now);
  const { solarNoon } = getTimes(now, latitude, longitude);
  const hoursFromNoon = (now.getTime() - solarNoon.getTime()) / 3_600_000;
  const [top, base, glow, ridge, far, near, lights] = palette(sun.altitude, hoursFromNoon);
  const stars = ramp(sun.altitude, -3, -14);
  return {
    top, base, glow, ridge, far, near, lights, stars,
    birds: ramp(sun.altitude, 1, 10),
    // Allow for the upper limb and rounding the sunrise/set shortcuts to a minute.
    sun: project(sun, -0.5),
    moon: {
      ...project(moon, -0.27),
      phase: phases[Math.round(light.phase * 8) % 8],
      fraction: light.fraction,
      // SunCalc's bright-limb angle is counterclockwise from the zenith.
      // The SVG starts on the right and rotates clockwise.
      rotation: moon.parallacticAngle - light.angle - 90,
      opacity: 1 - 0.6 * ramp(sun.altitude, -4, 12),
    },
  };
}

const minuteMs = 60_000;
const events = ["dawn", "sunrise", "solarNoon", "sunset", "dusk", "night"] as const;

// Use elapsed minutes on the city's civil date. DST can skip or repeat wall
// times, including midnight, so neither endpoint assumes a 24-hour day.
export function skyDay(now: Date, timeZone: string | undefined, coordinates: Coordinates) {
  const calendar = new Intl.DateTimeFormat("en", { timeZone, dateStyle: "short" });
  const date = calendar.format(now);
  const current = Math.floor(now.getTime() / minuteMs);

  function boundary(direction: -1 | 1) {
    let inside = current;
    let outside = current + direction * 30 * 60;
    while (Math.abs(inside - outside) > 1) {
      const middle = Math.floor((inside + outside) / 2);
      if (calendar.format(middle * minuteMs) === date) inside = middle;
      else outside = middle;
    }
    return inside;
  }

  const first = boundary(-1);
  const last = boundary(1);
  const { latitude, longitude } = coordinates;
  const midpoint = (first + last) / 2;
  const times = getTimes(new Date(midpoint * minuteMs), latitude, longitude);
  const shortcuts = events.flatMap((name) => {
    const event = times[name];
    if (!event) return [];
    const minute = Math.round(event.getTime() / minuteMs);
    return minute >= first && minute <= last ? [{ name, minute }] : [];
  }).sort((a, b) => a.minute - b.minute);

  // Sample once on opening. Scrubbing only needs to redraw the selected instant.
  const track = Array.from({ length: 49 }, (_, index) => {
    const instant = (first + (last - first) * index / 48) * minuteMs;
    const { altitude } = getPosition(new Date(instant), latitude, longitude);
    const hours = (instant - times.solarNoon.getTime()) / 3_600_000;
    const [, base, glow] = palette(altitude, hours);
    return altitude > -8 && altitude < 8 ? glow : base;
  }).join(", ");
  return { first, last, current, shortcuts, track };
}
