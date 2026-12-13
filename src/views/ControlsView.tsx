import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../api";
import type {
  AppAction,
  ApplicationSettings,
  ChatChannel,
  ControllerInfo,
  DeviceType,
  GameProfile,
  InputBinding,
  PressMode,
} from "../types";

interface Props {
  settings: ApplicationSettings;
  onUpdate: (next: ApplicationSettings) => Promise<void>;
}

const ALL_ACTIONS: AppAction[] = [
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
];

/** Actions whose bindings may legitimately need two presses from the same trigger. */
const REPEATABLE_ACTIONS: AppAction[] = ["DirectionUp", "DirectionDown", "DirectionLeft", "DirectionRight"];

export function ControlsView({ settings, onUpdate }: Props) {
  const [controllers, setControllers] = useState<ControllerInfo[]>([]);
  const [recordingId, setRecordingId] = useState<string | null>(null);

  const refreshControllers = () => {
    api.listControllers().then(setControllers).catch(() => {});
  };

  useEffect(() => {
    refreshControllers();
    const unlisten = listen<{ device_type: DeviceType; input_code: string }>(
      "quickrelay://input-recorded",
      (e) => {
        if (!recordingId) return;
        const nextBindings = applyRepeatRules(
          settings.bindings.map((b) =>
            b.id === recordingId
              ? { ...b, device_type: e.payload.device_type, input_code: e.payload.input_code }
              : b
          )
        );
        setRecordingId(null);
        void onUpdate({ ...settings, bindings: nextBindings });
      }
    );
    return () => {
      void unlisten.then((f) => f());
    };
  }, [recordingId, settings, onUpdate]);

  const startListen = async (id: string) => {
    setRecordingId(id);
    await api.startInputRecording();
  };

  const cancelListen = async () => {
    setRecordingId(null);
    await api.cancelInputRecording();
  };

  const addBinding = async () => {
    const fresh: InputBinding = {
      id: crypto.randomUUID(),
      device_type: "Keyboard",
      device_id: "default",
      input_code: "",
      press_mode: "Single",
      action: "SecondaryMenu",
      enabled: true,
      repeats: false,
    };
    await onUpdate({
      ...settings,
      bindings: applyRepeatRules([...settings.bindings, fresh]),
    });
  };

  const updateBinding = async (id: string, patch: Partial<InputBinding>) => {
    const next = settings.bindings.map((b) => (b.id === id ? { ...b, ...patch } : b));
    await onUpdate({ ...settings, bindings: applyRepeatRules(next) });
  };

  const removeBinding = async (id: string) => {
    await onUpdate({
      ...settings,
      bindings: applyRepeatRules(settings.bindings.filter((b) => b.id !== id)),
    });
  };

  const toggleChannelEnabled = async (ch: ChatChannel) => {
    const exists = settings.enabled_channels.includes(ch);
    if (exists && settings.enabled_channels.length <= 1) return;
    const next = exists
      ? settings.enabled_channels.filter((c) => c !== ch)
      : [...settings.enabled_channels, ch];
    await onUpdate({ ...settings, enabled_channels: next });
  };

  // A binding "repeats" when it is the only trigger for its action on its device. One physical press
  // may then open a category and later pick the message, which is how a single controller button can
  // drive a game whose D-Pad is already taken. When a second trigger exists this is switched off so
  // one press never acts twice.
  const applyRepeatRules = (bindings: InputBinding[]): InputBinding[] => {
    const countFor = (b: InputBinding) =>
      bindings.filter(
        (o) =>
          o.enabled &&
          o.device_type === b.device_type &&
          o.action === b.action &&
          o.input_code.trim().length > 0
      ).length;
    return bindings.map((b) => {
      if (!REPEATABLE_ACTIONS.includes(b.action)) {
        return b.repeats ? { ...b, repeats: false } : b;
      }
      const repeats = b.enabled && b.input_code.trim().length > 0 && countFor(b) === 1;
      return b.repeats === repeats ? b : { ...b, repeats };
    });
  };

  const activeProfile =
    settings.game_profiles.find((p) => p.id === settings.active_game_profile_id) ??
    settings.game_profiles[0];

  const updateProfile = async (patch: Partial<GameProfile>) => {
    if (!activeProfile) return;
    const updated = { ...activeProfile, ...patch };
    const nextProfiles = settings.game_profiles.map((p) =>
      p.id === updated.id ? updated : p
    );
    await onUpdate({ ...settings, game_profiles: nextProfiles });
  };

  return (
    <div>
      <section className="panel">
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: "10px" }}>
          <strong>Connected Controllers</strong>
          <button className="btn" onClick={refreshControllers}>
            Refresh
          </button>
        </div>
        {controllers.length === 0 ? (
          <div style={{ color: "var(--text-secondary)" }}>
            No XInput or WinMM controllers detected. Keyboard bindings remain active.
          </div>
        ) : (
          <div style={{ display: "flex", gap: "8px", flexWrap: "wrap" }}>
            {controllers.map((c) => (
              <span key={c.id} className="badge badge-ok">
                {c.name} ({c.backend})
              </span>
            ))}
          </div>
        )}
      </section>

      {activeProfile && (
        <section className="panel">
          <strong style={{ display: "block", marginBottom: "10px" }}>
            Game Profile & Chat Keys ({activeProfile.name})
          </strong>
          <div style={{ display: "grid", gridTemplateColumns: "repeat(3, 1fr)", gap: "10px", marginBottom: "10px" }}>
            <label style={{ display: "grid", gap: "4px" }}>
              Target .exe (comma-separated)
              <input
                className="input"
                value={activeProfile.process_names.join(", ")}
                onChange={(e) =>
                  void updateProfile({
                    process_names: e.target.value
                      .split(",")
                      .map((s) => s.trim())
                      .filter(Boolean),
                  })
                }
              />
            </label>
            <label style={{ display: "grid", gap: "4px" }}>
              Chat-Open Delay (ms)
              <input
                className="input"
                type="number"
                min={0}
                max={300}
                value={activeProfile.chat_open_delay_ms}
                onChange={(e) =>
                  void updateProfile({ chat_open_delay_ms: Number(e.target.value) || 0 })
                }
              />
            </label>
          </div>
          <div style={{ display: "grid", gridTemplateColumns: "repeat(3, 1fr)", gap: "10px" }}>
            {(["Public", "Team", "Party"] as ChatChannel[]).map((ch) => {
              const keyVal =
                ch === "Public"
                  ? activeProfile.public_chat_key
                  : ch === "Team"
                  ? activeProfile.team_chat_key
                  : activeProfile.party_chat_key;
              return (
                <div key={ch} style={{ display: "grid", gap: "6px" }}>
                  <label style={{ display: "flex", justifyContent: "space-between" }}>
                    <span>{ch} Chat Key</span>
                    <input
                      type="checkbox"
                      checked={settings.enabled_channels.includes(ch)}
                      onChange={() => void toggleChannelEnabled(ch)}
                      title="Include in channel cycle"
                    />
                  </label>
                  <input
                    className="input"
                    value={keyVal}
                    onChange={(e) =>
                      void updateProfile(
                        ch === "Public"
                          ? { public_chat_key: e.target.value }
                          : ch === "Team"
                          ? { team_chat_key: e.target.value }
                          : { party_chat_key: e.target.value }
                      )
                    }
                  />
                </div>
              );
            })}
          </div>
        </section>
      )}

      <section className="panel">
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: "10px" }}>
          <strong>App & Chat Bindings</strong>
          <button className="btn btn-primary" onClick={addBinding}>
            Add Binding
          </button>
        </div>

        <div style={{ display: "grid", gap: "8px" }}>
          {settings.bindings.map((b) => {
            const isListening = recordingId === b.id;
            return (
              <div
                key={b.id}
                style={{
                  display: "grid",
                  gridTemplateColumns: "180px 100px 100px 120px auto auto auto",
                  gap: "8px",
                  alignItems: "center",
                }}
              >
                <select
                  className="select"
                  value={b.action}
                  onChange={(e) => void updateBinding(b.id, { action: e.target.value as AppAction })}
                >
                  {ALL_ACTIONS.map((act) => (
                    <option key={act} value={act}>
                      {act}
                    </option>
                  ))}
                </select>
                <select
                  className="select"
                  value={b.device_type}
                  onChange={(e) =>
                    void updateBinding(b.id, { device_type: e.target.value as DeviceType })
                  }
                >
                  <option value="XInput">XInput</option>
                  <option value="WinMM">WinMM</option>
                  <option value="Keyboard">Keyboard</option>
                </select>
                <select
                  className="select"
                  value={b.press_mode}
                  onChange={(e) =>
                    void updateBinding(b.id, { press_mode: e.target.value as PressMode })
                  }
                >
                  <option value="Single">Single</option>
                  <option value="Double">Double</option>
                  <option value="Triple">Triple</option>
                  <option value="Hold">Hold</option>
                </select>
                <input
                  className="input"
                  value={isListening ? "Press input..." : b.input_code}
                  onChange={(e) => void updateBinding(b.id, { input_code: e.target.value })}
                />
                {isListening ? (
                  <button className="btn" onClick={cancelListen}>
                    Cancel
                  </button>
                ) : (
                  <button className="btn" onClick={() => void startListen(b.id)}>
                    Listen
                  </button>
                )}
                <button className="btn" onClick={() => void updateBinding(b.id, { input_code: "" })}>
                  Clear
                </button>
                <button className="btn btn-danger" onClick={() => void removeBinding(b.id)}>
                  Remove
                </button>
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
            );
          })}
        </div>

        <label style={{ display: "grid", gap: "4px", marginTop: "14px", maxWidth: "520px" }}>
          Keyboard triggers work when
          <select
            className="select"
            value={settings.keyboard_trigger_scope}
            onChange={(e) =>
              void onUpdate({
                ...settings,
                keyboard_trigger_scope: e.target.value as ApplicationSettings["keyboard_trigger_scope"],
              })
            }
          >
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
