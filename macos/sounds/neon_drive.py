"""Synthesises the Neon Drive sound set for the macOS app.
Usage: python3 neon_drive.py OUTDIR, then convert each WAV to .m4a (ffmpeg -c:a aac -b:a 128k).
"""
import numpy as np, wave, os, sys
SR = 44100
rng = np.random.default_rng(7)

def t(d): return np.arange(int(SR*d))/SR
def midi(n): return 440*2**((n-69)/12)

def env(n, a=0.005, d=0.2, s=0.6, r=0.3, hold=None):
    total = n
    a_n, d_n, r_n = int(a*SR), int(d*SR), int(r*SR)
    h_n = max(0, total - a_n - d_n - r_n)
    e = np.concatenate([np.linspace(0,1,max(a_n,1)), np.linspace(1,s,max(d_n,1)), np.full(h_n, s), np.linspace(s,0,max(r_n,1))])
    return np.pad(e,(0,max(0,total-len(e))))[:total]

def lowpass(x, cutoff):
    a = np.exp(-2*np.pi*cutoff/SR); y = np.zeros_like(x); prev = 0.0
    # one-pole, vectorised via lfilter-like loop on chunks
    for i in range(len(x)):
        prev = (1-a)*x[i] + a*prev; y[i] = prev
    return y

def comb(x, delay, fb):
    y = np.copy(x); d = int(delay*SR)
    for i in range(d, len(y)): y[i] += fb*y[i-d]
    return y

def allpass(x, delay, g=0.5):
    d = int(delay*SR); y = np.zeros_like(x); buf = np.zeros(len(x)+d)
    for i in range(len(x)):
        bd = buf[i]  # delayed
        v = x[i] + g*bd
        y[i] = bd - g*v
        buf[i+d] = v
    return y

def reverb(x, size=1.0, wet=0.35, tail=2.5):
    x = np.pad(x, (0, int(tail*SR)))
    hp = x - lowpass(x, 300)  # keep the low end dry so the tail doesn't boom
    c = sum(comb(hp, dl*size, fb) for dl, fb in [(0.0297,0.78),(0.0371,0.77),(0.0411,0.76),(0.0437,0.75)])/4
    c = lowpass(c, 6000)
    c = allpass(allpass(c, 0.005), 0.0017)
    return (1-wet)*x + wet*c

def fm_epiano(freq, dur, vel=1.0):
    tt = t(dur); idx = 2.2*vel*np.exp(-tt*4)
    mod = np.sin(2*np.pi*freq*tt) * idx
    tine = 0.25*np.sin(2*np.pi*freq*14*tt)*np.exp(-tt*30)
    return (np.sin(2*np.pi*freq*tt + mod) + tine) * np.exp(-tt*2.2) * env(len(tt), 0.002, 0.05, 1, 0.08)

def saw(freq, tt):
    ph = (freq*tt) % 1.0; return 2*ph - 1

def supersaw(freq, dur, detune=0.12, voices=5):
    tt = t(dur); out = np.zeros_like(tt)
    for k in range(voices):
        cents = (k-(voices-1)/2)*detune*100/((voices-1)/2 or 1)
        out += saw(freq*2**(cents/1200), tt + rng.random())
    return out/voices

def bell(freq, dur):
    tt = t(dur)
    parts = [(1,1,1.6),(2.76,0.4,3),(5.4,0.2,5),(0.5,0.3,1.2)]
    return sum(a*np.sin(2*np.pi*freq*r*tt)*np.exp(-tt*k) for r,a,k in parts)

def noise(dur): return rng.standard_normal(int(SR*dur))

def wow(x, depth=0.0012, rate=0.6, flutter=0.0003):
    n = len(x); tt = np.arange(n)/SR
    dev = depth*np.sin(2*np.pi*rate*tt) + flutter*np.sin(2*np.pi*9*tt)
    idx = np.clip(np.arange(n) + np.cumsum(dev)*SR/50, 0, n-1)
    return np.interp(idx, np.arange(n), x)

def slow(x, factor=0.82):  # vaporwave pitch-down: resample
    n = int(len(x)/factor); return np.interp(np.arange(n)*factor, np.arange(len(x)), x)

def mix(*parts):
    n = max(len(p[1])+int(p[0]*SR) for p in parts); out = np.zeros(n)
    for start, sig in parts:
        s = int(start*SR); out[s:s+len(sig)] += sig
    return out

def norm(x, peak=0.85):
    m = np.max(np.abs(x)) or 1; return x/m*peak

def stereo(x, width=0.012):
    d = int(width*SR); r = np.concatenate([np.zeros(d), x])[:len(x)]
    return np.stack([x, 0.8*r+0.2*x], axis=1)

def trim(x, maxlen):
    x = norm(x)[:int(maxlen*SR)].copy()
    f = int(len(x)*0.4); x[-f:] *= np.linspace(1,0,f)**2
    return x

def save(name, x):
    x = norm(x); st = stereo(x)
    st = (np.clip(st,-1,1)*32767).astype(np.int16)
    with wave.open(name,'wb') as w:
        w.setnchannels(2); w.setsampwidth(2); w.setframerate(SR); w.writeframes(st.tobytes())

# ---------------- Pack A: Mall Soft (FM e-piano, maj7 chords, lush reverb, slowed)
def A_select(): return slow(reverb(lowpass(fm_epiano(midi(79),0.35,0.6),5000), wet=0.3, tail=0.8), 0.9)
def A_draw():
    return slow(reverb(mix(*[(i*0.06, 0.6*fm_epiano(midi(n),0.4,0.5)) for i,n in enumerate([72,76,79,83])]), wet=0.35, tail=1.0), 0.88)
def A_play():
    chord = [60,64,67,71,74]  # Cmaj9
    s = mix(*[(i*0.025, fm_epiano(midi(n),1.6,0.9)) for i,n in enumerate(chord)])
    return slow(reverb(lowpass(s,4500), size=1.3, wet=0.45, tail=2.5), 0.84)
def A_score():
    notes=[72,76,79,84,88]
    return slow(reverb(mix(*[(i*0.07, 0.7*fm_epiano(midi(n),0.5,0.8)) for i,n in enumerate(notes)]), wet=0.4, tail=1.5), 0.9)
def A_blind():
    seq=[(0,[57,60,64,67]),(0.45,[53,57,60,64,69]),(0.9,[55,59,62,66,71])]
    s = mix(*[(st+j*0.03, fm_epiano(midi(n),2.2,0.8)) for st,ch in seq for j,n in enumerate(ch)])
    s = s + 0.15*np.pad(lowpass(noise(len(s)/SR),800),(0,0))[:len(s)]*0  # placeholder
    return slow(reverb(lowpass(s,4200), size=1.5, wet=0.5, tail=3.0), 0.82)

# ---------------- Pack B: Neon Drive (detuned supersaw, gated reverb hits, bright)
def gated_snare():
    n = noise(0.25)*env(int(0.25*SR),0.001,0.05,0.4,0.15)
    tone = np.sin(2*np.pi*190*t(0.25))*np.exp(-t(0.25)*25)
    r = reverb(lowpass(n,6000)+tone, size=1.6, wet=0.6, tail=0.3)
    gate = np.ones(len(r)); cut = int(0.32*SR); gate[cut:] = np.linspace(1,0,len(gate)-cut)**4
    return r*gate
def B_select():
    s = supersaw(midi(84),0.12,0.08,3)*env(int(0.12*SR),0.002,0.03,0.4,0.07)
    return reverb(lowpass(s,7000), wet=0.25, tail=0.5)
def B_draw():
    s = mix(*[(i*0.05, supersaw(midi(n),0.1,0.08,3)*env(int(0.1*SR),0.002,0.03,0.5,0.05)) for i,n in enumerate([72,79,84,91])])
    return reverb(lowpass(s,7000), wet=0.3, tail=0.6)
def B_play():
    chord=[57,64,69,72,76]  # Am add9 feel
    pad = sum(supersaw(midi(n),1.3) for n in chord)*env(int(1.3*SR),0.01,0.3,0.5,0.6)
    bass = saw(midi(45),t(1.3))*np.exp(-t(1.3)*3)
    return reverb(mix((0,lowpass(pad,3500)),(0,0.6*lowpass(bass,600)),(0,1.2*gated_snare())), wet=0.35, tail=1.8)
def B_score():
    notes=[69,72,76,81,84,88,93]
    s = mix(*[(i*0.055, supersaw(midi(n),0.12,0.06,3)*env(int(0.12*SR),0.002,0.04,0.5,0.06)) for i,n in enumerate(notes)])
    return reverb(lowpass(s,8000), wet=0.35, tail=1.0)
def B_blind():
    seq=[(0,[53,60,65,69,72]),(0.38,[55,62,67,71,74]),(0.76,[57,64,69,72,76,81])]
    parts=[]
    for st,ch in seq:
        d = 1.6 if st==0.76 else 0.4
        parts.append((st, lowpass(sum(supersaw(midi(n),d) for n in ch),4000)*env(int(d*SR),0.005,0.1,0.7,0.2 if d<1 else 0.9)))
        parts.append((st, 1.1*gated_snare()))
    return reverb(mix(*parts), wet=0.35, tail=2.2)

# ---------------- Pack C: Tape Dream (bell pads, wow/flutter, hiss, very slowed)
def tape(x, amt=1.0):
    x = wow(x, 0.0015*amt, 0.5)
    x = np.tanh(1.6*x)/np.tanh(1.6)
    hiss = 0.012*lowpass(noise(len(x)/SR), 7000)[:len(x)]
    k = int(0.05*SR); envl = np.convolve(np.abs(x), np.ones(k)/k, mode='same')
    hiss *= np.clip(envl/ (envl.max() or 1) * 6, 0, 1)
    return lowpass(x,3800) + hiss
def C_select(): return tape(slow(reverb(bell(midi(83),0.6)*0.7, wet=0.4, tail=0.8),0.78))
def C_draw():
    s = mix(*[(i*0.08, 0.6*bell(midi(n),0.7)) for i,n in enumerate([76,79,83,86])])
    return tape(slow(reverb(s, wet=0.45, tail=1.2),0.78))
def C_play():
    chord=[62,65,69,72,76]  # Dm9
    s = mix(*[(i*0.04, bell(midi(n),2.0)) for i,n in enumerate(chord)])
    pad = sum(np.sin(2*np.pi*midi(n)*t(2.0))+0.3*np.sin(2*np.pi*midi(n)*2.003*t(2.0)) for n in [50,57,62])*env(int(2*SR),0.3,0.4,0.6,1.0)*0.4
    return tape(slow(reverb(mix((0,s),(0,pad)), size=1.4, wet=0.5, tail=2.5),0.75))
def C_score():
    notes=[74,77,81,84,86]
    s = mix(*[(i*0.09, 0.8*bell(midi(n),0.8)) for i,n in enumerate(notes)])
    return tape(slow(reverb(s, wet=0.45, tail=1.6),0.8))
def C_blind():
    seq=[(0,[58,62,65,69]),(0.6,[60,64,67,71]),(1.2,[62,65,69,72,76])]
    s = mix(*[(st+j*0.05, bell(midi(n),2.6)) for st,ch in seq for j,n in enumerate(ch)])
    return tape(slow(reverb(s, size=1.6, wet=0.55, tail=3.0),0.74), 1.3)


OUT = sys.argv[1]; os.makedirs(OUT, exist_ok=True)

def tri(freq, tt): return 2*np.abs(2*((freq*tt) % 1.0)-1)-1

# --- softer selects (Neon Drive family, no buzzy saw edge)
def select_soft_a():  # rounded pluck: 2 detuned triangles, lowpassed, gentle attack
    tt = t(0.35)
    s = (tri(midi(76),tt) + tri(midi(76)*1.004,tt))*0.5 * env(len(tt),0.008,0.08,0.25,0.2)
    return reverb(lowpass(s,2500), wet=0.25, tail=0.3)
def select_soft_b():  # glassy sine "bloop" with a tiny upward glide
    tt = t(0.3); f = midi(79)*(1+0.03*np.exp(-tt*40))
    ph = 2*np.pi*np.cumsum(f)/SR
    s = (np.sin(ph)+0.2*np.sin(2*ph))*env(len(tt),0.006,0.06,0.3,0.18)
    return reverb(s, wet=0.3, tail=0.35)

# --- joker trigger: short bright stab, pitched up a step each time it fires (Balatro-style)
SCALE = [0,2,4,7,9,12,14,16,19,21,24,26]  # major pentatonic climb
def joker_tick(step, kind='mult'):
    base = 72 if kind=='mult' else 67
    n = base + SCALE[min(step, len(SCALE)-1)]
    d = 0.22; tt = t(d)
    body = supersaw(midi(n), d, 0.05, 3)*0.6 + 0.6*np.sin(2*np.pi*midi(n)*tt)
    click = noise(d)*np.exp(-tt*120)*0.15
    s = (body*env(len(tt),0.001,0.05,0.35,0.12) + click)
    return lowpass(s, 5000)

def chain(n, kind='mult', gap=0.16):
    return reverb(mix(*[(i*gap, joker_tick(i, kind)) for i in range(n)]), wet=0.3, tail=0.6)

# --- streak: rising riser whose top note and length grow with the streak
def streak(level):  # level 1..5
    d = 0.35 + 0.12*level; tt = t(d)
    top = midi(64 + 3*level)
    f = midi(52)*(top/midi(52))**(tt/d)
    ph = 2*np.pi*np.cumsum(f)/SR
    s = sum(np.sin(ph*m + rng.random()*6)/m for m in (1,2,3)) * (tt/d)**1.5
    s = lowpass(s + 0.5*supersaw(1,d,0,1)*0, 4000)
    hit = supersaw(top, 0.5, 0.1, 5)*env(int(0.5*SR),0.002,0.1,0.5,0.3)
    return reverb(mix((0, s), (d, lowpass(hit,6000)), (d, 0.8*gated_snare())), wet=0.35, tail=1.2)


def fin(name, x, maxlen):
    x = norm(x)[:int(maxlen*SR)].copy(); f = int(len(x)*0.3); x[-f:] *= np.linspace(1,0,f)**2
    save(os.path.join(OUT, name + '.wav'), x)
fin('sfx-select', select_soft_a(), 0.4)
fin('sfx-draw', B_draw(), 0.8)
fin('sfx-play', B_play(), 1.0)
fin('sfx-score', B_score(), 1.3)
fin('sfx-blind', B_blind(), 3.6)
for i in range(12): fin(f'sfx-joker-{i}', joker_tick(i), 0.3)
for l in range(1,6): fin(f'sfx-streak-{l}', streak(l), 1.6)
print('ok')
