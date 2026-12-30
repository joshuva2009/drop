import React, { useState } from 'react';
import { X } from 'lucide-react';
import { ActionButton } from './SettingRow';
import {
  isSupabaseConfigured,
  signInWithEmail,
  signUpWithEmail,
} from '../lib/supabase';
import { useEscape } from '../lib/useEscape';
import { useDropStore } from '../store/useDropStore';

export const AuthModal: React.FC = () => {
  const open = useDropStore((s) => s.authModalOpen);
  const setOpen = useDropStore((s) => s.setAuthModalOpen);
  const setUser = useDropStore((s) => s.setUser);
  const showToast = useDropStore((s) => s.showToast);

  const [mode, setMode] = useState<'signin' | 'signup'>('signin');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [busy, setBusy] = useState(false);
  useEscape(open, () => setOpen(false));
  const [error, setError] = useState<string | null>(null);

  if (!open) return null;

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!email.trim() || !password) return;
    setBusy(true);
    setError(null);
    const fn = mode === 'signin' ? signInWithEmail : signUpWithEmail;
    const res = await fn(email.trim(), password);
    setBusy(false);
    if (res.error) {
      setError(res.error);
      return;
    }
    if (res.user) {
      setUser(res.user);
      showToast(mode === 'signin' ? 'Signed in to Drop Cloud' : 'Account created');
      setOpen(false);
    } else {
      showToast('Check your email to confirm your Drop account');
      setOpen(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-scrim p-4"
      onClick={() => setOpen(false)}
    >
      <form
        onSubmit={(e) => void submit(e)}
        onClick={(e) => e.stopPropagation()}
        className="animate-modal-pop w-full max-w-sm space-y-4 rounded-[2px] border border-line bg-paper p-7"
      >
        <div className="flex items-center justify-between">
          <div>
            <h2 className="font-display text-section text-ink">
              {mode === 'signin' ? 'Sign in' : 'Create an account'}
            </h2>
            <p className="mt-0.5 text-body text-mute">
              Keeps your bookmarks on every PC you use.
            </p>
          </div>
          <button
            type="button"
            onClick={() => setOpen(false)}
            aria-label="Close"
            className="text-mute hover:text-ink"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {!isSupabaseConfigured && (
          <div className="rounded-[2px] border border-line bg-wash px-3 py-2 text-caption text-mute">
            Accounts are not set up in this build. Everything else still works.
          </div>
        )}

        <div className="space-y-2.5">
          <input
            type="email"
            required
            value={email}
            onChange={(e) => setEmail(e.target.value)}
            placeholder="Email address"
            className="h-10 w-full rounded-full border border-edge bg-paper px-4 text-body text-ink focus:border-ink"
          />
          <input
            type="password"
            required
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            placeholder="Password"
            className="h-10 w-full rounded-full border border-edge bg-paper px-4 text-body text-ink focus:border-ink"
          />
        </div>

        {error && <div className="text-body text-danger">{error}</div>}

        <div className="flex items-center justify-between pt-1">
          <button
            type="button"
            onClick={() => setMode(mode === 'signin' ? 'signup' : 'signin')}
            className="text-body text-mute hover:text-ink"
          >
            {mode === 'signin' ? 'Create account' : 'Have an account? Sign in'}
          </button>
          <ActionButton type="submit" size="sm" variant="primary" disabled={busy}>
            {busy ? 'Working…' : mode === 'signin' ? 'Sign in' : 'Create'}
          </ActionButton>
        </div>
      </form>
    </div>
  );
};
