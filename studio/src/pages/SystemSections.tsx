import React, { useEffect } from 'react';
import { Copy } from 'lucide-react';
import {
  ActionButton,
  CleanSlider,
  CleanToggle,
  PageHeader,
  SectionGroup,
  SegmentedPill,
  SettingRow,
} from '../components/SettingRow';
import { openLogsFolder } from '../lib/tauriBridge';
import { useDropStore } from '../store/useDropStore';

function formatCallDuration(totalSec: number): string {
  const m = Math.floor(totalSec / 60);
  const s = totalSec % 60;
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
}

export const CallsSection: React.FC = () => {
  const audioState = useDropStore((s) => s.audioState);
  const audioRenderDevices = useDropStore((s) => s.audioRenderDevices);
  const audioCaptureDevices = useDropStore((s) => s.audioCaptureDevices);
  const hasCamera = useDropStore((s) => s.hasCamera);
  const cameraMirrorActive = useDropStore((s) => s.cameraMirrorActive);
  const toggleCameraMirror = useDropStore((s) => s.toggleCameraMirror);
  const toggleMicMute = useDropStore((s) => s.toggleMicMute);
  const setMasterVolume = useDropStore((s) => s.setMasterVolume);
  const toggleVolumeMuted = useDropStore((s) => s.toggleVolumeMuted);
  const refreshAudioDevices = useDropStore((s) => s.refreshAudioDevices);
  const setDefaultAudioDevice = useDropStore((s) => s.setDefaultAudioDevice);
  const playAudioTestChime = useDropStore((s) => s.playAudioTestChime);

  useEffect(() => {
    void refreshAudioDevices();
  }, [refreshAudioDevices]);

  return (
    <div className="animate-page-enter mx-auto max-w-[760px] pb-16">
      <PageHeader
        title="Calls & Audio"
        subtitle="Instant Core Audio mic mute, endpoint routing, and live call timer detection."
        right={
          <div className="flex items-center gap-2">
            <ActionButton size="sm" onClick={() => void playAudioTestChime()}>
              Test Chime
            </ActionButton>
            <ActionButton size="sm" onClick={() => void refreshAudioDevices()}>
              Refresh Devices
            </ActionButton>
          </div>
        }
      />

      <SectionGroup title="Microphone & Call Timer">
        <SettingRow
          id="row-mic-mute"
          label="Global Capture Mute"
          description={`Press Ctrl+Alt+M anywhere · Camera: ${hasCamera ? 'Detected' : 'Not detected'}`}
        >
          <div className="flex items-center gap-3">
            <span className="tabular-nums font-mono text-[11.5px] text-[#8E8E96]">
              {audioState.call_active
                ? `In Call · ${formatCallDuration(audioState.call_seconds)}`
                : 'No active call'}
            </span>
            <ActionButton
              size="sm"
              variant={audioState.mic_muted ? 'danger' : 'primary'}
              onClick={() => void toggleMicMute()}
            >
              {audioState.mic_muted ? 'Mic Muted' : 'Mic Live'}
            </ActionButton>
          </div>
        </SettingRow>

        <SettingRow
          id="row-camera-mirror"
          label="Camera Mirror (Island Audio Tab)"
          description="Lazily opens your webcam inside Drop Island so you can check lighting before a call. 0% CPU when closed."
        >
          <ActionButton
            size="sm"
            variant={cameraMirrorActive ? 'primary' : 'secondary'}
            onClick={() => void toggleCameraMirror()}
          >
            {cameraMirrorActive ? 'Mirror Active (Stop)' : 'Preview Camera Mirror'}
          </ActionButton>
        </SettingRow>

        <SettingRow
          id="row-master-volume"
          label="Master Output Volume"
          description="Direct Windows WASAPI endpoint gain."
        >
          <div className="flex items-center gap-3">
            <CleanSlider
              value={Math.round(audioState.volume * 100)}
              min={0}
              max={100}
              step={2}
              onChange={(pct) => void setMasterVolume(pct / 100)}
              formatValue={(v) => `${v}%`}
              ariaLabel="Master output volume"
            />
            <CleanToggle
              checked={!audioState.volume_muted}
              onChange={(on) => void toggleVolumeMuted(!on)}
              label="Output unmuted"
            />
          </div>
        </SettingRow>
      </SectionGroup>

      <SectionGroup title="Audio Routing">
        <SettingRow
          id="row-audio-devices"
          label="Playback Output (Speakers / Headphones)"
          description="Click any endpoint to make it Windows default."
          stacked
        >
          {audioRenderDevices.length === 0 ? (
            <div className="text-[12px] text-[#686870]">
              Connect drop_core.exe to enumerate Windows output devices.
            </div>
          ) : (
            <div className="space-y-1">
              {audioRenderDevices.map((d) => (
                <button
                  key={d.id}
                  type="button"
                  onClick={() => void setDefaultAudioDevice(d.id)}
                  className={`flex w-full items-center justify-between rounded-xl border px-3.5 py-2 text-left text-[12.5px] transition ${
                    d.is_default
                      ? 'border-white/30 bg-[#16161B] font-medium text-[#F4F4F5]'
                      : 'border-white/[0.06] bg-[#111115] text-[#8E8E96] hover:border-white/15 hover:text-[#F4F4F5]'
                  }`}
                >
                  <span className="truncate">{d.name}</span>
                  {d.is_default && (
                    <span className="rounded-full bg-white px-2 py-0.5 text-[10px] font-semibold text-[#09090B]">
                      Default
                    </span>
                  )}
                </button>
              ))}
            </div>
          )}
        </SettingRow>

        <SettingRow
          label="Capture Input (Microphones)"
          description="Switch active communications microphone immediately."
          stacked
        >
          {audioCaptureDevices.length === 0 ? (
            <div className="text-[12px] text-[#686870]">
              No active input endpoints listed yet.
            </div>
          ) : (
            <div className="space-y-1">
              {audioCaptureDevices.map((d) => (
                <button
                  key={d.id}
                  type="button"
                  onClick={() => void setDefaultAudioDevice(d.id)}
                  className={`flex w-full items-center justify-between rounded-xl border px-3.5 py-2 text-left text-[12.5px] transition ${
                    d.is_default
                      ? 'border-white/30 bg-[#16161B] font-medium text-[#F4F4F5]'
                      : 'border-white/[0.06] bg-[#111115] text-[#8E8E96] hover:border-white/15 hover:text-[#F4F4F5]'
                  }`}
                >
                  <span className="truncate">{d.name}</span>
                  {d.is_default && (
                    <span className="rounded-full bg-white px-2 py-0.5 text-[10px] font-semibold text-[#09090B]">
                      Default
                    </span>
                  )}
                </button>
              ))}
            </div>
          )}
        </SettingRow>
      </SectionGroup>
    </div>
  );
};

export const StreamingSection: React.FC = () => {
  const streamToolsConfig = useDropStore((s) => s.streamToolsConfig);
  const streamTools = useDropStore((s) => s.streamTools);
  const updateStreamToolsConfig = useDropStore((s) => s.updateStreamToolsConfig);
  const toggleObsRecord = useDropStore((s) => s.toggleObsRecord);
  const toggleObsStream = useDropStore((s) => s.toggleObsStream);
  const captureState = useDropStore((s) => s.captureState);
  const toggleScreenRecording = useDropStore((s) => s.toggleScreenRecording);
  const takeScreenshot = useDropStore((s) => s.takeScreenshot);
  const showToast = useDropStore((s) => s.showToast);

  return (
    <div className="animate-page-enter mx-auto max-w-[760px] pb-16">
      <PageHeader
        title="Streaming & Capture"
        subtitle="Lazy OBS WebSocket v5 REC/LIVE telemetry, local screen capture, and export webhooks."
      />

      <SectionGroup title="Screen Capture">
        <SettingRow
          id="row-screen-capture"
          label="Native Screen Recorder & Screenshot"
          description={
            captureState.recording
              ? `Recording MP4 · ${formatCallDuration(captureState.elapsed_sec)} elapsed`
              : 'Automatically pins saved MP4 clips & PNG screenshots onto your File Shelf.'
          }
        >
          <div className="flex items-center gap-2">
            <ActionButton size="sm" onClick={() => void takeScreenshot()}>
              Screenshot
            </ActionButton>
            <ActionButton
              size="sm"
              variant={captureState.recording ? 'danger' : 'primary'}
              onClick={() => void toggleScreenRecording()}
            >
              {captureState.recording ? 'Stop Recording' : 'Record Screen'}
            </ActionButton>
          </div>
        </SettingRow>
      </SectionGroup>

      <SectionGroup title="OBS Studio (WebSocket v5)">
        <SettingRow
          id="row-obs-ws"
          label="Enable OBS WebSocket Client"
          description={`Status: ${streamTools.obs_connected ? 'Connected' : streamTools.obs_status}`}
        >
          <CleanToggle
            checked={streamToolsConfig.obs_enabled}
            onChange={(obs_enabled) => void updateStreamToolsConfig({ obs_enabled })}
            label="Enable OBS WebSocket"
          />
        </SettingRow>

        <SettingRow
          label="Server Host, Port & Password"
          description="Defaults to local OBS Studio WebSocket v5 on port 4455."
          stacked
        >
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
            <input
              type="text"
              value={streamToolsConfig.obs_host}
              onChange={(e) =>
                void updateStreamToolsConfig({ obs_host: e.target.value })
              }
              placeholder="127.0.0.1"
              className="rounded-xl border border-white/[0.08] bg-[#141418] px-3 py-1.5 font-mono text-[12px] text-[#F4F4F5] focus:outline-none"
            />
            <input
              type="number"
              value={streamToolsConfig.obs_port}
              onChange={(e) =>
                void updateStreamToolsConfig({ obs_port: Number(e.target.value) || 4455 })
              }
              placeholder="4455"
              className="tabular-nums rounded-xl border border-white/[0.08] bg-[#141418] px-3 py-1.5 font-mono text-[12px] text-[#F4F4F5] focus:outline-none"
            />
            <input
              type="password"
              value={streamToolsConfig.obs_password}
              onChange={(e) =>
                void updateStreamToolsConfig({ obs_password: e.target.value })
              }
              placeholder="Password (optional)"
              className="rounded-xl border border-white/[0.08] bg-[#141418] px-3 py-1.5 text-[12px] text-[#F4F4F5] focus:outline-none"
            />
          </div>
          {streamToolsConfig.obs_enabled && (
            <div className="mt-2 flex items-center gap-2">
              <ActionButton
                size="sm"
                variant={streamTools.recording ? 'danger' : 'secondary'}
                onClick={() => void toggleObsRecord()}
              >
                {streamTools.recording ? `REC ${streamTools.record_timecode}` : 'Toggle Record'}
              </ActionButton>
              <ActionButton
                size="sm"
                variant={streamTools.streaming ? 'primary' : 'secondary'}
                onClick={() => void toggleObsStream()}
              >
                {streamTools.streaming ? `LIVE ${streamTools.stream_timecode}` : 'Toggle Stream'}
              </ActionButton>
            </div>
          )}
        </SettingRow>
      </SectionGroup>

      <SectionGroup title="Creator Feeds">
        <SettingRow
          id="row-export-watcher"
          label="Render / Export Progress Watcher"
          description="Push DaVinci, Blender, or FFmpeg progress to POST http://127.0.0.1:47832/v1/progress."
        >
          <div className="flex items-center gap-2">
            <ActionButton
              size="sm"
              onClick={() => {
                void navigator.clipboard.writeText(
                  'http://127.0.0.1:47832/v1/progress',
                );
                showToast('Copied progress webhook URL');
              }}
            >
              <Copy className="h-3 w-3" />
              <span>Copy URL</span>
            </ActionButton>
            <CleanToggle
              checked={streamToolsConfig.watch_exports}
              onChange={(watch_exports) =>
                void updateStreamToolsConfig({ watch_exports })
              }
              label="Watch exports"
            />
          </div>
        </SettingRow>

        <SettingRow
          id="row-twitch-chat"
          label="Twitch IRC Live Chat"
          description={
            streamTools.twitch_connected
              ? `Connected to #${streamTools.twitch_channel}`
              : 'Read-only chat inside Drop Island Stream tab.'
          }
        >
          <div className="flex items-center gap-2">
            <input
              type="text"
              value={streamToolsConfig.twitch_channel}
              onChange={(e) =>
                void updateStreamToolsConfig({ twitch_channel: e.target.value })
              }
              placeholder="channel"
              className="w-36 rounded-full border border-white/[0.08] bg-[#141418] px-3 py-1 text-[12px] text-[#F4F4F5] focus:outline-none"
            />
            <CleanToggle
              checked={streamToolsConfig.twitch_enabled}
              onChange={(twitch_enabled) =>
                void updateStreamToolsConfig({ twitch_enabled })
              }
              label="Twitch chat"
            />
          </div>
        </SettingRow>
      </SectionGroup>
    </div>
  );
};

export const GamingSection: React.FC = () => {
  const autoPauseFullscreen = useDropStore((s) => s.autoPauseFullscreen);
  const autoPauseMode = useDropStore((s) => s.autoPauseMode);
  const pauseReason = useDropStore((s) => s.pauseReason);
  const autoPauseBattery = useDropStore((s) => s.autoPauseBattery);
  const coldPauseSec = useDropStore((s) => s.coldPauseSec);
  const updateAutoPauseSettings = useDropStore((s) => s.updateAutoPauseSettings);
  const gameStripConfig = useDropStore((s) => s.gameStripConfig);
  const gameStripSnapshot = useDropStore((s) => s.gameStripSnapshot);
  const updateGameStripConfig = useDropStore((s) => s.updateGameStripConfig);
  const toggleGameStrip = useDropStore((s) => s.toggleGameStrip);

  return (
    <div className="animate-page-enter mx-auto max-w-[760px] pb-16">
      <PageHeader
        title="Gaming & Power"
        subtitle="Zero-GPU fullscreen hibernation plus anti-cheat safe ETW frame pacing telemetry."
        right={
          <ActionButton
            size="sm"
            variant={gameStripSnapshot.active ? 'primary' : 'secondary'}
            onClick={() => void toggleGameStrip()}
          >
            {gameStripSnapshot.active ? 'Hide FPS Strip' : 'Show FPS Strip (Ctrl+Alt+G)'}
          </ActionButton>
        }
      />

      <SectionGroup title="Smart Auto-Pause">
        <SettingRow
          id="row-auto-pause"
          label="Enable Auto-Pause"
          description={`Current reason: ${pauseReason === 'none' ? 'playing' : pauseReason.replace('_', ' ')}`}
        >
          <CleanToggle
            checked={autoPauseFullscreen}
            onChange={(v) => void updateAutoPauseSettings({ fullscreen: v })}
            label="Enable auto-pause"
          />
        </SettingRow>

        <SettingRow
          id="row-auto-pause-mode"
          label="Auto-Pause Trigger"
          description="Any Window pauses immediately when any app opens on the monitor (0% GPU)."
        >
          <SegmentedPill
            size="sm"
            value={autoPauseMode}
            onChange={(mode) =>
              void updateAutoPauseSettings({ mode })
            }
            options={[
              { value: 'any_window', label: 'Any Window' },
              { value: 'maximized_or_fullscreen', label: 'Maximized' },
              { value: 'fullscreen_only', label: 'Fullscreen' },
            ]}
          />
        </SettingRow>

        <SettingRow
          label="Pause on Battery Power"
          description="Automatically conserves laptop battery when unplugged."
        >
          <CleanToggle
            checked={autoPauseBattery}
            onChange={(v) => void updateAutoPauseSettings({ battery: v })}
            label="Pause battery"
          />
        </SettingRow>

        <SettingRow
          id="row-cold-pause"
          label="Cold-Pause Decoder Release"
          description="Unload Media Foundation decoder buffers after sustained pause."
        >
          <SegmentedPill
            size="sm"
            value={String(coldPauseSec)}
            onChange={(v) =>
              void updateAutoPauseSettings({ coldPauseSec: Number(v) })
            }
            options={[
              { value: '5', label: '5s' },
              { value: '15', label: '15s' },
              { value: '30', label: '30s' },
              { value: '60', label: '60s' },
            ]}
          />
        </SettingRow>
      </SectionGroup>

      <SectionGroup title="Zero-Injection FPS Strip">
        <SettingRow
          id="row-game-strip"
          label="Enable Game FPS Strip"
          description={`Source: ${
            gameStripSnapshot.etw_available ? 'ETW DXGI Present' : 'DWM Timing Fallback'
          }`}
        >
          <CleanToggle
            checked={gameStripConfig.enabled}
            onChange={(enabled) => void updateGameStripConfig({ enabled })}
            label="Enable FPS strip"
          />
        </SettingRow>

        <SettingRow
          label="Auto-Show Over Borderless Fullscreen"
          description="Displays the click-through top-bezel FPS bar when gaming."
        >
          <CleanToggle
            checked={gameStripConfig.auto_on_fullscreen}
            onChange={(auto_on_fullscreen) =>
              void updateGameStripConfig({ auto_on_fullscreen })
            }
            label="Auto show FPS strip"
          />
        </SettingRow>

        <SettingRow label="Live Strip Readout">
          <div className="tabular-nums font-mono text-[12px] text-[#F4F4F5]">
            {gameStripSnapshot.active
              ? `${Math.round(gameStripSnapshot.fps)} FPS · ${gameStripSnapshot.frame_ms.toFixed(1)} ms · CPU ${Math.round(gameStripSnapshot.cpu_pct)}% · VRAM ${Math.round(gameStripSnapshot.vram_mb)} MB`
              : 'Idle (0% CPU until triggered)'}
          </div>
        </SettingRow>
      </SectionGroup>
    </div>
  );
};

export const AgentsSection: React.FC = () => {
  const agentHubConfig = useDropStore((s) => s.agentHubConfig);
  const agentHookUrl = useDropStore((s) => s.agentHookUrl);
  const agentSessions = useDropStore((s) => s.agentSessions);
  const updateAgentHubConfig = useDropStore((s) => s.updateAgentHubConfig);
  const clearAgentSessions = useDropStore((s) => s.clearAgentSessions);
  const focusAgentSession = useDropStore((s) => s.focusAgentSession);
  const showToast = useDropStore((s) => s.showToast);

  const copyHook = () => {
    const cmd = `Invoke-RestMethod -Method Post -Uri ${agentHookUrl} -ContentType 'application/json' -Body '{"session_id":"cli-1","agent":"claude-code","status":"needs_input","task":"Review diff"}'`;
    void navigator.clipboard.writeText(cmd);
    showToast('Copied PowerShell hook example');
  };

  return (
    <div className="animate-page-enter mx-auto max-w-[760px] pb-16">
      <PageHeader
        title="AI Agents"
        subtitle="Surface Claude Code, Codex, Antigravity, Gemini CLI & Hermes status cleanly in Drop Island."
        right={
          <ActionButton size="sm" onClick={copyHook}>
            <Copy className="h-3.5 w-3.5" />
            <span>Copy Hook Command</span>
          </ActionButton>
        }
      />

      <SectionGroup title="Agent Listener">
        <SettingRow
          id="row-agent-hub"
          label="Enable Localhost Agent Hub"
          description={`Accepts POST ${agentHookUrl} events and highlights needs_input prompts.`}
        >
          <CleanToggle
            checked={agentHubConfig.enabled}
            onChange={(enabled) => void updateAgentHubConfig({ enabled })}
            label="Enable Agent Hub"
          />
        </SettingRow>

        <SettingRow
          label="Passive Local Process Detection"
          description="Detect claude.exe, codex.exe, gemini.exe, antigravity.exe, and hermes.exe."
        >
          <CleanToggle
            checked={agentHubConfig.watch_processes}
            onChange={(watch_processes) =>
              void updateAgentHubConfig({ watch_processes })
            }
            label="Watch agent processes"
          />
        </SettingRow>
      </SectionGroup>

      <SectionGroup
        title={`Active Sessions (${agentSessions.length})`}
        right={
          agentSessions.length > 0 ? (
            <ActionButton size="sm" onClick={() => void clearAgentSessions()}>
              Clear All
            </ActionButton>
          ) : undefined
        }
      >
        <SettingRow
          id="row-agent-sessions"
          label="Connected Coding Agents"
          description="Focus jumps straight to the agent's terminal or IDE window."
          stacked
        >
          {agentSessions.length === 0 ? (
            <div className="rounded-xl border border-dashed border-white/[0.08] py-7 text-center text-[12.5px] text-[#686870]">
              No active agent sessions reporting right now.
            </div>
          ) : (
            <div className="divide-y divide-white/[0.06] rounded-xl border border-white/[0.07] bg-[#111115]">
              {agentSessions.map((sess) => (
                <div
                  key={sess.session_id}
                  className="flex items-center justify-between gap-3 px-3.5 py-2.5"
                >
                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <span
                        className={`h-2 w-2 rounded-full ${
                          sess.status === 'needs_input'
                            ? 'bg-amber-400'
                            : sess.status === 'error'
                              ? 'bg-red-400'
                              : sess.status === 'done'
                                ? 'bg-zinc-400'
                                : 'bg-emerald-400'
                        }`}
                      />
                      <span className="text-[13px] font-medium text-[#F4F4F5]">
                        {sess.agent}
                      </span>
                      <span className="font-mono text-[10.5px] uppercase text-[#686870]">
                        {sess.status}
                      </span>
                    </div>
                    <div className="mt-0.5 truncate text-[12px] text-[#8E8E96]">
                      {sess.task || sess.session_id}
                    </div>
                  </div>
                  <div className="flex shrink-0 items-center gap-2">
                    <ActionButton
                      size="sm"
                      onClick={() => void focusAgentSession(sess.session_id)}
                    >
                      Focus
                    </ActionButton>
                    <ActionButton
                      size="sm"
                      variant="ghost"
                      onClick={() => void clearAgentSessions(sess.session_id)}
                    >
                      Dismiss
                    </ActionButton>
                  </div>
                </div>
              ))}
            </div>
          )}
        </SettingRow>
      </SectionGroup>
    </div>
  );
};

const HOTKEY_MAP = [
  { combo: 'Ctrl + Alt + P', action: 'Pause / Resume Live Wallpaper' },
  { combo: 'Ctrl + Alt + L', action: 'Lock / Unlock Desktop Widgets' },
  { combo: 'Ctrl + Alt + N', action: 'Next Wallpaper in Playlist' },
  { combo: 'Ctrl + Alt + I', action: 'Expand / Collapse Drop Island' },
  { combo: 'Ctrl + Alt + M', action: 'Toggle Global Microphone Mute' },
  { combo: 'Ctrl + Alt + G', action: 'Toggle Game FPS Overlay Strip' },
  { combo: 'Ctrl + Alt + Space', action: 'Open Drop Start Launcher' },
  { combo: 'Ctrl + Alt + Shift + T', action: 'Emergency Restore Windows Taskbar' },
];

export const KeysSection: React.FC = () => {
  const hotkeysEnabled = useDropStore((s) => s.hotkeysEnabled);
  const setHotkeysEnabled = useDropStore((s) => s.setHotkeysEnabled);

  return (
    <div className="animate-page-enter mx-auto max-w-[760px] pb-16">
      <PageHeader
        title="Keyboard Shortcuts"
        subtitle="System-wide native RegisterHotKey bindings handled directly by drop_core.exe."
      />

      <SectionGroup title="Global Hotkeys">
        <SettingRow
          id="row-hotkeys-toggle"
          label="Enable Global Hotkeys"
          description="Conflict-safe bindings; skips gracefully if claimed by another app."
        >
          <CleanToggle
            checked={hotkeysEnabled}
            onChange={(v) => void setHotkeysEnabled(v)}
            label="Global hotkeys"
          />
        </SettingRow>
      </SectionGroup>

      <SectionGroup title="Registered Keymap">
        {HOTKEY_MAP.map((hk) => (
          <SettingRow key={hk.combo} label={hk.action}>
            <kbd className="rounded-lg border border-white/[0.08] bg-[#141418] px-3 py-1 font-mono text-[11.5px] text-[#F4F4F5]">
              {hk.combo}
            </kbd>
          </SettingRow>
        ))}
      </SectionGroup>
    </div>
  );
};

export const GeneralSection: React.FC = () => {
  const launchAtStartup = useDropStore((s) => s.launchAtStartup);
  const setLaunchAtStartup = useDropStore((s) => s.setLaunchAtStartup);
  const videoQuality = useDropStore((s) => s.videoQuality);
  const setVideoQuality = useDropStore((s) => s.setVideoQuality);
  const gpuAdapter = useDropStore((s) => s.gpuAdapter);
  const supportedCodecs = useDropStore((s) => s.supportedCodecs);
  const videoWidth = useDropStore((s) => s.videoWidth);
  const videoHeight = useDropStore((s) => s.videoHeight);
  const coreConnected = useDropStore((s) => s.coreConnected);
  const engineState = useDropStore((s) => s.engineState);
  const privateMb = useDropStore((s) => s.privateMb);
  const restartCoreEngine = useDropStore((s) => s.restartCoreEngine);
  const cacheInfo = useDropStore((s) => s.cacheInfo);
  const clearAllCache = useDropStore((s) => s.clearAllCache);
  const user = useDropStore((s) => s.user);
  const setAuthModalOpen = useDropStore((s) => s.setAuthModalOpen);
  const signOut = useDropStore((s) => s.signOut);

  return (
    <div className="animate-page-enter mx-auto max-w-[760px] pb-16">
      <PageHeader
        title="General"
        subtitle="Startup lifecycle, streaming decode quality, hardware telemetry, and cloud sync."
      />

      <SectionGroup title="System & Quality">
        <SettingRow
          id="row-startup"
          label="Launch Drop on Windows Startup"
          description="Starts silent background drop_core.exe automatically (Studio remains 0 MB until opened)."
        >
          <CleanToggle
            checked={launchAtStartup}
            onChange={(v) => void setLaunchAtStartup(v)}
            label="Launch on startup"
          />
        </SettingRow>

        <SettingRow
          id="row-video-quality"
          label="Cloud Video Tier"
          description="Ultra automatically selects hardware AV1 / HEVC 10-bit when supported by your GPU."
        >
          <SegmentedPill
            size="sm"
            value={videoQuality}
            onChange={(q) => setVideoQuality(q)}
            options={[
              { value: 'balanced', label: 'Balanced (1080P)' },
              { value: 'ultra', label: 'Ultra (4K / AV1)' },
            ]}
          />
        </SettingRow>
      </SectionGroup>

      <SectionGroup title="Display & GPU Diagnostics">
        <SettingRow
          id="row-gpu-diagnostics"
          label="Active LowPower Adapter"
          description="Selected via DXGI_GPU_PREFERENCE_MINIMUM_POWER so discrete GPUs sleep at 0%."
        >
          <span className="font-mono text-[12px] text-[#F4F4F5]">
            {gpuAdapter || 'Connecting…'}
          </span>
        </SettingRow>

        <SettingRow
          label="Active Decode Resolution & Memory"
          description={`Engine state: ${engineState}`}
        >
          <span className="tabular-nums font-mono text-[12px] text-[#F4F4F5]">
            {videoWidth > 0 ? `${videoWidth}×${videoHeight}` : 'Idle'} ·{' '}
            {coreConnected ? `${privateMb.toFixed(1)} MB` : 'Offline'}
          </span>
        </SettingRow>

        <SettingRow
          label="Hardware Codecs Detected"
          description="Probed once via IMFMediaEngine::CanPlayType."
        >
          <div className="flex flex-wrap gap-1.5">
            {supportedCodecs.length === 0 ? (
              <span className="font-mono text-[11px] text-[#686870]">Probing…</span>
            ) : (
              supportedCodecs.map((codec) => (
                <span
                  key={codec}
                  className="rounded-full border border-white/[0.08] bg-[#16161A] px-2.5 py-0.5 font-mono text-[10.5px] text-[#F4F4F5]"
                >
                  {codec}
                </span>
              ))
            )}
          </div>
        </SettingRow>
      </SectionGroup>

      <SectionGroup title="Engine, Cache & Account">
        <SettingRow
          id="row-core-engine"
          label="drop_core.exe Process"
          description="Restart the background engine or inspect rotating crash/diagnostic logs."
        >
          <div className="flex items-center gap-2">
            <ActionButton size="sm" onClick={() => void openLogsFolder()}>
              Open Logs
            </ActionButton>
            <ActionButton size="sm" onClick={() => void restartCoreEngine()}>
              Restart Core
            </ActionButton>
          </div>
        </SettingRow>

        <SettingRow
          label="Local Video Cache"
          description={`${cacheInfo.files.length} cached setup pack file(s) using ${cacheInfo.total_mb.toFixed(1)} MB.`}
        >
          <ActionButton
            size="sm"
            disabled={cacheInfo.files.length === 0}
            onClick={() => void clearAllCache()}
          >
            Clear Cache
          </ActionButton>
        </SettingRow>

        <SettingRow
          id="row-cloud-account"
          label="Drop Cloud Account"
          description={
            user
              ? `Signed in as ${user.email}`
              : 'Optional account sync for bookmarks and published custom widget codes.'
          }
        >
          {user ? (
            <ActionButton size="sm" onClick={() => void signOut()}>
              Sign Out
            </ActionButton>
          ) : (
            <ActionButton
              size="sm"
              variant="primary"
              onClick={() => setAuthModalOpen(true)}
            >
              Sign In
            </ActionButton>
          )}
        </SettingRow>
      </SectionGroup>
    </div>
  );
};
