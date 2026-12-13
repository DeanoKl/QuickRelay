import { useEffect, useState } from "react";
import { api } from "../api";
import type { ApplicationSettings, ControllerInfo } from "../types";

interface Props {
  settings: ApplicationSettings;
  onUpdate: (next: ApplicationSettings) => Promise<void>;
  onFinish: () => void;
}

const STEPS = [
  "Welcome",
  "Controller Detection",
  "Chat Keys",
  "Controller Triggers",
  "Keyboard Alternatives",
  "First Preset",
  "Test Input & Send",
  "Complete",
];

export function WizardView({ settings, onUpdate, onFinish }: Props) {
  const [step, setStep] = useState(0);
  const [controllers, setControllers] = useState<ControllerInfo[]>([]);
  const [testResult, setTestResult] = useState<string | null>(null);

  useEffect(() => {
    if (step === 1) {
      api.listControllers().then(setControllers).catch(() => {});
    }
  }, [step]);

  const profile = settings.game_profiles[0];
  const preset = settings.presets[0];

  const finishWizard = async () => {
    await onUpdate({ ...settings, wizard_completed: true });
    onFinish();
  };

  return (
    <div className="panel" style={{ maxWidth: "700px", margin: "0 auto" }}>
      <div style={{ display: "flex", justifyContent: "space-between", marginBottom: "14px" }}>
        <strong>
          Setup Wizard — Step {step + 1} of {STEPS.length}: {STEPS[step]}
        </strong>
        <span className="badge badge-muted">{Math.round(((step + 1) / STEPS.length) * 100)}%</span>
      </div>

      <div style={{ minHeight: "180px", marginBottom: "16px" }}>
        {step === 0 && (
          <p style={{ color: "var(--text-secondary)" }}>
            QuickRelay runs in your Windows system tray and sends custom messages through standard OS
            keyboard input only when your configured game is in the foreground. It never reads game
            memory or modifies game files.
          </p>
        )}
        {step === 1 && (
          <div>
            <p>Detected controllers (XInput & WinMM):</p>
            {controllers.length === 0 ? (
              <p style={{ color: "var(--text-secondary)" }}>
                No controllers detected right now. You can plug one in anytime or use keyboard triggers.
              </p>
            ) : (
              controllers.map((c) => (
                <div key={c.id} className="badge badge-ok" style={{ marginRight: "8px" }}>
                  {c.name} ({c.backend})
                </div>
              ))
            )}
          </div>
        )}
        {step === 2 && profile && (
          <div style={{ display: "grid", gridTemplateColumns: "repeat(3, 1fr)", gap: "10px" }}>
            <label style={{ display: "grid", gap: "4px" }}>
              Public Chat Key
              <input
                className="input"
                value={profile.public_chat_key}
                onChange={(e) => {
                  const next = [{ ...profile, public_chat_key: e.target.value }, ...settings.game_profiles.slice(1)];
                  void onUpdate({ ...settings, game_profiles: next });
                }}
              />
            </label>
            <label style={{ display: "grid", gap: "4px" }}>
              Team Chat Key
              <input
                className="input"
                value={profile.team_chat_key}
                onChange={(e) => {
                  const next = [{ ...profile, team_chat_key: e.target.value }, ...settings.game_profiles.slice(1)];
                  void onUpdate({ ...settings, game_profiles: next });
                }}
              />
            </label>
            <label style={{ display: "grid", gap: "4px" }}>
              Party Chat Key
              <input
                className="input"
                value={profile.party_chat_key}
                onChange={(e) => {
                  const next = [{ ...profile, party_chat_key: e.target.value }, ...settings.game_profiles.slice(1)];
                  void onUpdate({ ...settings, game_profiles: next });
                }}
              />
            </label>
          </div>
        )}
        {step === 3 && (
          <p style={{ color: "var(--text-secondary)" }}>
            Default controller triggers are mapped to <code>DPadUp</code>, <code>DPadDown</code>,{" "}
            <code>DPadLeft</code>, <code>DPadRight</code>, and <code>LeftShoulder</code> for the
            Secondary Menu. You can customize any binding in Controls / Keybinds.
          </p>
        )}
        {step === 4 && (
          <p style={{ color: "var(--text-secondary)" }}>
            Keyboard shortcuts <code>F9</code> (Toggle QuickRelay) and <code>F10</code> (Cycle Chat
            Channel) are enabled by default. Add keyboard directional triggers in Controls / Keybinds.
          </p>
        )}
        {step === 5 && preset && (
          <label style={{ display: "grid", gap: "6px" }}>
            First Preset Name
            <input
              className="input"
              value={preset.name}
              onChange={(e) => {
                const next = [{ ...preset, name: e.target.value }, ...settings.presets.slice(1)];
                void onUpdate({ ...settings, presets: next });
              }}
            />
          </label>
        )}
        {step === 6 && (
          <div>
            <p style={{ color: "var(--text-secondary)" }}>
              Verify foreground protection: clicking Test Send below checks whether{" "}
              <code>{profile?.process_names[0] ?? "RocketLeague.exe"}</code> is currently focused.
            </p>
            <button
              className="btn btn-primary"
              onClick={() =>
                api
                  .testSendChat("Team", "QuickRelay test")
                  .then(setTestResult)
                  .catch((err) => setTestResult(`Blocked as expected: ${String(err)}`))
              }
            >
              Run Foreground Guard Test
            </button>
            {testResult && <p style={{ marginTop: "10px", color: "var(--accent-cyan)" }}>{testResult}</p>}
          </div>
        )}
        {step === 7 && (
          <p style={{ color: "var(--text-secondary)" }}>
            Setup is saved locally. Launch your game and press two directional inputs to send a quick
            chat. You can re-open this wizard anytime from the system tray.
          </p>
        )}
      </div>

      <div style={{ display: "flex", justifyContent: "space-between" }}>
        <button className="btn" disabled={step === 0} onClick={() => setStep((s) => s - 1)}>
          Back
        </button>
        {step < STEPS.length - 1 ? (
          <button className="btn btn-primary" onClick={() => setStep((s) => s + 1)}>
            Next
          </button>
        ) : (
          <button className="btn btn-primary" onClick={() => void finishWizard()}>
            Finish Setup
          </button>
        )}
      </div>
    </div>
  );
}
