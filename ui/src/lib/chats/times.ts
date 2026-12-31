const minute = 60_000;
const daysShownByName = 7;

const clockTime = new Intl.DateTimeFormat("en-IE", { hour: "2-digit", minute: "2-digit", hourCycle: "h23" });
const weekday = new Intl.DateTimeFormat("en-IE", { weekday: "short" });
const dayAndMonth = new Intl.DateTimeFormat("en-IE", { day: "numeric", month: "short" });
const fullDate = new Intl.DateTimeFormat("en-IE", { day: "numeric", month: "short", year: "numeric" });

function startOfDay(time: number, daysEarlier = 0): number {
  const date = new Date(time);
  return new Date(date.getFullYear(), date.getMonth(), date.getDate() - daysEarlier).getTime();
}

export function isToday(time: number, now: number): boolean {
  return time >= startOfDay(now);
}

export function formatClockTime(time: number): string {
  return clockTime.format(time);
}

/** The time for today, the weekday for the week before, and the date for anything older. */
export function formatWhen(time: number, now: number): string {
  if (isToday(time, now)) return formatClockTime(time);
  if (time >= startOfDay(now, daysShownByName - 1)) return weekday.format(time);
  const isThisYear = new Date(time).getFullYear() === new Date(now).getFullYear();
  return (isThisYear ? dayAndMonth : fullDate).format(time);
}

/** A time to come: the time for today, with the weekday for the six days after, and the date for anything later. */
export function formatComing(time: number, now: number): string {
  if (time < startOfDay(now, -1)) return formatClockTime(time);
  if (time < startOfDay(now, -daysShownByName)) return `${weekday.format(time)} ${formatClockTime(time)}`;
  return dayAndMonth.format(time);
}

/** Such as `0:42`, `12:05` or `1:03:20`. */
export function formatDuration(milliseconds: number): string {
  const seconds = Math.max(0, Math.floor(milliseconds / 1000));
  const parts = [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, seconds % 60];
  if (parts[0] === 0) parts.shift();
  return parts.map((part, index) => (index === 0 ? String(part) : String(part).padStart(2, "0"))).join(":");
}

export function minutesBetween(start: number, end: number): number {
  return Math.floor((end - start) / minute);
}
