import React, { useState } from 'react';
import { X } from 'lucide-react';
import { ActionButton } from './SettingRow';
import {
  isSupabaseConfigured,
  signInWithEmail,
  signUpWithEmail,
} from '../lib/supabase';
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
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm"
      onClick={() => setOpen(false)}
    >
      <form
        onSubmit={(e) => void submit(e)}
        onClick={(e) => e.stopPropagation()}
        className="animate-modal-pop w-full max-w-sm space-y-4 rounded-2xl border border-white/[0.08] bg-[#111115] p-5"
      >
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-[15px] font-semibold text-[#F4F4F5]">
              {mode === 'signin' ? 'Sign In to Drop Cloud' : 'Create Drop Account'}
            </h2>
            <p className="mt-0.5 text-[12px] text-[#8E8E96]">
              Sync bookmarks and cloud widget codes across devices.
            </p>
          </div>
          <button
            type="button"
            onClick={() => setOpen(false)}
            className="text-[#686870] hover:text-[#F4F4F5]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {!isSupabaseConfigured && (
          <div className="rounded-xl border border-white/[0.07] bg-[#09090B] px-3 py-2 text-[11.5px] text-[#8E8E96]">
            Supabase credentials are not configured in `.env`. Offline mode remains active.
          </div>
        )}

        <div className="space-y-2.5">
          <input
            type="email"
            required
            value={email}
            onChange={(e) => setEmail(e.target.value)}
            placeholder="Email address"
            className="w-full rounded-xl border border-white/[0.08] bg-[#141418] px-3.5 py-2 text-[13px] text-[#F4F4F5] placeholder-[#686870] focus:border-white/25 focus:outline-none"
          />
          <input
            type="password"
            required
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            placeholder="Password"
            className="w-full rounded-xl border border-white/[0.08] bg-[#141418] px-3.5 py-2 text-[13px] text-[#F4F4F5] placeholder-[#686870] focus:border-white/25 focus:outline-none"
          />
        </div>

        {error && <div className="text-[12px] text-red-400">{error}</div>}

        <div className="flex items-center justify-between pt-1">
          <button
            type="button"
            onClick={() => setMode(mode === 'signin' ? 'signup' : 'signin')}
            className="text-[12px] text-[#8E8E96] hover:text-[#F4F4F5]"
          >
            {mode === 'signin' ? 'Create account' : 'Have an account? Sign in'}
          </button>
          <ActionButton type="submit" size="sm" variant="primary" disabled={busy}>
            {busy ? 'Working…' : mode === 'signin' ? 'Sign In' : 'Sign Up'}
          </ActionButton>
        </div>
      </form>
    </div>
  );
};
