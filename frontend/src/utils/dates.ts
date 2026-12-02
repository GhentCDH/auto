/** Dates as DD/MM/YYYY and times as 24h HH:mm, whatever the browser's locale. */

function parse(value: string | Date): Date | null {
  const date = value instanceof Date ? value : new Date(value);
  return Number.isNaN(date.getTime()) ? null : date;
}

const pad = (n: number) => String(n).padStart(2, '0');

/** `02/12/2026`; the input itself when it is not a date. */
export function formatDate(value: string | Date): string {
  const date = parse(value);
  if (!date) return String(value);
  return `${pad(date.getDate())}/${pad(date.getMonth() + 1)}/${date.getFullYear()}`;
}

/** `02/12/2026 14:05`, or with `seconds` `02/12/2026 14:05:09`. */
export function formatDateTime(value: string | Date, seconds = false): string {
  const date = parse(value);
  if (!date) return String(value);
  const time = `${pad(date.getHours())}:${pad(date.getMinutes())}`;
  return `${formatDate(date)} ${seconds ? `${time}:${pad(date.getSeconds())}` : time}`;
}
