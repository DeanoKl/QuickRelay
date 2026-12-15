import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import type {
  ApplicationSettings,
  ChannelOverride,
  MenuType,
  Preset,
  QuickChatMessage,
} from "../types";
import { DIRECTIONS, resolveChannel, validatePresetBundleJson } from "../utils/presetHelpers";
import { DPadIcon } from "../components/DPadIcon";

interface Props {
  settings: ApplicationSettings;
  onUpdate: (next: ApplicationSettings) => Promise<void>;
}

/** Tokens a slot may contain, with the value each one will take. Mirrors `SLOT_TOKENS` in
 *  `src-tauri/src/input_fsm.rs`. */
export const SLOT_TOKEN_HELP: Array<{ token: string; label: string; sample: string }> = [
  { token: "{time}", label: "Match clock, or the wall clock", sample: "4:24" },
  { token: "{score}", label: "Your goals this match", sample: "2" },
  { token: "{clock}", label: "Match clock only", sample: "4:24" },
  { token: "{channel}", label: "Channel being sent to", sample: "Team" },
  { token: "{preset}", label: "Active preset name", sample: "Ranked" },
  { token: "{match}", label: "Both scores", sample: "2-1" },
  { token: "{opponent_score}", label: "Opponent goals this match", sample: "1" },
  { token: "{score_diff}", label: "Your goals minus theirs", sample: "+2" },
  { token: "{result}", label: "won / lost / drawn, or leading / trailing / tied while the clock runs", sample: "won" },
];

export function EditChatsView({ settings, onUpdate }: Props) {
  const [menuTab, setMenuTab] = useState<MenuType>("Primary");
  const [selectedPresetId, setSelectedPresetId] = useState<string>(settings.active_preset_id);
  const prevActivePresetRef = useRef<string>(settings.active_preset_id);

  useEffect(() => {
    if (settings.active_preset_id !== prevActivePresetRef.current) {
      if (selectedPresetId === prevActivePresetRef.current) {
        setSelectedPresetId(settings.active_preset_id);
      }
      prevActivePresetRef.current = settings.active_preset_id;
    }
  }, [settings.active_preset_id, selectedPresetId]);
  const [newName, setNewName] = useState("");
  const [importStatus, setImportStatus] = useState<{ text: string; title?: string } | null>(null);
  const [dragIndex, setDragIndex] = useState<number | null>(null);
  const [shareCode, setShareCode] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  // Where the cursor was in the slot the user last touched, so an autofill click lands there.
  const [activeSlotId, setActiveSlotId] = useState<string | null>(null);

  const preset =
    settings.presets.find((p) => p.id === selectedPresetId) ?? settings.presets[0];

  if (!preset) return null;

  const rawSlots = menuTab === "Primary" ? preset.primary_menu : preset.secondary_menu;
  const slots: QuickChatMessage[] = DIRECTIONS.flatMap((firstDir, fi) =>
    DIRECTIONS.map((_secondDir, si) => {
      const idx = fi * 4 + si;
      return (
        rawSlots.find((m) => m.slot_index === idx) ??
        rawSlots.filter((m) => m.direction === firstDir)[si] ?? {
          id: `${preset.id}-${menuTab.toLowerCase()}-${idx}`,
          menu: menuTab,
          slot_index: idx,
          direction: firstDir,
          text: "",
          channel_override: "Inherit",
          enabled: true,
        }
      );
    })
  );

  const updatePreset = async (updated: Preset) => {
    const nextPresets = settings.presets.map((p) => (p.id === updated.id ? updated : p));
    await onUpdate({ ...settings, presets: nextPresets });
  };

  const updateSlot = async (slotIndex: number, patch: Partial<QuickChatMessage>) => {
    const nextSlots = slots.map((m) => (m.slot_index === slotIndex ? { ...m, ...patch } : m));
    await updatePreset({
      ...preset,
      primary_menu: menuTab === "Primary" ? nextSlots : preset.primary_menu,
      secondary_menu: menuTab === "Secondary" ? nextSlots : preset.secondary_menu,
    });
  };

  const handleCreate = async () => {
    const name = newName.trim() || `Preset ${settings.presets.length + 1}`;
    const created = await api.createPreset(name);
    setNewName("");
    setSelectedPresetId(created.id);
    const fresh = await api.getSettings();
    await onUpdate(fresh);
  };

  const handleDuplicate = async () => {
    const dup = await api.duplicatePreset(preset.id);
    setSelectedPresetId(dup.id);
    const fresh = await api.getSettings();
    await onUpdate(fresh);
  };

  const handleDelete = async (id: string) => {
    if (settings.presets.length <= 1) return;
    await api.deletePreset(id);
    const fresh = await api.getSettings();
    setSelectedPresetId(fresh.active_preset_id);
    await onUpdate(fresh);
  };

  const handleExport = async (all: boolean) => {
    try {
      const savedPath = await api.exportPresetsToFile(
        all ? null : [preset.id],
        all ? "quickrelay-all-presets" : preset.name
      );
      const fileName = savedPath.split(/[/\\]/).pop() ?? savedPath;
      setImportStatus({ text: `Exported ${fileName}`, title: savedPath });
    } catch (err) {
      setImportStatus({ text: `Export failed: ${String(err)}` });
    }
  };

  const handleImportFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const raw = await file.text();
    const check = validatePresetBundleJson(raw);
    if (!check.valid) {
      setImportStatus({ text: `Import failed: ${check.error}` });
      return;
    }
    const added = await api.importPresets(raw);
    setImportStatus({ text: `Imported ${added} preset(s).` });
    const fresh = await api.getSettings();
    await onUpdate(fresh);
    e.target.value = "";
  };

  const toggleShareCode = async (presetId: string) => {
    if (shareCode) {
      setShareCode(null);
      return;
    }
    try {
      setShareCode(await api.getShareCode(presetId));
    } catch (err) {
      setImportStatus({ text: `Share code failed: ${String(err)}` });
    }
  };

  const copyShareCode = async () => {
    if (!shareCode) return;
    try {
      await navigator.clipboard.writeText(shareCode);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      setImportStatus({ text: "Clipboard is unavailable. Select the text and press Ctrl+C." });
    }
  };

  /** Inserts a token at the caret of the slot the user was last editing, or appends it when no
   *  field is focused. Keeps the caret after the inserted text so several tokens can be chained. */
  const insertToken = (token: string) => {
    const slot = slots.find((s) => s.id === activeSlotId);
    if (!slot) return;
    const el = document.activeElement instanceof HTMLInputElement ? document.activeElement : null;
    const text = slot.text;
    const start = el?.selectionStart ?? text.length;
    const end = el?.selectionEnd ?? text.length;
    const next = text.slice(0, start) + token + text.slice(end);
    void updateSlot(slot.slot_index, { text: next });
    if (el) {
      const caret = start + token.length;
      requestAnimationFrame(() => {
        el.focus();
        el.setSelectionRange(caret, caret);
      });
    }
  };

  const pasteShareCode = async () => {    try {
      const raw = await navigator.clipboard.readText();
      const check = validatePresetBundleJson(raw);
      if (!check.valid) {
        setImportStatus({ text: `Clipboard is not a preset: ${check.error}` });
        return;
      }
      const added = await api.importPresets(raw);
      setImportStatus({ text: `Imported ${added} preset(s) from the clipboard.` });
      const fresh = await api.getSettings();
      await onUpdate(fresh);
    } catch (err) {
      setImportStatus({ text: `Could not read the clipboard: ${String(err)}` });
    }
  };

  const handleDropPreset = async (targetIdx: number) => {
    if (dragIndex === null || dragIndex === targetIdx) return;
    const copy = [...settings.presets];
    const [moved] = copy.splice(dragIndex, 1);
    copy.splice(targetIdx, 0, moved);
    setDragIndex(null);
    await onUpdate({ ...settings, presets: copy });
  };

  return (
    <div style={{ display: "grid", gridTemplateColumns: "210px minmax(0, 1fr)", gap: "16px" }}>
      <aside className="panel no-print" style={{ marginBottom: 0, minWidth: 0, overflow: "hidden" }}>
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: "10px" }}>
          <strong style={{ fontSize: "13px" }}>Presets ({settings.presets.length})</strong>
        </div>

        <div style={{ display: "flex", gap: "6px", marginBottom: "10px" }}>
          <input
            className="input"
            placeholder="New preset name..."
            value={newName}
            onChange={(e) => setNewName(e.target.value)}
            style={{ flex: 1, minWidth: 0 }}
          />
          <button className="btn btn-primary" onClick={handleCreate}>
            Add
          </button>
        </div>

        <div style={{ display: "grid", gap: "6px", gridTemplateColumns: "minmax(0, 1fr)", marginBottom: "12px" }}>
          {settings.presets.map((p, idx) => {
            const isSelected = p.id === preset.id;
            const isActive = p.id === settings.active_preset_id;
            return (
              <div
                key={p.id}
                draggable
                onDragStart={() => setDragIndex(idx)}
                onDragOver={(e) => e.preventDefault()}
                onDrop={() => void handleDropPreset(idx)}
                onClick={() => setSelectedPresetId(p.id)}
                title={p.name}
                style={{
                  padding: "8px",
                  borderRadius: "var(--radius-sm)",
                  border: `1px solid ${isSelected ? "var(--accent-cyan)" : "var(--border-subtle)"}`,
                  background: isSelected ? "var(--accent-cyan-dim)" : "var(--bg-card)",
                  cursor: "pointer",
                  display: "flex",
                  justifyContent: "space-between",
                  alignItems: "center",
                  gap: "6px",
                  minWidth: 0,
                  overflow: "hidden",
                  opacity: p.enabled ? 1 : 0.55,
                }}
              >
                <span
                  style={{
                    flex: 1,
                    minWidth: 0,
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                    whiteSpace: "nowrap",
                  }}
                >
                  {p.name}
                </span>
                {isActive && (
                  <span className="badge badge-ok" style={{ flexShrink: 0 }}>
                    ACTIVE
                  </span>
                )}
              </div>
            );
          })}
        </div>

        <div style={{ display: "grid", gap: "6px", gridTemplateColumns: "minmax(0, 1fr)" }}>
          <button
            className="btn"
            onClick={async () => {
              await api.setActivePreset(preset.id);
            }}
            disabled={preset.id === settings.active_preset_id}
          >
            Set Active
          </button>
          <button className="btn" onClick={handleDuplicate}>
            Duplicate
          </button>
          <button
            className="btn btn-danger"
            onClick={() => void handleDelete(preset.id)}
            disabled={settings.presets.length <= 1}
          >
            Delete
          </button>
          <hr style={{ border: "none", borderTop: "1px solid var(--border-subtle)", width: "100%" }} />
          <button className="btn" onClick={() => void handleExport(false)}>
            Export Selected
          </button>
          <button className="btn" onClick={() => void handleExport(true)}>
            Export All
          </button>
          <label className="btn" style={{ textAlign: "center" }}>
            Import JSON
            <input type="file" accept=".json" onChange={handleImportFile} style={{ display: "none" }} />
          </label>
          <button className="btn" onClick={() => window.print()}>
            Print Reference Sheet
          </button>
          <button
            className="btn"
            onClick={() => void toggleShareCode(preset.id)}
            title="Copy this preset as JSON that someone else can paste back in"
          >
            {shareCode ? "Hide Share Code" : "Copy as Share Code"}
          </button>
          {shareCode && (
            <div style={{ display: "grid", gap: "6px" }}>
              <textarea
                className="input"
                readOnly
                value={shareCode}
                rows={5}
                onFocus={(e) => e.currentTarget.select()}
                style={{ fontFamily: "var(--font-mono)", fontSize: "10px", resize: "vertical" }}
              />
              <div style={{ display: "flex", gap: "6px" }}>
                <button className="btn" onClick={() => void copyShareCode()}>
                  {copied ? "Copied" : "Copy to Clipboard"}
                </button>
                <button className="btn" onClick={() => void pasteShareCode()}>
                  Import from Clipboard
                </button>
              </div>
              <span style={{ fontSize: "11px", color: "var(--text-secondary)" }}>
                Share codes use the same format as exported JSON, so the import validates them the same way.
              </span>
            </div>
          )}
          {importStatus && (
            <div
              title={importStatus.title}
              style={{
                fontSize: "11px",
                color: "var(--accent-cyan)",
                overflowWrap: "anywhere",
                wordBreak: "break-word",
                maxWidth: "100%",
              }}
            >
              {importStatus.text}
            </div>
          )}
        </div>
      </aside>

      <section style={{ minWidth: 0 }}>
        <div className="panel" style={{ display: "flex", flexWrap: "wrap", gap: "12px", alignItems: "center" }}>
          <input
            className="input"
            value={preset.name}
            onChange={(e) => void updatePreset({ ...preset, name: e.target.value })}
            style={{ fontWeight: 600, minWidth: "200px" }}
          />
          <label style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            <input
              type="checkbox"
              checked={preset.enabled}
              onChange={(e) => void updatePreset({ ...preset, enabled: e.target.checked })}
            />
            Enabled
          </label>
          <label style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            Preset Channel:
            <select
              className="select"
              value={preset.default_channel}
              onChange={(e) =>
                void updatePreset({ ...preset, default_channel: e.target.value as ChannelOverride })
              }
            >
              <option value="Inherit">Inherit ({settings.current_channel})</option>
              <option value="Public">Public</option>
              <option value="Team">Team</option>
              <option value="Party">Party</option>
            </select>
          </label>

          <div className="no-print" style={{ marginLeft: "auto", display: "flex", gap: "6px", alignItems: "center", flexWrap: "wrap" }}>
            <button
              type="button"
              className={`btn ${menuTab === "Primary" ? "btn-primary" : ""}`}
              onClick={() => setMenuTab("Primary")}
            >
              Primary Menu (16){(settings.active_menu ?? "Primary") === "Primary" ? " ✓" : ""}
            </button>
            <button
              type="button"
              className={`btn ${menuTab === "Secondary" ? "btn-primary" : ""}`}
              onClick={() => setMenuTab("Secondary")}
            >
              Secondary Menu (16){(settings.active_menu ?? "Primary") === "Secondary" ? " ✓" : ""}
            </button>
            <button
              type="button"
              className={`btn ${(settings.active_menu ?? "Primary") === menuTab ? "" : "btn-primary"}`}
              disabled={(settings.active_menu ?? "Primary") === menuTab}
              title="Select which menu (Primary or Secondary) your controller/keyboard uses by default in-game"
              onClick={() => void onUpdate({ ...settings, active_menu: menuTab })}
            >
              {(settings.active_menu ?? "Primary") === menuTab
                ? `Active: ${menuTab}`
                : `Select ${menuTab} Menu`}
            </button>
          </div>
        </div>

        <div
          className="panel no-print"
          style={{ marginBottom: "12px", padding: "10px 12px" }}
          aria-label="Available message tokens"
        >
          <div style={{ display: "flex", alignItems: "center", gap: "8px", flexWrap: "wrap" }}>
            <span style={{ fontSize: "12px", fontWeight: 600, color: "var(--text-secondary)" }}>
              Insert into a message:
            </span>
            {SLOT_TOKEN_HELP.map((t) => (
              <button
                key={t.token}
                className="btn"
                style={{ padding: "2px 8px", fontFamily: "var(--font-mono)", fontSize: "11px" }}
                title={`${t.label}. Example: ${t.sample}`}
                onClick={() => insertToken(t.token)}
              >
                {t.token}
              </button>
            ))}
            <span style={{ fontSize: "11px", color: "var(--text-secondary)" }}>
              {activeSlotId
                ? "Click a token to add it where your cursor is."
                : "Click a message first, then click a token."}
            </span>
          </div>
        </div>

        <div className="chat-grid-2col">
          {DIRECTIONS.map((dir) => {
            const categorySlots = slots.filter((s) => s.direction === dir);
            return (
              <div key={dir} className="panel" style={{ marginBottom: 0 }}>
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: "8px",
                    fontWeight: 600,
                    marginBottom: "10px",
                    color: "var(--accent-cyan)",
                  }}
                >
                  <DPadIcon direction={dir} size={24} />
                  <span>1st Press ({dir})</span>
                </div>
                <div style={{ display: "grid", gap: "8px" }}>
                  {categorySlots.map((msg, idx) => {
                    const effective = resolveChannel(
                      msg.channel_override,
                      preset.default_channel,
                      settings.current_channel
                    );
                    return (
                      <div
                        key={msg.id}
                        style={{
                          display: "grid",
                          gridTemplateColumns: "30px minmax(0, 1fr) 82px auto auto",
                          gap: "6px",
                          alignItems: "center",
                          opacity: msg.enabled ? 1 : 0.45,
                        }}
                      >
                        <span
                          title={`2nd Press: ${DIRECTIONS[idx]}`}
                          style={{ display: "flex", alignItems: "center", justifyContent: "center" }}
                        >
                          <DPadIcon direction={DIRECTIONS[idx]} size={22} />
                        </span>
                        <input
                          className="input"
                          style={{ minWidth: 0 }}
                          value={msg.text}
                          placeholder={
                            activeSlotId === msg.id
                              ? `Try: GG {score}, {time}`
                              : "Empty slot..."
                          }
                          title="Tip: {time}, {score}, {channel} and {preset} are filled in when the message is sent"
                          onFocus={() => setActiveSlotId(msg.id)}
                          onChange={(e) => void updateSlot(msg.slot_index, { text: e.target.value })}
                        />
                        <select
                          className="select"
                          title={`Effective channel: ${effective}`}
                          value={msg.channel_override}
                          onChange={(e) =>
                            void updateSlot(msg.slot_index, {
                              channel_override: e.target.value as ChannelOverride,
                            })
                          }
                        >
                          <option value="Inherit">Inherit</option>
                          <option value="Public">Public</option>
                          <option value="Team">Team</option>
                          <option value="Party">Party</option>
                        </select>
                        <input
                          type="checkbox"
                          title="Enable slot"
                          checked={msg.enabled}
                          onChange={(e) => void updateSlot(msg.slot_index, { enabled: e.target.checked })}
                        />
                        <button
                          className="btn no-print"
                          title="Clear slot"
                          style={{ padding: "4px 8px" }}
                          onClick={() => void updateSlot(msg.slot_index, { text: "" })}
                        >
                          ×
                        </button>
                      </div>
                    );
                  })}
                </div>
              </div>
            );
          })}
        </div>
      </section>
    </div>
  );
}
