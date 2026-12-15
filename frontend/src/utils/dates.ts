/** Dates as DD/MM/YYYY and times as 24h HH:mm, whatever the browser's locale. */

/** SQLite's `datetime('now')` format: UTC, but without a zone marker. */
const SQLITE_UTC = /^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}(\.\d+)?$/;

/** Parses a date; SQLite timestamps are read as UTC, not as local time. */
export function parseDate(value: string | Date): Date | null {
  const date =
    value instanceof Date
      ? value
      : new Date(
          SQLITE_UTC.test(value) ? `${value.replace(' ', 'T')}Z` : value
        );
  return Number.isNaN(date.getTime()) ? null : date;
}

const pad = (n: number) => String(n).padStart(2, '0');

/** `02/12/2026`; the input itself when it is not a date. */
export function formatDate(value: string | Date): string {
  const date = parseDate(value);
  if (!date) return String(value);
  return `${pad(date.getDate())}/${pad(date.getMonth() + 1)}/${date.getFullYear()}`;
}

/** `02/12/2026 14:05`, or with `seconds` `02/12/2026 14:05:09`. */
export function formatDateTime(value: string | Date, seconds = false): string {
  const date = parseDate(value);
  if (!date) return String(value);
  const time = `${pad(date.getHours())}:${pad(date.getMinutes())}`;
  return `${formatDate(date)} ${seconds ? `${time}:${pad(date.getSeconds())}` : time}`;
}
