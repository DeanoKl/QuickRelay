import { useEffect, useRef } from "react";

/**
 * Buttons & Keys, ported from `src/views/ControlsView.tsx`: the same three panels,
 * the same "Game Profile & Chat Keys (Ranked)" heading, the same three-column field
 * grid, and the same binding row grid (`180px 100px 100px 120px auto auto auto`).
 */
export type Binding = {
  action: string;
  device: "XInput" | "WinMM" | "Keyboard";
  pressMode: "Single" | "Double" | "Triple" | "Hold";
  inputCode: string;
  listening?: boolean;
  repeats?: boolean;
};

const ALL_ACTIONS = [
  "DirectionUp",
  "DirectionDown",
  "DirectionLeft",
  "DirectionRight",
  "SecondaryMenu",
  "ToggleApp",
  "EnableApp",
  "DisableApp",
  "CycleChatChannel",
  "CyclePreset",
  "NextPreset",
  "PreviousPreset",
  "SessionCounterUnlock",
  "SessionCounterCommit",
] as const;

type Props = {
  presetName: string;
  bindings: Binding[];
  controllers: string[];
};

export function ControlsView({ presetName, bindings, controllers }: Props) {
  return (
    <div>
      <section className="panel">
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: "10px" }}>
          <strong>Connected Controllers</strong>
          <button className="btn">Refresh</button>
        </div>
        {controllers.length === 0 ? (
          <div style={{ color: "var(--text-secondary)" }}>
            No XInput or WinMM controllers detected. Keyboard bindings remain active.
          </div>
        ) : (
          <div style={{ display: "flex", gap: "8px", flexWrap: "wrap" }}>
            {controllers.map((c) => (
              <span key={c} className="badge badge-ok">
                {c}
              </span>
            ))}
          </div>
        )}
      </section>

      <section className="panel">
        <strong style={{ display: "block", marginBottom: "10px" }}>
          Game Profile &amp; Chat Keys ({presetName})
        </strong>
        <div style={{ display: "grid", gridTemplateColumns: "repeat(3, 1fr)", gap: "10px", marginBottom: "10px" }}>
          <label style={{ display: "grid", gap: "4px" }}>
            Target .exe (comma-separated)
            <input className="input" value="RocketLeague.exe" readOnly />
          </label>
          <label style={{ display: "grid", gap: "4px" }}>
            Chat-Open Delay (ms)
            <input className="input" type="number" value={40} readOnly />
          </label>
        </div>
        <div style={{ display: "grid", gridTemplateColumns: "repeat(3, 1fr)", gap: "10px" }}>
          {[
            { ch: "Public", key: "T" },
            { ch: "Team", key: "Y" },
            { ch: "Party", key: "U" },
          ].map(({ ch, key }) => (
            <div key={ch} style={{ display: "grid", gap: "6px" }}>
              <label style={{ display: "flex", justifyContent: "space-between" }}>
                <span>{ch} Chat Key</span>
                <input type="checkbox" defaultChecked readOnly title="Include in channel cycle" />
              </label>
              <input className="input" value={key} readOnly />
            </div>
          ))}
        </div>
      </section>

      <section className="panel">
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: "10px" }}>
          <strong>App &amp; Chat Bindings</strong>
          <button className="btn btn-primary">Add Binding</button>
        </div>

        <div style={{ display: "grid", gap: "8px" }}>
          {bindings.map((b) => (
            <div
              key={b.action}
              data-reveal={b.action === "SecondaryMenu" ? "secondary-menu" : undefined}
              data-focus={b.listening ? "target" : undefined}
              style={{
                display: "grid",
                gridTemplateColumns: "180px 100px 100px 120px auto auto auto",
                gap: "8px",
                alignItems: "center",
              }}
            >
              <select className="select" defaultValue={b.action}>
                {ALL_ACTIONS.map((act) => (
                  <option key={act} value={act}>
                    {act}
                  </option>
                ))}
              </select>
              <select className="select" defaultValue={b.device}>
                <option value="XInput">XInput</option>
                <option value="WinMM">WinMM</option>
                <option value="Keyboard">Keyboard</option>
              </select>
              <select className="select" defaultValue={b.pressMode}>
                <option value="Single">Single</option>
                <option value="Double">Double</option>
                <option value="Triple">Triple</option>
                <option value="Hold">Hold</option>
              </select>
              <InputCode code={b.inputCode} listening={Boolean(b.listening)} />
              <button className="btn">{b.listening ? "Cancel" : "Listen"}</button>
              <button className="btn">Clear</button>
              <button className="btn btn-danger">Remove</button>
              {b.repeats && (
                <span
                  className="badge badge-ok"
                  title="This is the only trigger for this direction on this device. One press opens the category, the next press picks a message."
                  style={{ whiteSpace: "nowrap" }}
                >
                  REPEATS OK
                </span>
              )}
            </div>
          ))}
        </div>

        <label style={{ display: "grid", gap: "4px", marginTop: "14px", maxWidth: "520px" }}>
          Keyboard triggers work when
          <select className="select" defaultValue="GameOnly">
            <option value="GameOnly">Only while the target game is focused (recommended)</option>
            <option value="GameOrQuickRelay">Game focused, or this window is focused</option>
            <option value="Global">Always, even in other apps</option>
          </select>
          <span style={{ fontSize: "11px", color: "var(--text-secondary)" }}>
            Prevents keys like T or W from sending chat while you type in another app.
          </span>
        </label>
      </section>
    </div>
  );
}

/**
 * The input-code field. The app renders `"Press input..."` while it is listening,
 * so the story can type the captured button into the same field the app would.
 */
function InputCode({ code, listening }: { code: string; listening: boolean }) {
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (ref.current) ref.current.value = listening ? "Press input..." : code;
  }, [code, listening]);
  return <input className="input" defaultValue={listening ? "Press input..." : code} readOnly ref={ref} />;
}
