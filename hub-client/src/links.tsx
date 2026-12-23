// Opening a link in her browser, and Google Calendar's own "add event" link. No Google sign-in
// and no Google app: the link opens Google Calendar with the event filled in and she clicks Save.
import { openUrl } from "@tauri-apps/plugin-opener";

export async function openLink(url: string) {
  try {
    await openUrl(url);
  } catch {
    window.open(url, "_blank", "noopener");
  }
}

/** An all-day event on YYYY-MM-DD. Google wants the next day as the end. */
export function calendarUrl(title: string, date: string, details = "") {
  const start = date.replaceAll("-", "");
  const next = new Date(`${date}T12:00:00Z`);
  next.setUTCDate(next.getUTCDate() + 1);
  const end = next.toISOString().slice(0, 10).replaceAll("-", "");
  const query = new URLSearchParams({ action: "TEMPLATE", text: title, dates: `${start}/${end}`, details });
  return `https://calendar.google.com/calendar/render?${query.toString()}`;
}

export function AddToCalendar({ title, date, details }: { title: string; date: string; details?: string }) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(date)) return null;
  return (
    <button type="button" className="text-sm text-navy underline" onClick={() => void openLink(calendarUrl(title, date, details ?? ""))}>
      Add to Google Calendar
    </button>
  );
}
