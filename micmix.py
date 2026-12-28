"""Mixeur micro + sons (PortAudio via sounddevice).

Quand une entrée micro est choisie, ce module capture le micro, mélange les clics
(échantillons PCM 44,1 kHz stéréo 16 bits) et envoie le tout vers une sortie
(ex. « CABLE Input » pour un micro virtuel, ou un casque pour s'écouter).
"""

from __future__ import annotations

import threading
from array import array

try:
    import sounddevice as sd
except Exception:  # pragma: no cover - sounddevice absent
    sd = None

CLICK_RATE = 44100
BLOCK = 512
_PREF_ORDER = ("wasapi", "directsound", "mme", "wdm-ks")
_SKIP_INPUT = ("mappeur", "sound mapper", "pilote de capture", "primary sound capture")


def available() -> bool:
    return sd is not None


def list_input_choices() -> list[tuple[str, int]]:
    """Liste des entrées micro : [(nom affiché, index sounddevice), ...]."""
    if sd is None:
        return []
    try:
        apis = sd.query_hostapis()
        devs = sd.query_devices()
    except Exception:
        return []
    result: list[tuple[str, int]] = []
    seen: set[str] = set()
    for key in _PREF_ORDER:
        for api_idx, api in enumerate(apis):
            if key not in str(api["name"]).lower():
                continue
            for idx, dev in enumerate(devs):
                if int(dev["hostapi"]) != api_idx or int(dev["max_input_channels"]) <= 0:
                    continue
                name = str(dev["name"]).strip()
                low = name.lower()
                if any(skip in low for skip in _SKIP_INPUT):
                    continue
                if key == "wdm-ks" and not any(k in low for k in ("sonar", "virtual", "cable", "voicemeeter", "vb-audio")):
                    continue
                base = low[:28]
                if base in seen:
                    continue
                seen.add(base)
                result.append((name, int(idx)))
    return result


def resolve_output_index(preferred: str | None) -> int:
    """Trouve l'index sounddevice d'une sortie à partir de son nom (nom SDL / config)."""
    if sd is None:
        raise RuntimeError("sounddevice indisponible")
    apis = sd.query_hostapis()
    devs = sd.query_devices()

    def wasapi_default_out() -> int:
        for api in apis:
            if "wasapi" in str(api["name"]).lower():
                dev = int(api["default_output_device"])
                if dev >= 0:
                    return dev
        return int(sd.default.device[1])

    if not preferred:
        return wasapi_default_out()
    want = preferred.strip().lower()
    for key in ("wasapi", "directsound", "mme"):
        for idx, dev in enumerate(devs):
            if int(dev["max_output_channels"]) <= 0:
                continue
            api_name = str(apis[int(dev["hostapi"])]["name"]).lower()
            if key not in api_name:
                continue
            name = str(dev["name"]).strip().lower()
            if name == want or (key == "mme" and len(name) > 8 and want.startswith(name)):
                return int(idx)
    for idx, dev in enumerate(devs):
        if int(dev["max_output_channels"]) > 0 and want[:20] in str(dev["name"]).lower():
            return int(idx)
    return wasapi_default_out()


def _resample(src: array, in_frames: int, ch: int, in_rate: float, out_rate: float) -> array:
    if in_frames <= 0:
        return array("h")
    if abs(in_rate - out_rate) < 0.5:
        return src
    out_frames = max(1, int(round(in_frames * out_rate / in_rate)))
    out = array("h", [0]) * (out_frames * ch)
    ratio = in_rate / out_rate
    last = in_frames - 1
    for i in range(out_frames):
        x = i * ratio
        i0 = int(x)
        if i0 > last:
            i0 = last
        i1 = i0 + 1 if i0 < last else last
        f = x - i0
        o = i * ch
        for c in range(ch):
            out[o + c] = int(src[i0 * ch + c] * (1.0 - f) + src[i1 * ch + c] * f)
    return out


class MicMixer:
    """Capture le micro et mélange les clics dans la sortie choisie."""

    def __init__(
        self,
        input_index: int,
        output_index: int,
        click_volume: float = 1.0,
        mic_gain: float = 1.0,
        monitor_index: int | None = None,
    ):
        if sd is None:
            raise RuntimeError("sounddevice indisponible")
        self.input_index = int(input_index)
        self.output_index = int(output_index)
        self.click_volume = float(click_volume)
        self.mic_gain = float(mic_gain)
        in_dev = sd.query_devices(self.input_index)
        out_dev = sd.query_devices(self.output_index)
        self.in_ch = 2 if int(in_dev["max_input_channels"]) >= 2 else 1
        self.out_ch = 2 if int(out_dev["max_output_channels"]) >= 2 else 1
        self.in_rate = float(in_dev.get("default_samplerate") or 48000.0)
        self.out_rate = float(out_dev.get("default_samplerate") or 48000.0)
        self.monitor_index = (
            int(monitor_index) if monitor_index is not None and int(monitor_index) != self.output_index else None
        )
        if self.monitor_index is not None:
            mon_dev = sd.query_devices(self.monitor_index)
            self.mon_ch = 2 if int(mon_dev["max_output_channels"]) >= 2 else 1
            self.mon_rate = float(mon_dev.get("default_samplerate") or 48000.0)
        else:
            self.mon_ch = 2
            self.mon_rate = self.out_rate
        self._lock = threading.Lock()
        self._mic = array("h")
        self._active: list[list] = []
        self._active_mon: list[list] = []
        self._in_stream = None
        self._out_stream = None
        self._mon_stream = None

    # ------------------------------------------------------------- cycle de vie

    def start(self) -> None:
        self.stop()
        self._in_stream = sd.RawInputStream(
            samplerate=self.in_rate,
            blocksize=BLOCK,
            device=self.input_index,
            channels=self.in_ch,
            dtype="int16",
            callback=self._in_cb,
        )
        self._out_stream = sd.RawOutputStream(
            samplerate=self.out_rate,
            blocksize=BLOCK,
            device=self.output_index,
            channels=self.out_ch,
            dtype="int16",
            callback=self._out_cb,
        )
        if self.monitor_index is not None:
            self._mon_stream = sd.RawOutputStream(
                samplerate=self.mon_rate,
                blocksize=BLOCK,
                device=self.monitor_index,
                channels=self.mon_ch,
                dtype="int16",
                callback=self._mon_cb,
            )
        try:
            self._in_stream.start()
            self._out_stream.start()
            if self._mon_stream is not None:
                self._mon_stream.start()
        except Exception:
            self.stop()
            raise

    def stop(self) -> None:
        for stream in (self._in_stream, self._out_stream, self._mon_stream):
            if stream is not None:
                try:
                    stream.stop()
                except Exception:
                    pass
                try:
                    stream.close()
                except Exception:
                    pass
        self._in_stream = None
        self._out_stream = None
        self._mon_stream = None
        with self._lock:
            self._mic = array("h")
            self._active = []
            self._active_mon = []

    def set_click_volume(self, value: float) -> None:
        self.click_volume = max(0.0, min(1.0, float(value)))

    def set_mic_gain(self, value: float) -> None:
        self.mic_gain = max(0.0, float(value))

    # ------------------------------------------------------------- lecture des clics

    def play(self, pcm_bytes: bytes) -> None:
        if not pcm_bytes:
            return
        try:
            src = array("h")
            src.frombytes(pcm_bytes)
            frames = len(src) // 2
            if frames <= 0:
                return
            resampled = _resample(src, frames, 2, CLICK_RATE, self.out_rate)
            if self.out_ch == 2:
                clip = resampled
            else:
                clip = array("h", ((resampled[i] + resampled[i + 1]) // 2 for i in range(0, len(resampled) - 1, 2)))
        except Exception:
            return
        mon_clip = None
        if self.monitor_index is not None:
            try:
                mon_res = _resample(src, frames, 2, CLICK_RATE, self.mon_rate)
                if self.mon_ch == 2:
                    mon_clip = mon_res
                else:
                    mon_clip = array(
                        "h", ((mon_res[i] + mon_res[i + 1]) // 2 for i in range(0, len(mon_res) - 1, 2))
                    )
            except Exception:
                mon_clip = None
        with self._lock:
            self._active.append([clip, 0])
            if len(self._active) > 32:
                del self._active[: len(self._active) - 32]
            if mon_clip is not None:
                self._active_mon.append([mon_clip, 0])
                if len(self._active_mon) > 32:
                    del self._active_mon[: len(self._active_mon) - 32]

    def _mon_cb(self, outdata, frames, time_info, status) -> None:
        """Écoute locale : uniquement les clics, pour que l'utilisateur les entende aussi."""
        need = frames * self.mon_ch
        out = array("h", [0]) * need
        with self._lock:
            vol = self.click_volume
            finished = []
            for item in self._active_mon:
                clip, pos = item
                avail = len(clip) - pos
                take = avail if avail < need else need
                if vol >= 0.999:
                    for i in range(take):
                        v = out[i] + clip[pos + i]
                        out[i] = 32767 if v > 32767 else (-32768 if v < -32768 else v)
                else:
                    for i in range(take):
                        v = out[i] + int(clip[pos + i] * vol)
                        out[i] = 32767 if v > 32767 else (-32768 if v < -32768 else v)
                item[1] = pos + take
                if item[1] >= len(clip):
                    finished.append(item)
            for item in finished:
                try:
                    self._active_mon.remove(item)
                except ValueError:
                    pass
        outdata[:] = out.tobytes()

    # ------------------------------------------------------------- callbacks audio

    def _in_cb(self, indata, frames, time_info, status) -> None:
        try:
            src = array("h")
            src.frombytes(bytes(indata))
            ch = self.in_ch
            count = len(src) // ch
            if count <= 0:
                return
            if ch == 1 and self.out_ch == 2:
                mono = _resample(src, count, 1, self.in_rate, self.out_rate)
                n = len(mono)
                out = array("h", [0]) * (n * 2)
                out[0::2] = mono
                out[1::2] = mono
            elif ch == 2 and self.out_ch == 1:
                stereo = _resample(src, count, 2, self.in_rate, self.out_rate)
                out = array("h", ((stereo[i] + stereo[i + 1]) // 2 for i in range(0, len(stereo) - 1, 2)))
            else:
                out = _resample(src, count, ch, self.in_rate, self.out_rate)
            with self._lock:
                self._mic.extend(out)
                max_len = int(self.out_rate * self.out_ch * 0.6)
                if len(self._mic) > max_len:
                    del self._mic[: len(self._mic) - max_len]
        except Exception:
            pass

    def _out_cb(self, outdata, frames, time_info, status) -> None:
        need = frames * self.out_ch
        with self._lock:
            if len(self._mic) >= need:
                out = self._mic[:need]
                del self._mic[:need]
            else:
                out = self._mic[:]
                out.extend([0] * (need - len(out)))
                self._mic = array("h")
            gain = self.mic_gain
            if gain != 1.0:
                for i in range(len(out)):
                    out[i] = int(out[i] * gain)
            vol = self.click_volume
            finished = []
            for item in self._active:
                clip, pos = item
                avail = len(clip) - pos
                take = avail if avail < need else need
                if vol >= 0.999:
                    for i in range(take):
                        v = out[i] + clip[pos + i]
                        out[i] = 32767 if v > 32767 else (-32768 if v < -32768 else v)
                else:
                    for i in range(take):
                        v = out[i] + int(clip[pos + i] * vol)
                        out[i] = 32767 if v > 32767 else (-32768 if v < -32768 else v)
                item[1] = pos + take
                if item[1] >= len(clip):
                    finished.append(item)
            for item in finished:
                try:
                    self._active.remove(item)
                except ValueError:
                    pass
        outdata[:] = out.tobytes()
