import { useState } from "react";
import { call } from "../ipc";
import { useLoad } from "./useLoad";

type Row = Record<string, unknown>;
export type Answers = {
  path: string;
  meta?: Row;
  task?: Row[];
  capability?: Row[];
  scope?: Row[];
  answer?: Row[];
  onboarding?: Row;
  role?: Row[];
};

const str = (value: unknown) => (value === undefined || value === null ? "" : String(value));
const OPEN = ["decide later", "learn from logs", "open", "conflict"];
export const isOpen = (status: string) => OPEN.some((word) => status.startsWith(word)) || status.includes("depends");

/** Her own words for the voice work: preferred terms, words to avoid, and every answer marked hers. */
export function voiceLines(answers: Answers) {
  const all = answers.answer ?? [];
  const box = (id: string) => str(all.find((a) => a.question === id)?.text).split("\n").filter(Boolean).map((line) => line.split(";").map((part) => part.trim()));
  return {
    preferred: box("L1.1:preferred"),
    avoid: box("L1.1:avoid"),
    quotes: all.filter((a) => str(a.status).startsWith("hers") && str(a.text) && !str(a.question).includes(":")).map((a) => ({ id: str(a.question), text: str(a.text), source: str(a.source) })),
  };
}

export function MyFabView({ answers }: { answers: Answers }) {
  const voice = voiceLines(answers);
  const byQuestion = new Map<string, Row[]>();
  for (const a of answers.answer ?? []) {
    const id = str(a.question).split(":")[0];
    byQuestion.set(id, [...(byQuestion.get(id) ?? []), a]);
  }
  return (
    <>
      <div className="hd">
        <span className="eyebrow">My FAB Intel</span>
        <h1>Your answers, in your words</h1>
        <p className="sub">Everything you told us about how you run the business. FAB Intel works from these. Your words here also shape the voice of every draft.</p>
      </div>

      <div className="card">
        <h2>Your voice</h2>
        <table className="tbl">
          <thead><tr><th>Say</th><th>Means</th></tr></thead>
          <tbody>{voice.preferred.map(([term, meaning]) => <tr key={term}><td><b>{term}</b></td><td>{meaning}</td></tr>)}</tbody>
        </table>
        <table className="tbl">
          <thead><tr><th>Never say</th><th>Say instead</th></tr></thead>
          <tbody>{voice.avoid.map(([term, instead]) => <tr key={term}><td>{term}</td><td>{instead}</td></tr>)}</tbody>
        </table>
      </div>

      <div className="card">
        <h2>Your work</h2>
        <table className="tbl">
          <thead><tr><th>Task</th><th>How often</th><th>Cost if it goes wrong</th><th>Can it be undone</th></tr></thead>
          <tbody>
            {(answers.task ?? []).map((t) => (
              <tr key={str(t.id)}><td>{str(t.name)}</td><td>{str(t.frequency)}</td><td>{str(t.importance)}</td><td>{str(t.reversible)}</td></tr>
            ))}
          </tbody>
        </table>
      </div>

      {(answers.capability ?? []).map((c) => (
        <div className="card" key={str(c.id)}>
          <h2>{str(c.name)}</h2>
          <p><b>Your rule.</b> {str(c.rule)}</p>
          {Array.isArray(c.exceptions) && c.exceptions.length > 0 && (
            <><p><b>When it is different.</b></p><ul>{(c.exceptions as unknown[]).map((e) => <li key={str(e)}>{str(e)}</li>)}</ul></>
          )}
          {str(c.z1_3) && <p><b>Examples.</b> {str(c.z1_3)}</p>}
        </div>
      ))}

      <div className="card">
        <h2>The business</h2>
        {(answers.scope ?? []).map((s) => <p key={str(s.question)}>{str(s.text)}</p>)}
      </div>

      <div className="card">
        <h2>Everything you said, question by question</h2>
        {[...byQuestion.entries()].map(([id, rows]) => (
          <div key={id} className="qa">
            {rows.filter((r) => str(r.text) && !isOpen(str(r.status))).map((r, i) => (
              <p key={i}>{str(r.text).split("\n").map((line, j) => <span key={j}>{line}<br /></span>)}</p>
            ))}
          </div>
        ))}
        <p className="muted">From {answers.path}</p>
      </div>
    </>
  );
}

export default function MyFab() {
  const { data, error, reload } = useLoad<Answers>("my_answers");
  const [path, setPath] = useState("");
  if (error)
    return (
      <div className="card form">
        <h2>My FAB Intel</h2>
        <p className="err">{error}</p>
        <div className="f"><label htmlFor="ap">Answers file</label><input id="ap" className="in" value={path} onChange={(e) => setPath(e.target.value)} placeholder="C:\Users\...\fab_intel_answers.toml" /></div>
        <button className="btn" onClick={() => call("answers_path_set", { path }).then(reload)}>Use this file</button>
      </div>
    );
  if (!data) return <p className="muted">Opening your answers</p>;
  return <MyFabView answers={data} />;
}
