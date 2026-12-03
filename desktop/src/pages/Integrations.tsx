import { SYSTEMS } from "../modules";
import { Answers, isOpen } from "./MyFab";
import { useLoad } from "./useLoad";
import { Tip } from "../Tip";

const str = (value: unknown) => (value === undefined || value === null ? "" : String(value));
const ZONE_WORDS: Record<string, string> = {
  inside: "Ready for an agent, with your approval",
  oscillating: "Still changing. Stays with a person for now",
  above: "Learning. A person checks every step",
  below: "Routine. Can run on its own",
};

/** System decisions in one place: connections, how each task is handled, and what is still open. */
export function IntegrationsView({ answers }: { answers: Answers | null }) {
  const open = (answers?.answer ?? []).filter((a) => isOpen(str(a.status)));
  const taskOpen = (answers?.task ?? []).flatMap((t) =>
    ["frequency", "reversible", "incidents"].filter((k) => ["decide later", "learn from logs"].includes(str(t[k]))).map((k) => `${str(t.name)}: ${k}, ${str(t[k])}`),
  );
  return (
    <>
      <div className="hd">
        <span className="eyebrow">Integrations</span>
        <h1>Connections and system decisions</h1>
        <p className="sub">What FAB Intel connects to, how each task is handled, and what is still to decide.</p>
      </div>

      <div className="card">
        <h2>Your systems<Tip text="Planned means the connection is in your agreement but not built yet. Until then you enter or import these records by hand. Nothing is sent to these systems." /></h2>
        <table className="tbl">
          <thead><tr><th>System</th><th>What it does for you</th><th>When</th><th>Status</th></tr></thead>
          <tbody>{SYSTEMS.map((s) => <tr key={s.name}><td>{s.name}</td><td>{s.use}</td><td>{s.phase}</td><td><span className="pill mute">Planned</span></td></tr>)}</tbody>
        </table>
      </div>

      {answers && (
        <>
          <div className="card">
            <h2>How each task is handled</h2>
            <table className="tbl">
              <thead><tr><th>Task</th><th>Handled</th></tr></thead>
              <tbody>
                {(answers.capability ?? []).map((c) => (
                  <tr key={str(c.id)}><td>{str(c.name)}</td><td>{ZONE_WORDS[str(c.zone)] ?? "Not set"}</td></tr>
                ))}
                {(answers.role ?? []).map((r) => (
                  <tr key={str(r.name)}><td>Staff role</td><td>{ZONE_WORDS[str(r.zone)] ?? "Not set"}</td></tr>
                ))}
              </tbody>
            </table>
          </div>

          <div className="card">
            <h2>Still to decide</h2>
            <ul>
              {taskOpen.map((line) => <li key={line}>{line}</li>)}
              {open.map((a, i) => <li key={i}>{str(a.question)}: {str(a.status)}{str(a.note) ? `. ${str(a.note)}` : str(a.text) ? `. ${str(a.text)}` : ""}</li>)}
            </ul>
          </div>
        </>
      )}
    </>
  );
}

export default function Integrations() {
  const { data } = useLoad<Answers>("my_answers");
  return <IntegrationsView answers={data} />;
}
