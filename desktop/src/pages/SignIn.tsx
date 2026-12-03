import { useState } from "react";
import { call, Status } from "../ipc";

/** Testing mode: pick a role and go in. No password while the build is being tested. */
export default function SignIn({ status, done }: { status: Status; done: () => void }) {
  const [error, setError] = useState("");
  const enter = (role: "owner" | "staff") => {
    setError("");
    call("enter_as", { role }).then(done).catch((e: Error) => setError(e.message));
  };
  return (
    <div className="signin">
      <div className="card form">
        <div className="hd">
          <span className="eyebrow">FAB Intel</span>
          <h1>Who is using FAB Intel?</h1>
          <p className="sub">Testing mode. Pick a role to see what that person sees. Your data stays on this computer.</p>
        </div>
        <button className="btn" onClick={() => enter("owner")}>Enter as Owner</button>
        <button className="btn ghost" onClick={() => enter("staff")}>Enter as Staff</button>
        {error && <p className="err" role="alert">{error}</p>}
        <p className="muted">FAB Intel v{status.version}</p>
      </div>
    </div>
  );
}
