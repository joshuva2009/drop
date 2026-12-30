import React, { useEffect, useState } from 'react';
import { Copy, RefreshCw } from 'lucide-react';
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
import { setThemeMode, useTheme, type ThemeMode } from '../lib/theme';
import { useDropStore } from '../store/useDropStore';
import type { FontFamilyOption } from '../types/drop';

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
    <div className="animate-page-enter">
      <PageHeader
        title="Calls"
        subtitle="Your microphone, camera and speakers."
        right={
          <div className="flex items-center gap-2">
            <ActionButton size="sm" onClick={() => void playAudioTestChime()}>
              Test sound
            </ActionButton>
            <ActionButton size="sm" onClick={() => void refreshAudioDevices()}>
              Refresh
            </ActionButton>
          </div>
        }
      />

      <SectionGroup title="During a call">
        <SettingRow
          id="row-mic-mute"
          label="Microphone"
          description="Mute from anywhere with Ctrl+Alt+M."
        >
          <div className="flex items-center gap-3">
            <span className="tabular-nums text-caption text-mute">
              {audioState.call_active
                ? `In a call, ${formatCallDuration(audioState.call_seconds)}`
                : 'No active call'}
            </span>
            <ActionButton
              size="sm"
              variant={audioState.mic_muted ? 'danger' : 'primary'}
              onClick={() => void toggleMicMute()}
            >
              {audioState.mic_muted ? 'Unmute' : 'Mute'}
            </ActionButton>
          </div>
        </SettingRow>

        <SettingRow
          id="row-camera-mirror"
          label="Camera check"
          description={
            hasCamera
              ? 'See yourself in the island before you join.'
              : 'No camera found.'
          }
        >
          <ActionButton
            size="sm"
            variant={cameraMirrorActive ? 'primary' : 'secondary'}
            onClick={() => void toggleCameraMirror()}
          >
            {cameraMirrorActive ? 'Stop' : 'Open camera'}
          </ActionButton>
        </SettingRow>

        <SettingRow
          id="row-master-volume"
          label="Volume"
          description="The Windows volume for this PC."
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

      <SectionGroup title="Devices">
        <SettingRow
          id="row-audio-devices"
          label="Speakers"
          description="Choose where sound plays."
          stacked
        >
          {audioRenderDevices.length === 0 ? (
            <div className="text-body text-mute">
              Nothing to show while the engine is offline.
            </div>
          ) : (
            <div className="space-y-1">
              {audioRenderDevices.map((d) => (
                <button
                  key={d.id}
                  type="button"
                  onClick={() => void setDefaultAudioDevice(d.id)}
                  className={`flex w-full items-center justify-between rounded-[2px] border px-3.5 py-2 text-left text-body transition ${
                    d.is_default
                      ? 'border-ink bg-wash font-medium text-ink'
                      : 'border-line bg-wash text-mute hover:border-ink hover:text-ink'
                  }`}
                >
                  <span className="truncate">{d.name}</span>
                  {d.is_default && (
                    <span className="rounded-full bg-ink px-2 py-0.5 text-caption font-medium text-paper">
                      Default
                    </span>
                  )}
                </button>
              ))}
            </div>
          )}
        </SettingRow>

        <SettingRow
          label="Microphones"
          description="Choose what other people hear you through."
          stacked
        >
          {audioCaptureDevices.length === 0 ? (
            <div className="text-body text-mute">
              No microphones found yet.
            </div>
          ) : (
            <div className="space-y-1">
              {audioCaptureDevices.map((d) => (
                <button
                  key={d.id}
                  type="button"
                  onClick={() => void setDefaultAudioDevice(d.id)}
                  className={`flex w-full items-center justify-between rounded-[2px] border px-3.5 py-2 text-left text-body transition ${
                    d.is_default
                      ? 'border-ink bg-wash font-medium text-ink'
                      : 'border-line bg-wash text-mute hover:border-ink hover:text-ink'
                  }`}
                >
                  <span className="truncate">{d.name}</span>
                  {d.is_default && (
                    <span className="rounded-full bg-ink px-2 py-0.5 text-caption font-medium text-paper">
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
    <div className="animate-page-enter">
      <PageHeader
        title="Streaming"
        subtitle="Recording, OBS and Twitch in the island."
      />

      <SectionGroup title="Screen">
        <SettingRow
          id="row-screen-capture"
          label="Capture the screen"
          description={
            captureState.recording
              ? `Recording, ${formatCallDuration(captureState.elapsed_sec)}`
              : 'Recordings and screenshots land on your file shelf.'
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
              {captureState.recording ? 'Stop' : 'Record'}
            </ActionButton>
          </div>
        </SettingRow>
      </SectionGroup>

      <SectionGroup title="OBS Studio">
        <SettingRow
          id="row-obs-ws"
          label="Connect to OBS"
          description={streamTools.obs_connected ? 'Connected.' : 'Not connected.'}
        >
          <CleanToggle
            checked={streamToolsConfig.obs_enabled}
            onChange={(obs_enabled) => void updateStreamToolsConfig({ obs_enabled })}
            label="Connect to OBS"
          />
        </SettingRow>

        <SettingRow
          label="Address and password"
          description="From OBS, under Tools, WebSocket Server Settings."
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
              className="rounded-full border border-edge bg-paper px-3 h-10 text-body text-ink"
            />
            <input
              type="number"
              value={streamToolsConfig.obs_port}
              onChange={(e) =>
                void updateStreamToolsConfig({ obs_port: Number(e.target.value) || 4455 })
              }
              placeholder="4455"
              className="tabular-nums rounded-full border border-edge bg-paper px-3 h-10 text-body text-ink"
            />
            <input
              type="password"
              value={streamToolsConfig.obs_password}
              onChange={(e) =>
                void updateStreamToolsConfig({ obs_password: e.target.value })
              }
              placeholder="Password (optional)"
              className="rounded-full border border-edge bg-paper px-3 h-10 text-body text-ink"
            />
          </div>
          {streamToolsConfig.obs_enabled && (
            <div className="mt-2 flex items-center gap-2">
              <ActionButton
                size="sm"
                variant={streamTools.recording ? 'danger' : 'secondary'}
                onClick={() => void toggleObsRecord()}
              >
                {streamTools.recording ? `REC ${streamTools.record_timecode}` : 'Start recording'}
              </ActionButton>
              <ActionButton
                size="sm"
                variant={streamTools.streaming ? 'primary' : 'secondary'}
                onClick={() => void toggleObsStream()}
              >
                {streamTools.streaming ? `LIVE ${streamTools.stream_timecode}` : 'Go live'}
              </ActionButton>
            </div>
          )}
        </SettingRow>
      </SectionGroup>

      <SectionGroup title="Feeds">
        <SettingRow
          id="row-export-watcher"
          label="Export progress"
          description="Shows render progress from apps that can send it to this address."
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
              <span>Copy address</span>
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
          label="Twitch chat"
          description={
            streamTools.twitch_connected
              ? `Connected to #${streamTools.twitch_channel}`
              : 'Read your chat in the island.'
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
              className="w-36 rounded-full border border-edge bg-paper px-3 h-10 text-body text-ink"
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
    <div className="animate-page-enter">
      <PageHeader
        title="Gaming"
        subtitle="Drop gets out of the way while you play."
        right={
          <ActionButton
            size="sm"
            variant={gameStripSnapshot.active ? 'primary' : 'secondary'}
            onClick={() => void toggleGameStrip()}
          >
            {gameStripSnapshot.active ? 'Hide FPS bar' : 'Show FPS bar'}
          </ActionButton>
        }
      />

      <SectionGroup title="Pausing">
        <SettingRow
          id="row-auto-pause"
          label="Pause by itself"
          description={
            pauseReason === 'none'
              ? 'Playing right now.'
              : `Paused right now: ${pauseReason.replace(/_/g, ' ')}.`
          }
        >
          <CleanToggle
            checked={autoPauseFullscreen}
            onChange={(v) => void updateAutoPauseSettings({ fullscreen: v })}
            label="Pause by itself"
          />
        </SettingRow>

        <SettingRow
          id="row-auto-pause-mode"
          label="Pause when"
          description="A paused wallpaper uses no graphics power."
        >
          <SegmentedPill
            size="sm"
            value={autoPauseMode}
            onChange={(mode) =>
              void updateAutoPauseSettings({ mode })
            }
            options={[
              { value: 'any_window', label: 'A window is open' },
              { value: 'maximized_or_fullscreen', label: 'One is maximized' },
              { value: 'fullscreen_only', label: 'Full screen' },
            ]}
          />
        </SettingRow>

        <SettingRow
          label="Pause on battery"
          description="Saves power while unplugged."
        >
          <CleanToggle
            checked={autoPauseBattery}
            onChange={(v) => void updateAutoPauseSettings({ battery: v })}
            label="Pause on battery"
          />
        </SettingRow>

        <SettingRow
          id="row-cold-pause"
          label="Free up memory after"
          description="How long to stay paused before letting go of memory."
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

      <SectionGroup title="FPS bar">
        <SettingRow
          id="row-game-strip"
          label="FPS bar"
          description={`Source: ${
            gameStripSnapshot.etw_available ? 'ETW DXGI Present' : 'DWM Timing Fallback'
          }`}
        >
          <CleanToggle
            checked={gameStripConfig.enabled}
            onChange={(enabled) => void updateGameStripConfig({ enabled })}
            label="FPS bar"
          />
        </SettingRow>

        <SettingRow
          label="Show it in games"
          description="Appears at the top of the screen by itself. Ctrl+Alt+G toggles it."
        >
          <CleanToggle
            checked={gameStripConfig.auto_on_fullscreen}
            onChange={(auto_on_fullscreen) =>
              void updateGameStripConfig({ auto_on_fullscreen })
            }
            label="Show it in games"
          />
        </SettingRow>

        <SettingRow label="Right now">
          <div className="tabular-nums text-body text-ink">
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
    <div className="animate-page-enter">
      <PageHeader
        title="AI agents"
        subtitle="See when a coding agent finishes or needs you."
        right={
          <ActionButton size="sm" onClick={copyHook}>
            <Copy className="h-3.5 w-3.5" />
            <span>Copy setup command</span>
          </ActionButton>
        }
      />

      <SectionGroup title="Listening">
        <SettingRow
          id="row-agent-hub"
          label="Listen for agents"
          description={`Agents on this PC report to ${agentHookUrl}.`}
        >
          <CleanToggle
            checked={agentHubConfig.enabled}
            onChange={(enabled) => void updateAgentHubConfig({ enabled })}
            label="Listen for agents"
          />
        </SettingRow>

        <SettingRow
          label="Spot running agents"
          description="Looks for Claude, Codex, Gemini, Antigravity and Hermes."
        >
          <CleanToggle
            checked={agentHubConfig.watch_processes}
            onChange={(watch_processes) =>
              void updateAgentHubConfig({ watch_processes })
            }
            label="Spot running agents"
          />
        </SettingRow>
      </SectionGroup>

      <SectionGroup
        title={`Sessions (${agentSessions.length})`}
        right={
          agentSessions.length > 0 ? (
            <ActionButton size="sm" onClick={() => void clearAgentSessions()}>
              Clear all
            </ActionButton>
          ) : undefined
        }
      >
        <SettingRow
          id="row-agent-sessions"
          label="Working now"
          description="Focus takes you to the agent’s window."
          stacked
        >
          {agentSessions.length === 0 ? (
            <div className="rounded-[2px] border border-dashed border-line py-7 text-center text-body text-mute">
              No agents are running.
            </div>
          ) : (
            <div className="divide-y divide-line rounded-[2px] border border-line bg-wash">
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
                            ? 'bg-warn'
                            : sess.status === 'error'
                              ? 'bg-danger'
                              : sess.status === 'done'
                                ? 'bg-edge'
                                : 'bg-ok'
                        }`}
                      />
                      <span className="text-body font-medium text-ink">
                        {sess.agent}
                      </span>
                      <span className="text-caption text-mute">
                        {sess.status.replace(/_/g, ' ')}
                      </span>
                    </div>
                    <div className="mt-0.5 truncate text-body text-mute">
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
    <div className="animate-page-enter">
      <PageHeader
        title="Shortcuts"
        subtitle="These work anywhere in Windows."
      />

      <SectionGroup title="Keyboard">
        <SettingRow
          id="row-hotkeys-toggle"
          label="Use shortcuts"
          description="A shortcut another app already uses is left alone."
        >
          <CleanToggle
            checked={hotkeysEnabled}
            onChange={(v) => void setHotkeysEnabled(v)}
            label="Use shortcuts"
          />
        </SettingRow>
      </SectionGroup>

      <SectionGroup title="All shortcuts">
        {HOTKEY_MAP.map((hk) => (
          <SettingRow key={hk.combo} label={hk.action}>
            <kbd className="rounded-[2px] border border-line bg-paper px-3 py-1 text-caption text-ink">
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
  const fontFamily = useDropStore((s) => s.fontFamily);
  const activeFontName = useDropStore((s) => s.activeFontName);
  const sfProInstalled = useDropStore((s) => s.sfProInstalled);
  const setFontFamily = useDropStore((s) => s.setFontFamily);
  const openFontsFolder = useDropStore((s) => s.openFontsFolder);
  const showToast = useDropStore((s) => s.showToast);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [updateNote, setUpdateNote] = useState('v1.0.1 · Up to date');

  const checkForUpdates = async () => {
    setCheckingUpdate(true);
    try {
      const resp = await fetch('https://api.github.com/repos/Rohan-270607/Drop/releases/latest', {
        headers: { Accept: 'application/vnd.github+json' },
      });
      if (!resp.ok) {
        setUpdateNote('v1.0.1 · No public release tag yet');
        showToast('Running Drop v1.0.1');
        return;
      }
      const data = (await resp.json()) as { tag_name?: string; html_url?: string };
      const latest = (data.tag_name ?? '').replace(/^v/i, '').trim();
      if (latest && latest !== '1.0.1') {
        setUpdateNote(`Update available: v${latest}`);
        showToast(`New version v${latest} available on GitHub Releases`);
      } else {
        setUpdateNote('v1.0.1 · Latest version installed');
        showToast('Drop is up to date (v1.0.1)');
      }
    } catch {
      setUpdateNote('v1.0.1 · Offline');
      showToast('Could not reach update server offline');
    } finally {
      setCheckingUpdate(false);
    }
  };
  const signOut = useDropStore((s) => s.signOut);
  const { mode } = useTheme();

  return (
    <div className="animate-page-enter">
      <PageHeader
        title="General"
        subtitle="Starting up, quality and your account."
      />

      <SectionGroup title="Basics">
        <SettingRow
          id="row-studio-theme"
          label="Light or dark"
          description="Changes this window only. Your wallpaper, widgets and island keep their colors."
        >
          <SegmentedPill<ThemeMode>
            size="sm"
            value={mode}
            onChange={setThemeMode}
            options={[
              { value: 'light', label: 'Light' },
              { value: 'dark', label: 'Dark' },
              { value: 'system', label: 'Same as Windows' },
            ]}
          />
        </SettingRow>

        <SettingRow
          id="row-startup"
          label="Start with Windows"
          description="Your wallpaper comes back by itself. This window stays closed."
        >
          <CleanToggle
            checked={launchAtStartup}
            onChange={(v) => void setLaunchAtStartup(v)}
            label="Start with Windows"
          />
        </SettingRow>

        <SettingRow
          id="row-video-quality"
          label="Wallpaper quality"
          description="Ultra looks sharper on large screens if your graphics card supports it."
        >
          <SegmentedPill
            size="sm"
            value={videoQuality}
            onChange={(q) => setVideoQuality(q)}
            options={[
              { value: 'balanced', label: 'Balanced (1080p)' },
              { value: 'ultra', label: 'Ultra (4K)' },
            ]}
          />
        </SettingRow>
      </SectionGroup>

      <SectionGroup
        title="Font"
        right={
          <ActionButton size="sm" onClick={() => void openFontsFolder()}>
            Open fonts folder
          </ActionButton>
        }
      >
        <SettingRow
          id="row-typography"
          label="Island and widget font"
          description={`Using ${activeFontName}.${sfProInstalled ? '' : ' To use SF Pro, put its files in the fonts folder.'}`}
        >
          <SegmentedPill<FontFamilyOption>
            size="sm"
            value={fontFamily}
            onChange={(v) => void setFontFamily(v)}
            options={[
              { value: 'apple_auto', label: 'Automatic' },
              { value: 'sf_pro', label: 'SF Pro' },
              { value: 'geist', label: 'Geist' },
              { value: 'segoe_variable', label: 'Segoe' },
            ]}
          />
        </SettingRow>
      </SectionGroup>

      <SectionGroup title="This PC">
        <SettingRow
          id="row-gpu-diagnostics"
          label="Graphics card in use"
          description="Drop picks the one that uses the least power."
        >
          <span className="text-body text-ink">
            {gpuAdapter || 'Connecting…'}
          </span>
        </SettingRow>

        <SettingRow
          label="Playing at"
          description={`Engine is ${engineState.replace(/_/g, ' ')}.`}
        >
          <span className="tabular-nums text-body text-ink">
            {videoWidth > 0 ? `${videoWidth}×${videoHeight}` : 'Idle'} ·{' '}
            {coreConnected ? `${privateMb.toFixed(1)} MB` : 'Offline'}
          </span>
        </SettingRow>

        <SettingRow
          label="Video formats"
          description="What your graphics card can play smoothly."
        >
          <div className="flex flex-wrap gap-1.5">
            {supportedCodecs.length === 0 ? (
              <span className="text-caption text-mute">Probing…</span>
            ) : (
              supportedCodecs.map((codec) => (
                <span
                  key={codec}
                  className="rounded-full border border-line bg-paper px-2.5 py-0.5 text-caption text-ink"
                >
                  {codec}
                </span>
              ))
            )}
          </div>
        </SettingRow>
      </SectionGroup>

      <SectionGroup title="Engine and account">
        <SettingRow
          id="row-core-engine"
          label="Engine"
          description="Restart it if something looks stuck."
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
          label="Saved wallpapers"
          description={`${cacheInfo.files.length} downloaded, using ${cacheInfo.total_mb.toFixed(1)} MB.`}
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
          id="row-updates"
          label="Updates"
          description={updateNote}
        >
          <ActionButton
            size="sm"
            disabled={checkingUpdate}
            onClick={() => void checkForUpdates()}
          >
            <RefreshCw className={`h-3.5 w-3.5 ${checkingUpdate ? 'animate-spin' : ''}`} />
            <span>{checkingUpdate ? 'Checking…' : 'Check for Updates'}</span>
          </ActionButton>
        </SettingRow>

        <SettingRow
          id="row-cloud-account"
          label="Account"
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
